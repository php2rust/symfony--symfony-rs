//! Port of ValidationFailedExceptionTest.php.
//!
//! Upstream: symfony/validator Tests/Exception/ValidationFailedExceptionTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpArray, Value};
use php2rs_rustfony_validator::constraint_violation::ConstraintViolation;
use php2rs_rustfony_validator::constraint_violation_list::ConstraintViolationList;
use php2rs_rustfony_validator::exception::Error;
use php2rs_rustfony_validator::http_kernel::register_errors;
use psr_log::LogLevel;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::error_listener::{ErrorListener, ExceptionMapping};
use symfony_http_kernel::event::ExceptionEvent;
use symfony_http_kernel::exception::{HttpException, Throwable};
use symfony_http_kernel::http_kernel::HttpKernelInterface;

/// `createStub(HttpKernelInterface::class)`.
struct StubKernel;

impl HttpKernelInterface for StubKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        unreachable!("no test handles a request")
    }
}

fn create_exception() -> Throwable {
    register_errors();
    let mut violations = ConstraintViolationList::new();
    violations.push(ConstraintViolation::new(
        "This value should not be blank.",
        None,
        PhpArray::new(),
        Value::from("foo"),
        Some("name".to_owned()),
        Value::from(""),
    ));
    Arc::new(Error::validation_failed(Value::from("foo"), violations))
}

/// The event of `$exception` after `logKernelException()` of an
/// `ErrorListener` with `$exceptionsMapping`.
fn logged(exception: Throwable, mapping: Vec<(String, ExceptionMapping)>) -> ExceptionEvent {
    let mut event = ExceptionEvent::new(
        Arc::new(StubKernel),
        Handle::new(Request::default()),
        <dyn HttpKernelInterface>::MAIN_REQUEST,
        exception,
        false,
        None,
    );
    ErrorListener::new(Value::from("not used"), None, false, mapping, Vec::new())
        .log_kernel_exception(&mut event);
    event
}

fn status_code(event: &ExceptionEvent) -> Option<i64> {
    event
        .get_throwable()
        .downcast_ref::<HttpException>()
        .map(HttpException::get_status_code)
}

#[test]
fn testItIsRenderedAsUnprocessableEntity() {
    let event = logged(create_exception(), Vec::new());

    assert_eq!(status_code(&event), Some(422));
}

#[test]
fn testTheViolationsStayReachableFromTheHttpException() {
    let exception = create_exception();
    let event = logged(exception.clone(), Vec::new());

    let throwable = event.get_throwable();
    let previous = throwable
        .downcast_ref::<HttpException>()
        .and_then(HttpException::get_previous);
    assert!(previous.is_some_and(|previous| Arc::ptr_eq(previous, &exception)));
}

#[test]
fn testAnExplicitStatusCodeWins() {
    let event = logged(
        create_exception(),
        vec![(
            "Symfony\\Component\\Validator\\Exception\\ValidationFailedException".to_owned(),
            ExceptionMapping {
                log_level: Some(LogLevel::Warning),
                status_code: Some(400),
                log_channel: None,
            },
        )],
    );

    assert_eq!(status_code(&event), Some(400));
}
