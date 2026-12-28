//! Port of ResponseCookieValueSameTest.php at symfony/http-foundation. Names and assertions
//! are PHPUnit's.
//!
//! Upstream: symfony/http-foundation Tests/Test/Constraint/ResponseCookieValueSameTest.php
#![allow(clippy::unwrap_used, reason = "test code; a panic is a test failure")]

use php2rs_compatibility_tools::value::PhpString;
use php2rs_rustfony_http_foundation::cookie::{Cookie, Options};
use php2rs_rustfony_http_foundation::header_bag::ResponseHeaderBag;
use php2rs_rustfony_http_foundation::response::Response;
use php2rs_rustfony_http_foundation::test::constraint::{
    Constraint, Error, ResponseCookieValueSame,
};

/// `Cookie::create($name, $value, 0, $path)`.
fn cookie(name: &str, value: Option<&str>, path: &str) -> Cookie {
    Cookie::create(
        name,
        Options {
            value: value.map(PhpString::from),
            path: Some(PhpString::from(path)),
            ..Options::default()
        },
    )
    .unwrap()
}

fn response() -> Response {
    Response::new(None::<PhpString>, 200, ResponseHeaderBag::empty()).unwrap()
}

#[test]
fn testConstraint() {
    let mut response = response();
    response
        .headers_mut()
        .set_cookie(cookie("foo", Some("bar"), "/path"));
    let constraint = ResponseCookieValueSame::new("foo", "bar", "/path", None);
    assert!(constraint.evaluate(&response, "", true).unwrap());
    let constraint = ResponseCookieValueSame::new("foo", "bar", "/path", None);
    assert!(constraint.evaluate(&response, "", true).unwrap());
    let constraint = ResponseCookieValueSame::new("foo", "babar", "/path", None);
    assert!(!constraint.evaluate(&response, "", true).unwrap());

    let Err(Error::ExpectationFailed(message)) = constraint.evaluate(&response, "", false) else {
        panic!("ExpectationFailedException expected");
    };
    assert!(message.contains(
        "Failed asserting that the Response has cookie \"foo\" with path \"/path\" with value \"babar\"."
    ));
}

#[test]
fn testCookieWithNullValueIsComparedAsEmptyString() {
    let mut response = response();
    response
        .headers_mut()
        .set_cookie(cookie("foo", None, "/path"));

    assert!(
        ResponseCookieValueSame::new("foo", "", "/path", None)
            .evaluate(&response, "", true)
            .unwrap()
    );
}
