//! Port of ResponseHeaderSameTest.php at symfony/http-foundation. Names and assertions
//! are PHPUnit's.
//!
//! Upstream: symfony/http-foundation Tests/Test/Constraint/ResponseHeaderSameTest.php
#![allow(clippy::unwrap_used, reason = "test code; a panic is a test failure")]

use php2rs_compatibility_tools::value::PhpString;
use php2rs_rustfony_http_foundation::header_bag::ResponseHeaderBag;
use php2rs_rustfony_http_foundation::response::Response;
use php2rs_rustfony_http_foundation::test::constraint::{Constraint, Error, ResponseHeaderSame};

fn response() -> Response {
    Response::new(None::<PhpString>, 200, ResponseHeaderBag::empty()).unwrap()
}

#[test]
fn testConstraint() {
    let constraint = ResponseHeaderSame::new("Cache-Control", "no-cache, private");
    assert!(constraint.evaluate(&response(), "", true).unwrap());
    let constraint = ResponseHeaderSame::new("Cache-Control", "public");
    assert!(!constraint.evaluate(&response(), "", true).unwrap());

    let Err(Error::ExpectationFailed(message)) = constraint.evaluate(&response(), "", false) else {
        panic!("ExpectationFailedException expected");
    };
    assert!(message.contains(
        "Failed asserting that the Response has header \"Cache-Control\" with value \"public\", value of header \"Cache-Control\" is \"no-cache, private\"."
    ));
}

#[test]
fn testConstraintReportsMissingHeader() {
    let constraint = ResponseHeaderSame::new("X-Missing", "expected");

    let Err(Error::ExpectationFailed(message)) = constraint.evaluate(&response(), "", false) else {
        panic!("ExpectationFailedException expected");
    };
    assert!(message.contains(
        "Failed asserting that the Response has header \"X-Missing\" with value \"expected\", header \"X-Missing\" is not set."
    ));
}

/// PHPUnit's `LogicalNot` is not ported: it negates the description of the
/// constraint it wraps, which this test reads.
#[test]
fn testNegatedConstraintDoesNotRepeatTheValue() {
    let constraint = ResponseHeaderSame::new("Cache-Control", "no-cache, private");

    assert!(constraint.evaluate(&response(), "", true).unwrap());
    assert_eq!(
        constraint.failure_description(&response()),
        "the Response has header \"Cache-Control\" with value \"no-cache, private\""
    );
}
