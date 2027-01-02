//! The FlattenExceptionTest.php tests (symfony/error-handler v8.2.3)
//! that flatten http-kernel exceptions: they are here, as http-kernel
//! depends on symfony-error-handler. The kernel's throwables are read
//! through [`ErrorView`]; `\DivisionByZeroError` is a [`Thrown`].
//!
//! Upstream: symfony/error-handler Tests/Exception/FlattenExceptionTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_rustfony_http_kernel::exception::{
    HttpArgs, HttpException, PhpClass, PhpException, Throwable,
};
use php2rs_rustfony_http_kernel::throwable_object::ErrorView;
use symfony_error_handler::FlattenException;
use symfony_http_foundation::exception::{Class, Error as FoundationError};

fn flatten(exception: &Throwable, status_code: Option<i64>) -> FlattenException {
    FlattenException::create_from_throwable(&ErrorView(&**exception), status_code, PhpArray::new())
}

fn runtime_exception() -> Throwable {
    PhpException::new(PhpClass::RuntimeException, "").throwable()
}

fn division_by_zero_error() -> Throwable {
    Arc::new(Thrown::new("DivisionByZeroError", "", 0))
}

fn http(e: HttpException) -> Throwable {
    e.throwable()
}

#[test]
fn testStatusCode() {
    let none = HttpArgs::default;
    let cases: Vec<(Throwable, Option<i64>, i64)> = vec![
        (runtime_exception(), Some(403), 403),
        (runtime_exception(), None, 500),
        (division_by_zero_error(), Some(403), 403),
        (division_by_zero_error(), None, 500),
        (http(HttpException::not_found(none())), None, 404),
        (
            http(HttpException::unauthorized(
                "Basic realm=\"My Realm\"",
                none(),
            )),
            None,
            401,
        ),
        (http(HttpException::bad_request(none())), None, 400),
        (http(HttpException::not_acceptable(none())), None, 406),
        (http(HttpException::conflict(none())), None, 409),
        (
            http(HttpException::method_not_allowed(["POST"], none())),
            None,
            405,
        ),
        (http(HttpException::access_denied(none())), None, 403),
        (http(HttpException::gone(none())), None, 410),
        (http(HttpException::length_required(none())), None, 411),
        (http(HttpException::precondition_failed(none())), None, 412),
        (
            http(HttpException::precondition_required(none())),
            None,
            428,
        ),
        (
            http(HttpException::service_unavailable(Value::Null, none())),
            None,
            503,
        ),
        (
            http(HttpException::too_many_requests(Value::Null, none())),
            None,
            429,
        ),
        (
            http(HttpException::unsupported_media_type(none())),
            None,
            415,
        ),
        (
            Arc::new(FoundationError::new(Class::SuspiciousOperation, "")),
            None,
            400,
        ),
    ];
    for (i, (exception, status_code, expected)) in cases.iter().enumerate() {
        let flattened = flatten(exception, *status_code);
        assert_eq!(*expected, flattened.get_status_code(), "case {i}");
    }
}

fn headers(name: &str, value: Value) -> PhpArray {
    let mut headers = PhpArray::new();
    headers.insert(name, value);
    headers
}

#[test]
fn testHeadersForHttpException() {
    let none = HttpArgs::default;
    let date = || Value::string("Fri, 31 Dec 1999 23:59:59 GMT");
    let cases: Vec<(HttpException, PhpArray)> = vec![
        (
            HttpException::method_not_allowed(["POST"], none()),
            headers("Allow", Value::string("POST")),
        ),
        (
            HttpException::unauthorized("Basic realm=\"My Realm\"", none()),
            headers(
                "WWW-Authenticate",
                Value::string("Basic realm=\"My Realm\""),
            ),
        ),
        (
            HttpException::service_unavailable(date(), none()),
            headers("Retry-After", date()),
        ),
        (
            HttpException::service_unavailable(Value::Int(120), none()),
            headers("Retry-After", Value::Int(120)),
        ),
        (
            HttpException::too_many_requests(date(), none()),
            headers("Retry-After", date()),
        ),
        (
            HttpException::too_many_requests(Value::Int(120), none()),
            headers("Retry-After", Value::Int(120)),
        ),
    ];
    for (i, (exception, expected)) in cases.into_iter().enumerate() {
        let flattened = flatten(&exception.throwable(), None);
        assert!(
            loose_equals(
                &Value::Array(expected),
                &Value::Array(flattened.get_headers().clone())
            ),
            "case {i}"
        );
    }
}

#[test]
fn testCreate() {
    let exception = HttpException::not_found(HttpArgs {
        message: "test".into(),
        previous: Some(
            PhpException::new(PhpClass::RuntimeException, "previous")
                .with_code(123)
                .throwable(),
        ),
        ..HttpArgs::default()
    })
    .throwable();

    assert!(
        Value::Array(flatten(&exception, None).to_array())
            .identical(&Value::Array(flatten(&exception, None).to_array()))
    );
}
