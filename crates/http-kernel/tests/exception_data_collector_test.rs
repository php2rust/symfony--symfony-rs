//! Port of Symfony\Component\HttpKernel\Tests\DataCollector\ExceptionDataCollectorTest.php.
//!
//! `FlattenException::createWithDataRepresentation()` is not ported: the
//! expected exception is `FlattenException::createFromThrowable()`'s, as
//! the collector's. The anonymous `\Exception` subclass with a string
//! `$code` is a `Thrown` whose `code` property is that string.
//!
//! Upstream: symfony/http-kernel Tests/DataCollector/ExceptionDataCollectorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_rustfony_http_kernel::data_collector::{DataCollectorInterface, ExceptionDataCollector};
use php2rs_rustfony_http_kernel::exception::Throwable;
use symfony_error_handler::FlattenException;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;

/// `new \Exception($message, $code)`.
fn exception(message: &str, code: i64) -> Throwable {
    Arc::new(Thrown::new("Exception", message, code))
}

#[test]
fn testCollect() {
    let e = exception("foo", 500);
    let mut c = ExceptionDataCollector::new();
    let flattened = FlattenException::create_from_throwable(
        e.downcast_ref::<Thrown>().unwrap(),
        None,
        PhpArray::new(),
    );
    let trace = flattened.get_trace().to_vec();

    let had_exception = c.has_exception();

    c.collect(&Request::default(), &Response::default(), Some(&e));

    let collected = (
        had_exception,
        c.has_exception(),
        c.get_exception() == Some(&flattened),
        c.get_message().map(|m| m.to_string_lossy().into_owned()),
        c.get_code(),
        c.get_name(),
        c.get_trace() == Some(trace),
    );

    let mut anonymous = Thrown::new("Exception@anonymous", "", 0);
    anonymous
        .properties
        .insert("code", Value::from("non-integer-code"));
    c.collect(
        &Request::default(),
        &Response::default(),
        Some(&(Arc::new(anonymous) as Throwable)),
    );

    assert_eq!(
        (collected, c.get_code()),
        (
            (
                false,
                true,
                true,
                Some("foo".to_owned()),
                Some(Value::Int(500)),
                "exception".to_owned(),
                true
            ),
            Some(Value::from("non-integer-code"))
        )
    );
}

#[test]
fn testCollectWithoutException() {
    let mut c = ExceptionDataCollector::new();
    c.collect(&Request::default(), &Response::default(), None);

    assert!(!c.has_exception());
}

#[test]
fn testReset() {
    let mut c = ExceptionDataCollector::new();

    c.collect(
        &Request::default(),
        &Response::default(),
        Some(&exception("", 0)),
    );
    c.reset();
    c.collect(&Request::default(), &Response::default(), None);

    assert!(!c.has_exception());
}
