//! Port of `Tests/Authentication/DefaultAuthenticationFailureHandlerTest.php`.
//! The `HttpUtils` mock that returns the sub-request becomes a kernel that
//! keeps the sub-request it handles: `HttpUtils::createRequest()` made it
//! from the expected path.
//!
//! Upstream: symfony/security-http Tests/Authentication/DefaultAuthenticationFailureHandlerTest.php

use std::sync::{Arc, Mutex};

use php_value::{Handle, PhpArray, Value, php_array};
use psr_log::{Context, LogLevel, LoggerInterface, context};
use rstest::{fixture, rstest};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::session::session_interface::SessionInterface;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_security_core::Error;
use symfony_security_core::exception::Class;
use symfony_security_http::authentication::{
    AuthenticationFailureHandlerInterface, DefaultAuthenticationFailureHandler,
};
use symfony_security_http::exception_object::ExceptionObject;
use symfony_security_http::http_utils::HttpUtils;
use symfony_security_http::security_request_attributes::SecurityRequestAttributes;

use crate::common::{kernel, mock_session};

/// What `setUp()` makes.
struct SetUp {
    session: Arc<dyn SessionInterface>,
    request: RequestHandle,
    exception: Error,
}

#[fixture]
fn set_up() -> SetUp {
    let session = mock_session();
    let mut request = Request::create("https://localhost/").unwrap();
    request
        .attributes_mut()
        .replace(php_array!["_stateless" => false]);
    request.set_session(session.clone());
    SetUp {
        session,
        request: Handle::new(request),
        exception: Error::new(Class::Authentication, ""),
    }
}

/// `$this->createStub(HttpKernelInterface::class)` whose `handle()`
/// returns `$response`, keeping the sub-requests it gets.
struct RecordingKernel {
    response: ResponseHandle,
    requests: Mutex<Vec<RequestHandle>>,
}

impl HttpKernelInterface for RecordingKernel {
    fn handle(
        &self,
        request: &RequestHandle,
        _: i64,
        _: bool,
    ) -> Result<ResponseHandle, Throwable> {
        self.requests.lock().unwrap().push(request.clone());
        Ok(self.response.clone())
    }
}

impl Default for RecordingKernel {
    fn default() -> Self {
        Self {
            response: Handle::new(Response::default()),
            requests: Mutex::default(),
        }
    }
}

impl RecordingKernel {
    /// The one sub-request: `$httpUtils->expects($this->once())`.
    fn sub_request(&self) -> RequestHandle {
        let requests = self.requests.lock().unwrap();
        assert_eq!(1, requests.len());
        requests[0].clone()
    }
}

/// `createMock(LoggerInterface::class)`, keeping the `debug()` calls.
#[derive(Default)]
struct DebugLogger {
    calls: Mutex<Vec<(String, Context)>>,
}

impl LoggerInterface for DebugLogger {
    fn log(&self, level: LogLevel, message: &str, context: Context) {
        if level == LogLevel::Debug {
            self.calls
                .lock()
                .unwrap()
                .push((message.to_owned(), context));
        }
    }
}

fn handler(
    kernel: Arc<dyn HttpKernelInterface>,
    options: &PhpArray,
    logger: Option<Arc<dyn LoggerInterface>>,
) -> DefaultAuthenticationFailureHandler {
    DefaultAuthenticationFailureHandler::new(
        kernel,
        Arc::new(HttpUtils::new(None, None, None, None)),
        options,
        logger,
    )
}

/// `$result->getTargetUrl()`.
fn target_url(response: &ResponseHandle) -> String {
    response.with(|r| {
        r.redirect_target_url()
            .unwrap()
            .to_string_lossy()
            .into_owned()
    })
}

/// `assertSame($this->exception, $value)`: the same class and message.
fn assert_exception(expected: &Error, value: &Value) {
    let error = ExceptionObject::of(value).expect("the exception");
    assert_eq!(expected.class.name(), error.class.name());
    assert_eq!(expected.message, error.message);
}

fn authentication_error(request: &RequestHandle) -> Value {
    request.with(|r| {
        r.attributes()
            .get(SecurityRequestAttributes::AUTHENTICATION_ERROR, Value::Null)
    })
}

fn path_of(request: &RequestHandle) -> String {
    request.with_mut(|r| r.get_path_info().unwrap().to_string_lossy().into_owned())
}

fn set_attribute(request: &RequestHandle, key: &str, value: Value) {
    request.with_mut(|r| r.attributes_mut().set(key, value));
}

#[rstest]
fn testForward(set_up: SetUp) {
    let kernel = Arc::new(RecordingKernel::default());
    let handler = handler(kernel.clone(), &php_array!["failure_forward" => true], None);

    let result = handler
        .on_authentication_failure(&set_up.request, &set_up.exception)
        .unwrap();

    assert!(result.same(&kernel.response));
    let sub_request = kernel.sub_request();
    assert_eq!("/login", path_of(&sub_request));
    assert_exception(&set_up.exception, &authentication_error(&sub_request));
}

#[rstest]
fn testRedirect(set_up: SetUp) {
    let result = handler(kernel(), &PhpArray::new(), None)
        .on_authentication_failure(&set_up.request, &set_up.exception)
        .unwrap();

    assert_eq!("https://localhost/login", target_url(&result));
}

#[rstest]
fn testExceptionIsPersistedInSession(set_up: SetUp) {
    handler(kernel(), &PhpArray::new(), None)
        .on_authentication_failure(&set_up.request, &set_up.exception)
        .unwrap();

    assert!(
        set_up
            .session
            .has(SecurityRequestAttributes::AUTHENTICATION_ERROR)
            .unwrap()
    );
    let stored = set_up
        .session
        .get(SecurityRequestAttributes::AUTHENTICATION_ERROR, Value::Null)
        .unwrap();
    assert_exception(&set_up.exception, &stored);
}

#[rstest]
fn testExceptionIsNotPersistedInSessionOnStatelessRequest(set_up: SetUp) {
    set_up
        .request
        .with_mut(|r| r.attributes_mut().replace(php_array!["_stateless" => true]));

    handler(kernel(), &PhpArray::new(), None)
        .on_authentication_failure(&set_up.request, &set_up.exception)
        .unwrap();

    assert!(
        !set_up
            .session
            .has(SecurityRequestAttributes::AUTHENTICATION_ERROR)
            .unwrap()
    );
}

#[rstest]
fn testExceptionIsPassedInRequestOnForward(set_up: SetUp) {
    let kernel = Arc::new(RecordingKernel::default());
    handler(kernel.clone(), &php_array!["failure_forward" => true], None)
        .on_authentication_failure(&set_up.request, &set_up.exception)
        .unwrap();

    let sub_request = kernel.sub_request();
    assert_eq!("/login", path_of(&sub_request));
    assert_exception(&set_up.exception, &authentication_error(&sub_request));
    assert_eq!(PhpArray::new(), set_up.session.all().unwrap());
}

/// The one `debug()` call a redirect or a forward logs.
fn logged(set_up: &SetUp, options: &PhpArray, message: &str) {
    let logger = Arc::new(DebugLogger::default());
    handler(kernel(), options, Some(logger.clone()))
        .on_authentication_failure(&set_up.request, &set_up.exception)
        .unwrap();

    assert_eq!(
        vec![(
            message.to_owned(),
            context([("failure_path", Value::from("/login"))])
        )],
        *logger.calls.lock().unwrap()
    );
}

#[rstest]
fn testRedirectIsLogged(set_up: SetUp) {
    logged(
        &set_up,
        &PhpArray::new(),
        "Authentication failure, redirect triggered.",
    );
}

#[rstest]
fn testForwardIsLogged(set_up: SetUp) {
    logged(
        &set_up,
        &php_array!["failure_forward" => true],
        "Authentication failure, forward triggered.",
    );
}

#[rstest]
fn testFailurePathCanBeOverwritten(set_up: SetUp) {
    let result = handler(kernel(), &php_array!["failure_path" => "/auth/login"], None)
        .on_authentication_failure(&set_up.request, &set_up.exception)
        .unwrap();

    assert_eq!("https://localhost/auth/login", target_url(&result));
}

#[rstest]
fn testFailurePathCanBeOverwrittenWithRequest(set_up: SetUp) {
    set_attribute(&set_up.request, "_failure_path", Value::from("/auth/login"));

    let result = handler(kernel(), &PhpArray::new(), None)
        .on_authentication_failure(&set_up.request, &set_up.exception)
        .unwrap();

    assert_eq!("https://localhost/auth/login", target_url(&result));
}

#[rstest]
fn testFailurePathCanBeOverwrittenWithNestedAttributeInRequest(set_up: SetUp) {
    set_attribute(
        &set_up.request,
        "_failure_path",
        Value::from(php_array!["value" => "/auth/login"]),
    );

    let result = handler(
        kernel(),
        &php_array!["failure_path_parameter" => "_failure_path[value]"],
        None,
    )
    .on_authentication_failure(&set_up.request, &set_up.exception)
    .unwrap();

    assert_eq!("https://localhost/auth/login", target_url(&result));
}

#[rstest]
fn testFailurePathParameterCanBeOverwritten(set_up: SetUp) {
    set_attribute(
        &set_up.request,
        "_my_failure_path",
        Value::from("/auth/login"),
    );

    let result = handler(
        kernel(),
        &php_array!["failure_path_parameter" => "_my_failure_path"],
        None,
    )
    .on_authentication_failure(&set_up.request, &set_up.exception)
    .unwrap();

    assert_eq!("https://localhost/auth/login", target_url(&result));
}

#[rstest]
fn testFailurePathFromRequestWithInvalidUrl(set_up: SetUp) {
    set_attribute(
        &set_up.request,
        "_my_failure_path",
        Value::from("some_route_name"),
    );
    let logger = Arc::new(DebugLogger::default());

    handler(
        kernel(),
        &php_array!["failure_path_parameter" => "_my_failure_path"],
        Some(logger.clone()),
    )
    .on_authentication_failure(&set_up.request, &set_up.exception)
    .unwrap();

    assert_eq!(
        vec![
            (
                "Ignoring query parameter \"_my_failure_path\": not a valid URL.".to_owned(),
                Context::new()
            ),
            (
                "Authentication failure, redirect triggered.".to_owned(),
                context([("failure_path", Value::from("/login"))])
            ),
        ],
        *logger.calls.lock().unwrap()
    );
}

#[rstest]
fn testAbsoluteUrlRedirectionFromRequest(set_up: SetUp) {
    set_attribute(
        &set_up.request,
        "_my_failure_path",
        Value::from("https://localhost/some-path"),
    );

    let result = handler(
        kernel(),
        &php_array!["failure_path_parameter" => "_my_failure_path"],
        None,
    )
    .on_authentication_failure(&set_up.request, &set_up.exception)
    .unwrap();

    assert_eq!("https://localhost/some-path", target_url(&result));
}

#[rstest]
fn testFailurePathFromRequestIsIgnoredOnForward(set_up: SetUp) {
    set_attribute(
        &set_up.request,
        "_failure_path",
        Value::from("/admin/export-users"),
    );
    let kernel = Arc::new(RecordingKernel::default());

    let result = handler(kernel.clone(), &php_array!["failure_forward" => true], None)
        .on_authentication_failure(&set_up.request, &set_up.exception)
        .unwrap();

    assert!(result.same(&kernel.response));
    let sub_request = kernel.sub_request();
    assert_eq!("/login", path_of(&sub_request));
    assert_exception(&set_up.exception, &authentication_error(&sub_request));
}

#[rstest]
fn testConfiguredFailurePathIsHonoredOnForward(set_up: SetUp) {
    set_attribute(
        &set_up.request,
        "_failure_path",
        Value::from("/admin/export-users"),
    );
    let kernel = Arc::new(RecordingKernel::default());

    handler(
        kernel.clone(),
        &php_array!["failure_forward" => true, "failure_path" => "/auth/login"],
        None,
    )
    .on_authentication_failure(&set_up.request, &set_up.exception)
    .unwrap();

    assert_eq!("/auth/login", path_of(&kernel.sub_request()));
}

#[rstest]
fn testFailurePathFromRequestWithoutHostIsIgnored(set_up: SetUp) {
    for failure_path in [
        "http",
        "httpx",
        "https:",
        "http:///some-path",
        "http:80",
        "httpx:8080",
    ] {
        set_up.request.with_mut(|r| {
            r.attributes_mut()
                .set("_failure_path", Value::from(failure_path));
        });

        let result = handler(kernel(), &PhpArray::new(), None)
            .on_authentication_failure(&set_up.request, &set_up.exception)
            .unwrap();

        assert_eq!("https://localhost/login", target_url(&result));
    }
}

#[rstest]
fn testCustomHttpSchemeRedirectionFromRequest(set_up: SetUp) {
    for failure_path in [
        "http+app://client/return",
        "httpx://localhost/some-path",
        "https+app://client/return",
    ] {
        set_up.request.with_mut(|r| {
            r.attributes_mut()
                .set("_failure_path", Value::from(failure_path));
        });

        let result = handler(kernel(), &PhpArray::new(), None)
            .on_authentication_failure(&set_up.request, &set_up.exception)
            .unwrap();

        assert_eq!(failure_path, target_url(&result));
    }
}
