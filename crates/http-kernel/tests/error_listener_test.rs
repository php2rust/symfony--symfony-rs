//! ErrorListenerTest.php at symfony/http-kernel v8.2.3. Names and
//! assertions are PHPUnit's. The test's exception classes are
//! [`ExceptionClass`] declarations with their attributes; a PHP
//! exception's file and line are given with `with_location()` (a Rust
//! error has none, PLAN.md decision 23). The kernel mocks are structs that
//! count their calls.
//!
//! Upstream: symfony/http-kernel Tests/EventListener/ErrorListenerTest.php Tests/Logger.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Handle, PhpArray, Value};
use php2rs_rustfony_http_kernel::argument_resolver::ArgumentResolver;
use php2rs_rustfony_http_kernel::attribute::{WithHttpStatus, WithLogLevel};
use php2rs_rustfony_http_kernel::controller::{
    Controller, ControllerResult, Parameter, ResponseHandle,
};
use php2rs_rustfony_http_kernel::controller_resolver::ClosureObject;
use php2rs_rustfony_http_kernel::error_listener::{ErrorListener, ExceptionMapping};
use php2rs_rustfony_http_kernel::event::{
    ControllerArgumentsEvent, ControllerEvent, ExceptionEvent, ResponseEvent,
};
use php2rs_rustfony_http_kernel::exception::{
    HttpArgs, HttpException, PhpClass, PhpException, Throwable, instance_of, message_of,
};
use php2rs_rustfony_http_kernel::http_kernel::{HttpKernelInterface, KernelEvents, KernelRef};
use php2rs_rustfony_http_kernel::log::logger::{Logger as DefaultLogger, Output};
use php2rs_rustfony_http_kernel::throwable_object::{previous_of, throwable_of};
use php2rs_rustfony_http_kernel::user_exception::{
    ExceptionAttribute, ExceptionClass, ExceptionInterface, ParentClass, UserException,
};
use psr_log::{Context, LogLevel, LoggerInterface};
use rstest::rstest;
use symfony_error_handler::FlattenException;
use symfony_error_handler::engine::{self, ClassEntry};
use symfony_event_dispatcher::{
    ContractsEventDispatcherInterface as _, EventDispatcher, EventDispatcherInterface as _,
};
use symfony_http_foundation::exception::{Class, Error as FoundationError};
use symfony_http_foundation::header_bag::{HeaderValues, ResponseHeaderBag};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;

const MAIN_REQUEST: i64 = <dyn HttpKernelInterface>::MAIN_REQUEST;
const SUB_REQUEST: i64 = <dyn HttpKernelInterface>::SUB_REQUEST;

/// The test file, where the test's exceptions are made.
const FILE: &str =
    "/symfony/src/Symfony/Component/HttpKernel/Tests/EventListener/ErrorListenerTest.php";

const NAMESPACE: &str = "Symfony\\Component\\HttpKernel\\Tests\\EventListener\\";

/// `new $class($message)` at `$line` of the test file.
fn exception(class: PhpClass, message: &str, line: i64) -> Throwable {
    PhpException::new(class, message)
        .with_location(FILE, line)
        .throwable()
}

/// `TestLogger`: `Tests\Logger` (the messages by level) with
/// `countErrors()` = the critical messages.
#[derive(Default)]
struct TestLogger(Mutex<Vec<(LogLevel, String)>>);

impl TestLogger {
    fn get_logs_for_level(&self, level: LogLevel) -> Vec<String> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .filter(|(l, _)| *l == level)
            .map(|(_, m)| m.clone())
            .collect()
    }

    fn count_errors(&self) -> usize {
        self.get_logs_for_level(LogLevel::Critical).len()
    }
}

impl LoggerInterface for TestLogger {
    fn log(&self, level: LogLevel, message: &str, _: Context) {
        self.0.lock().unwrap().push((level, message.to_owned()));
    }
}

/// `new NullLogger()`.
struct NullLogger;

impl LoggerInterface for NullLogger {
    fn log(&self, _: LogLevel, _: &str, _: Context) {}
}

/// `new Response($content, $status, $headers)`.
fn response(content: &str, status: i64, headers: &PhpArray) -> ResponseHandle {
    let headers: Vec<(Vec<u8>, HeaderValues)> = headers
        .iter()
        .map(|(key, value)| {
            (
                key.to_value().to_php_string().unwrap().as_bytes().to_vec(),
                HeaderValues::from(value.to_php_string().unwrap()),
            )
        })
        .collect();
    Handle::new(
        Response::new(
            Some(content),
            status,
            ResponseHeaderBag::new(headers).unwrap(),
        )
        .unwrap(),
    )
}

fn headers(pairs: &[(&str, &str)]) -> PhpArray {
    let mut headers = PhpArray::new();
    for (name, value) in pairs {
        headers.insert(*name, Value::string(*value));
    }
    headers
}

/// `assertEquals($expected, $response)`: equal once the dates are the
/// same.
fn assert_response_equals(expected: &ResponseHandle, actual: Option<&ResponseHandle>) {
    let actual = actual.expect("a response");
    let date = actual.with(|r| r.get_date().unwrap().unwrap());
    expected.with_mut(|r| {
        r.set_date(&date).unwrap();
    });
    let form = |r: &Response| (r.to_php_string(), r.get_charset().cloned());
    assert_eq!(expected.with(form), actual.with(form));
}

/// `TestKernel`: `new Response('foo')`, with the status code and headers
/// of an `HttpExceptionInterface` exception.
struct TestKernel;

impl HttpKernelInterface for TestKernel {
    fn handle(
        &self,
        request: &RequestHandle,
        _: i64,
        _: bool,
    ) -> Result<ResponseHandle, Throwable> {
        let e = request.with(|r| r.attributes().get("exception", Value::Null));
        let http = throwable_of(&e).and_then(|e| {
            e.downcast_ref::<HttpException>()
                .map(|e| (e.get_status_code(), e.get_headers().clone()))
        });
        Ok(match http {
            Some((status, headers)) => response("foo", status, &headers),
            None => response("foo", 200, &PhpArray::new()),
        })
    }
}

/// `TestKernelThatThrowsException`.
struct TestKernelThatThrowsException;

impl HttpKernelInterface for TestKernelThatThrowsException {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        Err(exception(PhpClass::RuntimeException, "bar", 424))
    }
}

/// `$this->createMock(HttpKernelInterface::class)` whose `handle()`
/// returns `new Response($request->getRequestFormat())`, counting calls.
#[derive(Default)]
struct FormatKernel(AtomicUsize);

impl HttpKernelInterface for FormatKernel {
    fn handle(
        &self,
        request: &RequestHandle,
        _: i64,
        _: bool,
    ) -> Result<ResponseHandle, Throwable> {
        self.0.fetch_add(1, Ordering::SeqCst);
        let format = request
            .with_mut(|r| r.get_request_format(Some("html")))
            .unwrap()
            .unwrap_or_default();
        Ok(response(&format.to_string_lossy(), 200, &PhpArray::new()))
    }
}

fn event(kernel: KernelRef, throwable: Throwable) -> ExceptionEvent {
    ExceptionEvent::new(
        kernel,
        Handle::new(Request::default()),
        MAIN_REQUEST,
        throwable,
        false,
        None,
    )
}

fn mapping(
    log_level: Option<LogLevel>,
    status_code: Option<i64>,
    log_channel: Option<&str>,
) -> ExceptionMapping {
    ExceptionMapping {
        log_level,
        status_code,
        log_channel: log_channel.map(str::to_owned),
    }
}

fn listener(
    logger: Option<Arc<dyn LoggerInterface>>,
    exceptions_mapping: Vec<(&str, ExceptionMapping)>,
    loggers: Vec<(&str, Arc<dyn LoggerInterface>)>,
) -> ErrorListener {
    ErrorListener::new(
        Value::string("not used"),
        logger,
        false,
        exceptions_mapping
            .into_iter()
            .map(|(class, m)| (class.to_owned(), m))
            .collect(),
        loggers
            .into_iter()
            .map(|(name, l)| (name.to_owned(), l))
            .collect(),
    )
}

// The test file's exception classes.

/// `UserProvidedHttpStatusCodeAttribute(headers: ['name' => 'value'])`:
/// a `WithHttpStatus` subclass with status 208.
fn with_custom_user_provided_attribute() -> Throwable {
    let attribute = WithHttpStatus::new(208, headers(&[("name", "value")])).of_class(
        "Symfony\\Component\\HttpKernel\\Tests\\EventListener\\UserProvidedHttpStatusCodeAttribute",
    );
    let class = ExceptionClass::new(
        "Symfony\\Component\\HttpKernel\\Tests\\EventListener\\WithCustomUserProvidedAttribute",
    )
    .with_attribute(ExceptionAttribute::WithHttpStatus(attribute));
    UserException::new(Arc::new(class), "").throwable()
}

fn general_attribute() -> ExceptionAttribute {
    ExceptionAttribute::WithHttpStatus(WithHttpStatus::new(412, headers(&[("some", "thing")])))
}

fn with_general_attribute_class() -> Arc<ExceptionClass> {
    Arc::new(
        ExceptionClass::new(
            "Symfony\\Component\\HttpKernel\\Tests\\EventListener\\WithGeneralAttribute",
        )
        .with_attribute(general_attribute()),
    )
}

fn with_general_attribute() -> Throwable {
    UserException::new(with_general_attribute_class(), "").throwable()
}

fn child_of_with_general_attribute() -> Throwable {
    let class = ExceptionClass::new(
        "Symfony\\Component\\HttpKernel\\Tests\\EventListener\\ChildOfWithGeneralAttribute",
    )
    .extends(ParentClass::Class(with_general_attribute_class()));
    UserException::new(Arc::new(class), "").throwable()
}

fn implementing_interface_with_general_attribute() -> Throwable {
    let interface = ExceptionInterface::new(
        "Symfony\\Component\\HttpKernel\\Tests\\EventListener\\InterfaceWithGeneralAttribute",
    )
    .with_attribute(general_attribute());
    let class = ExceptionClass::new(
        "Symfony\\Component\\HttpKernel\\Tests\\EventListener\\ImplementingInterfaceWithGeneralAttribute",
    )
    .implements(Arc::new(interface));
    UserException::new(Arc::new(class), "").throwable()
}

fn warning_attribute() -> ExceptionAttribute {
    ExceptionAttribute::WithLogLevel(WithLogLevel::new("warning").unwrap())
}

const WARNING_WITH_LOG_LEVEL_ATTRIBUTE: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\EventListener\\WarningWithLogLevelAttribute";

fn warning_with_log_level_attribute_class() -> Arc<ExceptionClass> {
    Arc::new(
        ExceptionClass::new(WARNING_WITH_LOG_LEVEL_ATTRIBUTE).with_attribute(warning_attribute()),
    )
}

fn warning_with_log_level_attribute() -> Throwable {
    UserException::new(warning_with_log_level_attribute_class(), "").throwable()
}

fn child_of_warning_with_log_level_attribute() -> Throwable {
    let class = ExceptionClass::new(
        "Symfony\\Component\\HttpKernel\\Tests\\EventListener\\ChildOfWarningWithLogLevelAttribute",
    )
    .extends(ParentClass::Class(warning_with_log_level_attribute_class()));
    UserException::new(Arc::new(class), "").throwable()
}

fn implementing_interface_with_log_level_attribute() -> Throwable {
    let interface = ExceptionInterface::new(
        "Symfony\\Component\\HttpKernel\\Tests\\EventListener\\InterfaceWithLogLevelAttribute",
    )
    .with_attribute(warning_attribute());
    let class = ExceptionClass::new(
        "Symfony\\Component\\HttpKernel\\Tests\\EventListener\\ImplementingInterfaceWithLogLevelAttribute",
    )
    .implements(Arc::new(interface));
    UserException::new(Arc::new(class), "").throwable()
}

const WITH_GENERAL_ATTRIBUTE: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\EventListener\\WithGeneralAttribute";

#[test]
fn testConstruct() {
    let logger: Arc<dyn LoggerInterface> = Arc::new(TestLogger::default());
    let l = ErrorListener::new(
        Value::string("foo"),
        Some(logger.clone()),
        false,
        Vec::new(),
        Vec::new(),
    );

    assert!(std::ptr::addr_eq(
        Arc::as_ptr(l.logger().unwrap()),
        Arc::as_ptr(&logger)
    ));
    assert!(Value::string("foo").identical(l.controller()));
}

/// `provider()`: one `\Exception('foo')` in two events, the second with a
/// kernel that throws.
fn provider() -> (ExceptionEvent, ExceptionEvent) {
    let request = Handle::new(Request::default());
    let exception = exception(PhpClass::Exception, "foo", 289);
    let event = ExceptionEvent::new(
        Arc::new(TestKernel),
        request.clone(),
        MAIN_REQUEST,
        exception.clone(),
        false,
        None,
    );
    let event2 = ExceptionEvent::new(
        Arc::new(TestKernelThatThrowsException),
        request,
        MAIN_REQUEST,
        exception,
        false,
        None,
    );
    (event, event2)
}

fn handle(l: &ErrorListener) {
    let (mut event, mut event2) = provider();
    l.log_kernel_exception(&mut event);
    l.on_kernel_exception(&mut event).unwrap();

    assert_response_equals(
        &response("foo", 200, &PhpArray::new()),
        event.get_response(),
    );

    l.log_kernel_exception(&mut event2);
    let Err(e) = l.on_kernel_exception(&mut event2) else {
        panic!("RuntimeException expected");
    };
    assert!(instance_of(&*e, "RuntimeException"));
    assert_eq!(message_of(&*e), "bar");
    assert_eq!(message_of(&*previous_of(&*e).unwrap()), "foo");
}

#[test]
fn testHandleWithoutLogger() {
    let l = ErrorListener::new(Value::string("foo"), None, false, Vec::new(), Vec::new());
    handle(&l);
}

#[test]
fn testHandleWithLogger() {
    let logger = Arc::new(TestLogger::default());

    let l = ErrorListener::new(
        Value::string("foo"),
        Some(logger.clone()),
        false,
        Vec::new(),
        Vec::new(),
    );
    handle(&l);

    assert_eq!(3, logger.count_errors());
    let logs = logger.get_logs_for_level(LogLevel::Critical);
    assert_eq!(3, logs.len());
    assert!(
        logs[0]
            .starts_with("Uncaught PHP Exception Exception: \"foo\" at ErrorListenerTest.php line")
    );
    assert!(
        logs[1]
            .starts_with("Uncaught PHP Exception Exception: \"foo\" at ErrorListenerTest.php line")
    );
    assert!(logs[2].starts_with(
        "Exception thrown when handling an exception (RuntimeException: bar at ErrorListenerTest.php line"
    ));
}

#[test]
fn testHandleWithLoggerAndCustomConfiguration() {
    let mut event = event(
        Arc::new(TestKernel),
        exception(PhpClass::RuntimeException, "bar", 111),
    );
    let logger = Arc::new(TestLogger::default());
    let l = listener(
        Some(logger.clone()),
        vec![(
            "RuntimeException",
            mapping(Some(LogLevel::Warning), Some(401), None),
        )],
        Vec::new(),
    );
    l.log_kernel_exception(&mut event);
    l.on_kernel_exception(&mut event).unwrap();

    assert_response_equals(
        &response("foo", 401, &PhpArray::new()),
        event.get_response(),
    );

    assert_eq!(0, logger.count_errors());
    assert_eq!(0, logger.get_logs_for_level(LogLevel::Critical).len());
    assert_eq!(1, logger.get_logs_for_level(LogLevel::Warning).len());
}

#[test]
fn testHandleWithLogLevelAttribute() {
    let mut event = event(
        Arc::new(TestKernel),
        child_of_warning_with_log_level_attribute(),
    );
    let logger = Arc::new(TestLogger::default());
    let l = listener(Some(logger.clone()), Vec::new(), Vec::new());

    l.log_kernel_exception(&mut event);
    l.on_kernel_exception(&mut event).unwrap();

    assert_eq!(0, logger.count_errors());
    assert_eq!(0, logger.get_logs_for_level(LogLevel::Critical).len());
    assert_eq!(1, logger.get_logs_for_level(LogLevel::Warning).len());
}

#[test]
fn testHandleWithLogChannel() {
    let mut event = event(
        Arc::new(TestKernel),
        exception(PhpClass::RuntimeException, "bar", 147),
    );

    let default_logger = Arc::new(TestLogger::default());
    let channel_loger = Arc::new(TestLogger::default());

    let l = listener(
        Some(default_logger.clone()),
        vec![
            (
                "RuntimeException",
                mapping(Some(LogLevel::Warning), Some(401), Some("channel")),
            ),
            ("Exception", mapping(Some(LogLevel::Error), Some(402), None)),
        ],
        vec![("channel", channel_loger.clone())],
    );

    l.log_kernel_exception(&mut event);
    l.on_kernel_exception(&mut event).unwrap();

    assert_eq!(0, default_logger.get_logs_for_level(LogLevel::Error).len());
    assert_eq!(
        0,
        default_logger.get_logs_for_level(LogLevel::Warning).len()
    );
    assert_eq!(0, channel_loger.get_logs_for_level(LogLevel::Error).len());
    assert_eq!(1, channel_loger.get_logs_for_level(LogLevel::Warning).len());
}

#[test]
fn testHandleWithLoggerChannelNotUsed() {
    let mut event = event(
        Arc::new(TestKernel),
        exception(PhpClass::RuntimeException, "bar", 176),
    );
    let default_logger = Arc::new(TestLogger::default());
    let channel_loger = Arc::new(TestLogger::default());
    let l = listener(
        Some(default_logger.clone()),
        vec![
            (
                "RuntimeException",
                mapping(Some(LogLevel::Warning), Some(401), None),
            ),
            (
                "ErrorException",
                mapping(Some(LogLevel::Error), Some(402), Some("channel")),
            ),
        ],
        vec![("channel", channel_loger.clone())],
    );
    l.log_kernel_exception(&mut event);
    l.on_kernel_exception(&mut event).unwrap();

    assert_eq!(0, default_logger.count_errors());
    assert_eq!(
        0,
        default_logger.get_logs_for_level(LogLevel::Critical).len()
    );
    assert_eq!(
        1,
        default_logger.get_logs_for_level(LogLevel::Warning).len()
    );
    assert_eq!(0, channel_loger.get_logs_for_level(LogLevel::Warning).len());
    assert_eq!(0, channel_loger.get_logs_for_level(LogLevel::Error).len());
    assert_eq!(
        0,
        channel_loger.get_logs_for_level(LogLevel::Critical).len()
    );
}

#[test]
fn testHandleClassImplementingInterfaceWithLogLevelAttribute() {
    let mut event = event(
        Arc::new(TestKernel),
        implementing_interface_with_log_level_attribute(),
    );
    let logger = Arc::new(TestLogger::default());
    let l = listener(Some(logger.clone()), Vec::new(), Vec::new());

    l.log_kernel_exception(&mut event);
    l.on_kernel_exception(&mut event).unwrap();

    assert_eq!(0, logger.count_errors());
    assert_eq!(0, logger.get_logs_for_level(LogLevel::Critical).len());
    assert_eq!(1, logger.get_logs_for_level(LogLevel::Warning).len());
}

#[test]
fn testHandleWithLogLevelAttributeAndCustomConfiguration() {
    let mut event = event(Arc::new(TestKernel), warning_with_log_level_attribute());
    let logger = Arc::new(TestLogger::default());
    let l = listener(
        Some(logger.clone()),
        vec![(
            WARNING_WITH_LOG_LEVEL_ATTRIBUTE,
            mapping(Some(LogLevel::Info), Some(401), None),
        )],
        Vec::new(),
    );
    l.log_kernel_exception(&mut event);
    l.on_kernel_exception(&mut event).unwrap();

    assert_eq!(0, logger.count_errors());
    assert_eq!(0, logger.get_logs_for_level(LogLevel::Warning).len());
    assert_eq!(1, logger.get_logs_for_level(LogLevel::Info).len());
}

/// `exceptionWithAttributeProvider()`.
fn exception_with_attribute_provider() -> Vec<(Throwable, i64, PhpArray)> {
    vec![
        (
            with_custom_user_provided_attribute(),
            208,
            headers(&[("name", "value")]),
        ),
        (with_general_attribute(), 412, headers(&[("some", "thing")])),
        (
            child_of_with_general_attribute(),
            412,
            headers(&[("some", "thing")]),
        ),
        (
            implementing_interface_with_general_attribute(),
            412,
            headers(&[("some", "thing")]),
        ),
    ]
}

#[test]
fn testHandleHttpAttribute() {
    for (exception, expected_status_code, expected_headers) in exception_with_attribute_provider() {
        let mut event = event(Arc::new(TestKernel), exception);
        let l = listener(None, Vec::new(), Vec::new());
        l.log_kernel_exception(&mut event);
        l.on_kernel_exception(&mut event).unwrap();

        assert_response_equals(
            &response("foo", expected_status_code, &expected_headers),
            event.get_response(),
        );
    }
}

/// The `#[WithHttpStatus]` attributes of the signed URI exceptions.
#[rstest]
#[case::expired(Class::ExpiredSignedUri, 403)]
#[case::unsigned(Class::UnsignedUri, 404)]
#[case::unverified(Class::UnverifiedSignedUri, 404)]
#[case::no_attribute(Class::Logic, 200)]
fn the_signed_uri_exceptions_have_a_status(#[case] class: Class, #[case] status: i64) {
    let exception = Arc::new(FoundationError::new(class, "foo"));
    let mut event = event(Arc::new(TestKernel), exception);
    let l = listener(None, Vec::new(), Vec::new());
    l.log_kernel_exception(&mut event);
    l.on_kernel_exception(&mut event).unwrap();

    assert_response_equals(
        &response("foo", status, &PhpArray::new()),
        event.get_response(),
    );
}

#[test]
fn testHandleCustomConfigurationAndHttpAttribute() {
    let mut event = event(Arc::new(TestKernel), with_general_attribute());
    let l = listener(
        None,
        vec![(
            WITH_GENERAL_ATTRIBUTE,
            mapping(Some(LogLevel::Warning), Some(401), None),
        )],
        Vec::new(),
    );
    l.log_kernel_exception(&mut event);
    l.on_kernel_exception(&mut event).unwrap();

    assert_response_equals(
        &response("foo", 401, &PhpArray::new()),
        event.get_response(),
    );
}

/// `ErrorLevelNotFoundHttpException`: a 404 with
/// `#[WithLogLevel(LogLevel::ERROR)]`. An `HttpException` has no
/// subclasses in Rust, so the class has the status as an attribute.
fn error_level_not_found_http_exception() -> Throwable {
    let class = ExceptionClass::new(
        "Symfony\\Component\\HttpKernel\\Tests\\EventListener\\ErrorLevelNotFoundHttpException",
    )
    .with_attribute(ExceptionAttribute::WithHttpStatus(WithHttpStatus::new(
        404,
        PhpArray::new(),
    )))
    .with_attribute(ExceptionAttribute::WithLogLevel(
        WithLogLevel::new("error").unwrap(),
    ));
    UserException::new(Arc::new(class), "").throwable()
}

fn not_found() -> Throwable {
    HttpException::not_found(HttpArgs::default()).throwable()
}

fn http(status_code: i64) -> Throwable {
    HttpException::new(status_code, HttpArgs::default()).throwable()
}

#[rstest]
#[case::found(http(302), LogLevel::Warning, None)]
#[case::not_found(not_found(), LogLevel::Warning, None)]
#[case::unprocessable_entity(
    HttpException::unprocessable_entity(HttpArgs::default()).throwable(),
    LogLevel::Warning,
    None
)]
#[case::client_closed_request(http(499), LogLevel::Warning, None)]
#[case::internal_server_error(http(500), LogLevel::Critical, None)]
#[case::service_unavailable(
    HttpException::service_unavailable(Value::Null, HttpArgs::default()).throwable(),
    LogLevel::Critical,
    None
)]
#[case::not_an_http_exception(
    exception(PhpClass::RuntimeException, "", 128),
    LogLevel::Critical,
    None
)]
#[case::not_found_with_configured_log_level(
    not_found(),
    LogLevel::Error,
    Some(mapping(Some(LogLevel::Error), None, None))
)]
#[case::not_found_with_log_level_attribute(
    error_level_not_found_http_exception(),
    LogLevel::Error,
    None
)]
fn testLogLevel(
    #[case] exception: Throwable,
    #[case] expected_level: LogLevel,
    #[case] not_found_mapping: Option<ExceptionMapping>,
) {
    let exceptions_mapping = not_found_mapping
        .map(|mapping| {
            (
                "Symfony\\Component\\HttpKernel\\Exception\\NotFoundHttpException",
                mapping,
            )
        })
        .into_iter()
        .collect();
    let logger = Arc::new(TestLogger::default());
    let l = listener(Some(logger.clone()), exceptions_mapping, Vec::new());
    l.log_kernel_exception(&mut event(Arc::new(TestKernel), exception));

    assert_eq!(1, logger.get_logs_for_level(expected_level).len());
}

/// Declares an anonymous class that extends `parent`, and gives its name.
fn anonymous_class(parent: &str, line: i64) -> &'static str {
    let name: &'static str = format!("{parent}@anonymous\0{FILE}:{line}$0").leak();
    engine::declare_class(ClassEntry::class(name).extends(parent));
    name
}

/// A kernel whose `handle()` throws the exception.
struct ThrowingKernel(Throwable);

impl HttpKernelInterface for ThrowingKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        Err(self.0.clone())
    }
}

#[test]
fn testLogMessagesNameAnonymousClasses() {
    let message = format!("Cannot use \"{}\".", anonymous_class("ArrayObject", 352));
    let throwable = |parent: PhpClass, name: &str, line: i64| {
        let class =
            ExceptionClass::new(anonymous_class(name, line)).extends(ParentClass::Builtin(parent));
        UserException::new(Arc::new(class), message.as_str())
            .with_location(FILE, line)
            .throwable()
    };
    let exception = throwable(PhpClass::RuntimeException, "RuntimeException", 353);
    let handling_exception = throwable(PhpClass::LogicException, "LogicException", 354);

    let logger = Arc::new(TestLogger::default());
    let l = listener(Some(logger.clone()), Vec::new(), Vec::new());
    let mut event = event(
        Arc::new(ThrowingKernel(handling_exception.clone())),
        exception,
    );
    l.log_kernel_exception(&mut event);

    let e = l.on_kernel_exception(&mut event).unwrap_err();
    assert!(instance_of(&*e, "LogicException"));
    assert_eq!(message_of(&*handling_exception), message_of(&*e));

    assert_eq!(
        vec![
            "Uncaught PHP Exception RuntimeException@anonymous: \"Cannot use \"ArrayObject@anonymous\".\" at ErrorListenerTest.php line 353".to_owned(),
            "Exception thrown when handling an exception (LogicException@anonymous: Cannot use \"ArrayObject@anonymous\". at ErrorListenerTest.php line 354)".to_owned(),
        ],
        logger.get_logs_for_level(LogLevel::Critical)
    );
}

/// One `provideLogLevelsForGivenStatusCode()` case: its name, the
/// exception, the expected level and the exceptions mapping.
type LogLevelCase = (
    &'static str,
    Throwable,
    LogLevel,
    Vec<(&'static str, ExceptionMapping)>,
);

/// `provideLogLevelsForGivenStatusCode()`.
fn provide_log_levels_for_given_status_code() -> Vec<LogLevelCase> {
    vec![
        (
            "client error from config",
            exception(PhpClass::RuntimeException, "", 268),
            LogLevel::Warning,
            vec![("RuntimeException", mapping(None, Some(404), None))],
        ),
        (
            "client error from attribute",
            with_general_attribute(),
            LogLevel::Warning,
            Vec::new(),
        ),
        (
            "server error from config",
            HttpException::not_found(HttpArgs::default()).throwable(),
            LogLevel::Critical,
            vec![(
                "Symfony\\Component\\HttpKernel\\Exception\\NotFoundHttpException",
                mapping(None, Some(503), None),
            )],
        ),
        (
            "log level from attribute",
            warning_with_log_level_attribute(),
            LogLevel::Warning,
            vec![(
                WARNING_WITH_LOG_LEVEL_ATTRIBUTE,
                mapping(None, Some(503), None),
            )],
        ),
        (
            "log level from config",
            with_general_attribute(),
            LogLevel::Notice,
            vec![(
                WITH_GENERAL_ATTRIBUTE,
                mapping(Some(LogLevel::Notice), None, None),
            )],
        ),
    ]
}

#[test]
fn testLogLevelFollowsGivenStatusCode() {
    for (name, exception, expected_log_level, exceptions_mapping) in
        provide_log_levels_for_given_status_code()
    {
        let logger = Arc::new(TestLogger::default());
        let l = listener(Some(logger.clone()), exceptions_mapping, Vec::new());
        l.log_kernel_exception(&mut event(Arc::new(TestKernel), exception));

        assert_eq!(
            1,
            logger.get_logs_for_level(expected_log_level).len(),
            "{name}"
        );
    }
}

#[test]
fn testSubRequestFormat() {
    let listener = ErrorListener::new(
        Value::string("foo"),
        Some(Arc::new(NullLogger)),
        false,
        Vec::new(),
        Vec::new(),
    );

    let kernel = Arc::new(FormatKernel::default());

    let mut request = Request::create("/").unwrap();
    request.set_request_format(Some("xml".into()));

    let mut event = ExceptionEvent::new(
        kernel.clone(),
        Handle::new(request),
        MAIN_REQUEST,
        exception(PhpClass::Exception, "foo", 308),
        false,
        None,
    );
    listener.on_kernel_exception(&mut event).unwrap();

    let response = event.get_response().unwrap();
    assert_eq!(
        response.with(|r| r.get_content().cloned().unwrap_or_default()),
        "xml"
    );
    assert_eq!(1, kernel.0.load(Ordering::SeqCst));
}

#[test]
fn testCSPHeaderIsRemoved() {
    let dispatcher = EventDispatcher::new();
    let kernel = Arc::new(FormatKernel::default());

    let listener = ErrorListener::new(
        Value::string("foo"),
        Some(Arc::new(NullLogger)),
        true,
        Vec::new(),
        Vec::new(),
    );

    dispatcher.add_subscriber(Arc::new(listener)).unwrap();

    let request = Handle::new(Request::create("/").unwrap());
    let mut event = ExceptionEvent::new(
        kernel.clone(),
        request.clone(),
        MAIN_REQUEST,
        exception(PhpClass::Exception, "foo", 326),
        false,
        None,
    );
    dispatcher
        .dispatch(&mut event, Some(KernelEvents::EXCEPTION))
        .unwrap();

    let response = response(
        "",
        200,
        &headers(&[("content-security-policy", "style-src 'self'")]),
    );
    assert!(response.with(|r| r.headers().has("content-security-policy")));

    let mut event = ResponseEvent::new(
        kernel.clone(),
        request,
        MAIN_REQUEST,
        response.clone(),
        None,
    );
    dispatcher
        .dispatch(&mut event, Some(KernelEvents::RESPONSE))
        .unwrap();

    assert!(
        !response.with(|r| r.headers().has("content-security-policy")),
        "CSP header has been removed"
    );
    assert_eq!(1, kernel.0.load(Ordering::SeqCst));
}

#[test]
fn testTerminating() {
    let listener = ErrorListener::new(
        Value::string("foo"),
        Some(Arc::new(NullLogger)),
        false,
        Vec::new(),
        Vec::new(),
    );

    let kernel = Arc::new(FormatKernel::default());

    let request = Handle::new(Request::create("/").unwrap());

    let mut event = ExceptionEvent::new(
        kernel.clone(),
        request,
        MAIN_REQUEST,
        exception(PhpClass::Exception, "foo", 347),
        true,
        None,
    );
    listener.on_kernel_exception(&mut event).unwrap();
    assert_eq!(0, kernel.0.load(Ordering::SeqCst));
}

/// `$this->createStub(HttpKernelInterface::class)` whose `handle()`
/// resolves the controller's arguments, runs `onControllerArguments()`
/// and calls the controller.
struct ArgumentsKernel {
    listener: Mutex<Option<Arc<ErrorListener>>>,
    controller: Value,
}

impl HttpKernelInterface for ArgumentsKernel {
    fn handle(
        &self,
        request: &RequestHandle,
        _: i64,
        _: bool,
    ) -> Result<ResponseHandle, Throwable> {
        let attribute = request.with(|r| r.attributes().get("_controller", Value::Null));
        assert!(self.controller.identical(&attribute));
        let Value::Object(object) = &attribute else {
            panic!("a closure");
        };
        let controller = object
            .downcast_ref::<ClosureObject>()
            .unwrap()
            .controller()
            .clone();
        let arguments = ArgumentResolver::default().get_arguments(request, &controller, None)?;
        let kernel: KernelRef = Arc::new(TestKernel);
        let event = ControllerArgumentsEvent::new(
            kernel.clone(),
            ControllerEvent::new(
                kernel,
                controller.clone(),
                request.clone(),
                Some(SUB_REQUEST),
            ),
            arguments,
            request.clone(),
            Some(SUB_REQUEST),
        );
        let listener = self.listener.lock().unwrap().clone().unwrap();
        listener.on_controller_arguments(&event);

        match controller.call(&event.get_arguments())? {
            ControllerResult::Response(response) => Ok(response),
            ControllerResult::Value(_) => panic!("a response"),
        }
    }
}

/// `new Response('OK: '.$exception->getMessage())`.
fn ok(exception: &Value) -> ControllerResult {
    let Value::Object(object) = exception else {
        panic!("an object");
    };
    let message = object.call_method("getMessage", &[]).unwrap().unwrap();
    ControllerResult::Response(response(
        &format!("OK: {}", message.to_php_string().unwrap().to_string_lossy()),
        200,
        &PhpArray::new(),
    ))
}

/// `controllerProvider()`.
fn controller_provider() -> Vec<Controller> {
    vec![
        Controller::new(|arguments| Ok(ok(&arguments[0])))
            .with_parameters([Parameter::new("exception").typed(FlattenException::CLASS)]),
        Controller::new(|arguments| {
            let Value::Object(object) = &arguments[0] else {
                panic!("an object");
            };
            assert!(object.instance_of(FlattenException::CLASS));
            Ok(ok(&arguments[0]))
        })
        .with_parameters([Parameter::new("exception")]),
        Controller::new(|arguments| Ok(ok(&arguments[0])))
            .with_parameters([Parameter::new("exception").typed("Throwable")]),
    ]
}

#[test]
fn testOnControllerArguments() {
    for controller in controller_provider() {
        let controller = Value::new_object(ClosureObject::new(
            "{closure}",
            Some(format!("{NAMESPACE}ErrorListenerTest")),
            true,
            Vec::<String>::new(),
            controller,
        ));
        let listener = Arc::new(ErrorListener::new(
            controller.clone(),
            Some(Arc::new(NullLogger)),
            true,
            Vec::new(),
            Vec::new(),
        ));

        let kernel = Arc::new(ArgumentsKernel {
            listener: Mutex::new(Some(listener.clone())),
            controller,
        });

        let mut event = ExceptionEvent::new(
            kernel,
            Handle::new(Request::create("/").unwrap()),
            MAIN_REQUEST,
            exception(PhpClass::Exception, "foo", 366),
            false,
            None,
        );
        listener.on_kernel_exception(&mut event).unwrap();

        assert_eq!(
            event
                .get_response()
                .unwrap()
                .with(|r| r.get_content().cloned().unwrap_or_default()),
            "OK: foo"
        );
    }
}

/// A kernel whose `handle()` throws `new \RuntimeException('Invalid
/// "{exception}" in the error page.')`.
#[derive(Default)]
struct FailingKernel(AtomicUsize);

impl HttpKernelInterface for FailingKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Err(exception(
            PhpClass::RuntimeException,
            "Invalid \"{exception}\" in the error page.",
            1,
        ))
    }
}

#[test]
fn testExceptionMessageIsNotInterpolated() {
    let output = std::env::temp_dir().join(format!("sf_error_listener_{}.log", std::process::id()));
    let _ = std::fs::remove_file(&output);
    let kernel = Arc::new(FailingKernel::default());
    let mut event = event(
        kernel.clone(),
        exception(PhpClass::RuntimeException, "Invalid \"{exception}\".", 1),
    );

    let logger = DefaultLogger::new(
        Some("debug"),
        Output::Path(output.to_string_lossy().into_owned()),
        None,
        None,
        false,
        0,
    )
    .unwrap();
    let l = ErrorListener::new(
        Value::string("foo"),
        Some(Arc::new(logger)),
        false,
        Vec::new(),
        Vec::new(),
    );
    l.log_kernel_exception(&mut event);
    let Err(e) = l.on_kernel_exception(&mut event) else {
        panic!("RuntimeException expected");
    };

    let logs = std::fs::read_to_string(&output).unwrap();
    let _ = std::fs::remove_file(&output);
    assert_eq!(
        message_of(&*e),
        "Invalid \"{exception}\" in the error page."
    );
    assert_eq!(1, kernel.0.load(Ordering::SeqCst));
    assert!(
        logs.contains(
            "Uncaught PHP Exception RuntimeException: \"Invalid \"{ exception }\".\" at "
        ),
        "{logs}"
    );
    assert!(
        logs.contains("Exception thrown when handling an exception (RuntimeException: Invalid \"{ exception }\" in the error page. at "),
        "{logs}"
    );
    assert!(!logs.contains("Stack trace:"), "{logs}");
}
