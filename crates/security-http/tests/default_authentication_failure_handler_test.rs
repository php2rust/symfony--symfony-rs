//! Port of `Tests/Authentication/DefaultAuthenticationFailureHandlerTest.php`.
//! The `HttpUtils` mock that returns the sub-request becomes a kernel that
//! keeps the sub-request it handles: `HttpUtils::createRequest()` made it
//! from the expected path.
//!
//! Upstream: symfony/security-http Tests/Authentication/DefaultAuthenticationFailureHandlerTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Handle, PhpArray, Value, php_array};
use php2rs_rustfony_security_http::authentication::{
    AuthenticationFailureHandlerInterface, AuthenticationSuccessHandlerInterface,
    DefaultAuthenticationFailureHandler, DefaultAuthenticationSuccessHandler,
};
use php2rs_rustfony_security_http::exception_object::ExceptionObject;
use php2rs_rustfony_security_http::http_utils::HttpUtils;
use php2rs_rustfony_security_http::security_request_attributes::SecurityRequestAttributes;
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
use symfony_security_core::authentication::token::{TokenRef, UsernamePasswordToken};
use symfony_security_core::exception::Class;
use symfony_security_core::user::InMemoryUser;

use crate::common::{create_request, http_utils, kernel, mock_session};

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
        None,
    )
}

/// `new DefaultAuthenticationFailureHandler($kernel, new HttpUtils(),
/// $options, null, 'main')`.
fn main_handler(
    kernel: Arc<dyn HttpKernelInterface>,
    options: &PhpArray,
) -> DefaultAuthenticationFailureHandler {
    DefaultAuthenticationFailureHandler::new(
        kernel,
        http_utils(),
        options,
        None,
        Some("main".to_owned()),
    )
}

const TARGET_PATH: &str = "_security.main.target_path";

impl SetUp {
    /// `$this->request->headers->set('Referer', $referer)`.
    fn set_referer(&self, referer: &str) {
        self.request
            .with_mut(|r| r.headers_mut().set(b"Referer", referer, true))
            .unwrap();
    }

    fn fail(&self, handler: &DefaultAuthenticationFailureHandler) -> ResponseHandle {
        handler
            .on_authentication_failure(&self.request, &self.exception)
            .unwrap()
    }

    fn target_path(&self) -> Value {
        self.session.get(TARGET_PATH, Value::Null).unwrap()
    }

    fn succeed(&self, handler: &DefaultAuthenticationSuccessHandler) -> String {
        handler.set_firewall_name("main");
        let user = Arc::new(InMemoryUser::new(Some("john"), None, Vec::new(), true).unwrap());
        let token: TokenRef =
            Arc::new(UsernamePasswordToken::new(user, "main", Vec::new()).unwrap());
        let response = handler
            .on_authentication_success(&self.request, &token)
            .unwrap()
            .unwrap();
        target_url(&response)
    }
}

/// `['use_referer' => true]`.
fn use_referer() -> PhpArray {
    php_array!["use_referer" => true]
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

/// `provideLegacyDefaultOptions()`.
#[rstest]
#[case::missing_use_referer(PhpArray::new(), Value::Null)]
#[case::missing_always_use_default_target_path(
    use_referer(),
    Value::from("https://localhost/test")
)]
fn testSubclassWithLegacyDefaultOptions(
    set_up: SetUp,
    #[case] options: PhpArray,
    #[case] expected_target: Value,
) {
    let handler = main_handler(kernel(), &options).with_default_options(
        php_array![
            "failure_path" => Value::Null,
            "failure_forward" => false,
            "login_path" => "/custom-login",
            "failure_path_parameter" => "_failure_path",
        ],
        &options,
    );
    set_up.set_referer("https://localhost/test");

    let response = set_up.fail(&handler);

    assert_eq!("https://localhost/custom-login", target_url(&response));
    assert_eq!(expected_target, set_up.target_path());
}

#[rstest]
fn testExplicitSuccessTargetPrecedesRetainedReferer(set_up: SetUp) {
    set_up.set_referer("https://localhost/test");
    set_up.fail(&main_handler(kernel(), &use_referer()));
    set_up
        .request
        .with_mut(|r| r.query_mut().set("_target_path", Value::from("/chosen")))
        .unwrap();

    let success_handler =
        DefaultAuthenticationSuccessHandler::new(http_utils(), &PhpArray::new(), None);

    assert_eq!("https://localhost/chosen", set_up.succeed(&success_handler));
    assert_eq!(Value::from("https://localhost/test"), set_up.target_path());
}

#[rstest]
fn testRefererFromAnotherHostIsNotStored(set_up: SetUp) {
    let handler = main_handler(kernel(), &use_referer());

    for referer in [
        "https://external.example/test",
        "https://localhost.external.example/test",
        "https://localhost:8443/test",
        "//external.example/test",
        r"https:\\external.example/test",
        "javascript:alert(1)//localhost/",
    ] {
        set_up.set_referer(referer);
        set_up.fail(&handler);

        assert!(!set_up.session.has(TARGET_PATH).unwrap(), "{referer}");
    }

    set_up.set_referer("http://localhost/test");
    set_up.fail(&handler);

    assert_eq!(Value::from("http://localhost/test"), set_up.target_path());
}

#[rstest]
fn testRefererIsRetainedAfterFailedLogin(set_up: SetUp) {
    let handler = main_handler(kernel(), &use_referer());
    set_up.set_referer("https://localhost/test?filter=value");
    set_up.fail(&handler);

    set_up.set_referer("https://localhost/login");
    set_up.fail(&handler);
    let success_handler =
        DefaultAuthenticationSuccessHandler::new(http_utils(), &use_referer(), None);

    assert_eq!("https://localhost/test", set_up.succeed(&success_handler));
    assert!(!set_up.session.has(TARGET_PATH).unwrap());
}

#[rstest]
fn testRefererDoesNotReplaceStoredTargetPath(set_up: SetUp) {
    set_up
        .session
        .set(TARGET_PATH, Value::from("https://localhost/protected"))
        .unwrap();
    set_up.set_referer("https://localhost/test");
    set_up.fail(&main_handler(kernel(), &use_referer()));

    assert_eq!(
        Value::from("https://localhost/protected"),
        set_up.target_path()
    );
}

#[rstest]
fn testRefererIsNotStoredWhenDisabledOrStateless(set_up: SetUp) {
    set_up.set_referer("https://localhost/test");

    set_up.fail(&main_handler(kernel(), &PhpArray::new()));
    assert!(!set_up.session.has(TARGET_PATH).unwrap());

    set_up.fail(&main_handler(
        kernel(),
        &php_array!["use_referer" => true, "always_use_default_target_path" => true],
    ));
    assert!(!set_up.session.has(TARGET_PATH).unwrap());

    set_up
        .request
        .with_mut(|r| r.attributes_mut().set("_stateless", Value::Bool(true)));
    set_up.fail(&main_handler(kernel(), &use_referer()));
    assert!(!set_up.session.has(TARGET_PATH).unwrap());
}

#[rstest]
fn testLoginRefererIsNotStored(set_up: SetUp) {
    set_up.set_referer("https://localhost/login?error=1");
    set_up.fail(&main_handler(kernel(), &use_referer()));

    assert!(!set_up.session.has(TARGET_PATH).unwrap());
}

/// `['failure_forward' => true, 'use_referer' => true]`.
fn forward_with_referer() -> PhpArray {
    php_array!["failure_forward" => true, "use_referer" => true]
}

#[rstest]
fn testCheckPathRefererIsNotStoredAfterForward(set_up: SetUp) {
    let request = create_request("https://localhost/login_check", "POST", PhpArray::new());
    request
        .with_mut(|r| {
            r.set_session(set_up.session.clone());
            r.headers_mut()
                .set(b"Referer", "https://localhost/login_check?error=1", true)
        })
        .unwrap();
    main_handler(kernel(), &forward_with_referer())
        .on_authentication_failure(&request, &set_up.exception)
        .unwrap();

    assert!(!set_up.session.has(TARGET_PATH).unwrap());
}

#[rstest]
fn testForwardWithRefererAndNoSession(set_up: SetUp) {
    let request = create_request("https://localhost/login_check", "GET", PhpArray::new());
    request
        .with_mut(|r| {
            r.headers_mut()
                .set(b"Referer", "https://localhost/test", true)
        })
        .unwrap();
    let kernel = Arc::new(RecordingKernel::default());

    let response = main_handler(kernel.clone(), &forward_with_referer())
        .on_authentication_failure(&request, &set_up.exception)
        .unwrap();

    assert!(response.same(&kernel.response));
    assert!(!request.with(|r| r.has_session(false)));
}
