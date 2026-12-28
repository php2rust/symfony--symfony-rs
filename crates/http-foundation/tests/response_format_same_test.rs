//! Port of ResponseFormatSameTest.php at symfony/http-foundation. Names and assertions
//! are PHPUnit's.
//!
//! Upstream: symfony/http-foundation Tests/Test/Constraint/ResponseFormatSameTest.php
#![allow(clippy::unwrap_used, reason = "test code; a panic is a test failure")]

use php2rs_compatibility_tools::value::PhpString;
use php2rs_rustfony_http_foundation::header_bag::ResponseHeaderBag;
use php2rs_rustfony_http_foundation::request::Request;
use php2rs_rustfony_http_foundation::response::Response;
use php2rs_rustfony_http_foundation::test::constraint::{Constraint, Error, ResponseFormatSame};

fn response() -> Response {
    Response::new(None::<PhpString>, 200, ResponseHeaderBag::empty()).unwrap()
}

/// `new Response('', 200, ['Content-Type' => $type])`.
fn typed(content_type: &str) -> Response {
    Response::new(
        Some(""),
        200,
        ResponseHeaderBag::new([("Content-Type", content_type)]).unwrap(),
    )
    .unwrap()
}

fn message(result: Result<bool, Error>) -> String {
    let Err(Error::ExpectationFailed(message)) = result else {
        panic!("ExpectationFailedException expected");
    };
    message
}

#[test]
fn testConstraint() {
    let request = Request::default();
    request.set_format("custom", ["application/vnd.myformat"]);

    let constraint = ResponseFormatSame::new(request, Some("custom"), true);
    assert!(
        constraint
            .evaluate(&typed("application/vnd.myformat"), "", true)
            .unwrap()
    );
    assert!(!constraint.evaluate(&response(), "", true).unwrap());

    assert!(
        message(constraint.evaluate(&typed("application/ld+json"), "", false))
            .contains("Failed asserting that the Response format is custom.\nHTTP/1.0 200 OK")
    );
}

#[test]
fn testNullFormat() {
    let constraint = ResponseFormatSame::new(Request::default(), None, true);
    assert!(constraint.evaluate(&response(), "", true).unwrap());

    assert!(
        message(constraint.evaluate(&typed("application/ld+json"), "", false))
            .contains("Failed asserting that the Response format is null.\nHTTP/1.0 200 OK")
    );
}

#[test]
fn testOverriddenFormat() {
    let request = Request::default();
    request.set_format("jsonapi", ["application/vnd.api+json"]);
    request.set_format("apijson", ["application/vnd.api+json"]);

    let constraint = ResponseFormatSame::new(request, Some("apijson"), true);
    assert!(
        constraint
            .evaluate(&typed("application/vnd.api+json"), "", true)
            .unwrap()
    );
}
