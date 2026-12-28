//! Port of ResponseIsUnprocessableTest.php at symfony/http-foundation. Names and assertions
//! are PHPUnit's.
//!
//! Upstream: symfony/http-foundation Tests/Test/Constraint/ResponseIsUnprocessableTest.php
#![allow(clippy::unwrap_used, reason = "test code; a panic is a test failure")]

use php2rs_rustfony_http_foundation::header_bag::ResponseHeaderBag;
use php2rs_rustfony_http_foundation::response::Response;
use php2rs_rustfony_http_foundation::test::constraint::{
    Constraint, Error, ResponseIsUnprocessable,
};

/// `new Response($content, $status)`.
fn response(content: &str, status: i64) -> Response {
    Response::new(Some(content), status, ResponseHeaderBag::empty()).unwrap()
}

fn message(result: Result<bool, Error>) -> String {
    let Err(Error::ExpectationFailed(message)) = result else {
        panic!("ExpectationFailedException expected");
    };
    message
}

#[test]
fn testConstraint() {
    let constraint = ResponseIsUnprocessable::default();

    assert!(constraint.evaluate(&response("", 422), "", true).unwrap());
    assert!(!constraint.evaluate(&response("", 200), "", true).unwrap());

    // `/Failed asserting that the Response is unprocessable.\nHTTP\/1.0 200 OK.+Response body/s`.
    let message = message(constraint.evaluate(&response("Response body", 200), "", false));
    let prefix = "Failed asserting that the Response is unprocessable.\nHTTP/1.0 200 OK";
    let at = message.find(prefix).unwrap();
    assert!(message[at + prefix.len() + 1..].contains("Response body"));
}

#[test]
fn testReducedVerbosity() {
    let constraint = ResponseIsUnprocessable::new(false);

    let message = message(constraint.evaluate(&response("Response body", 200), "", false));
    assert!(
        message.contains("Failed asserting that the Response is unprocessable.\nHTTP/1.0 200 OK")
    );
    assert!(!message.contains("Response body"));
}
