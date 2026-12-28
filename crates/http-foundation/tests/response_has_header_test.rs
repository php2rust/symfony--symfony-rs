//! Port of ResponseHasHeaderTest.php at symfony/http-foundation. Names and assertions
//! are PHPUnit's.
//!
//! Upstream: symfony/http-foundation Tests/Test/Constraint/ResponseHasHeaderTest.php
#![allow(clippy::unwrap_used, reason = "test code; a panic is a test failure")]

use php2rs_compatibility_tools::value::PhpString;
use php2rs_rustfony_http_foundation::header_bag::ResponseHeaderBag;
use php2rs_rustfony_http_foundation::response::Response;
use php2rs_rustfony_http_foundation::test::constraint::{Constraint, Error, ResponseHasHeader};

fn response() -> Response {
    Response::new(None::<PhpString>, 200, ResponseHeaderBag::empty()).unwrap()
}

#[test]
fn testConstraint() {
    let constraint = ResponseHasHeader::new("Date");
    assert!(constraint.evaluate(&response(), "", true).unwrap());
    let constraint = ResponseHasHeader::new("X-Date");
    assert!(!constraint.evaluate(&response(), "", true).unwrap());

    let Err(Error::ExpectationFailed(message)) = constraint.evaluate(&response(), "", false) else {
        panic!("ExpectationFailedException expected");
    };
    assert!(message.contains("Failed asserting that the Response has header \"X-Date\"."));
}
