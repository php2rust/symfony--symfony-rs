//! Port of ResponseHasCookieTest.php at symfony/http-foundation. Names and assertions
//! are PHPUnit's.
//!
//! Upstream: symfony/http-foundation Tests/Test/Constraint/ResponseHasCookieTest.php
#![allow(clippy::unwrap_used, reason = "test code; a panic is a test failure")]

use php2rs_compatibility_tools::value::PhpString;
use php2rs_rustfony_http_foundation::cookie::{Cookie, Options};
use php2rs_rustfony_http_foundation::header_bag::ResponseHeaderBag;
use php2rs_rustfony_http_foundation::response::Response;
use php2rs_rustfony_http_foundation::test::constraint::{Constraint, Error, ResponseHasCookie};

#[test]
fn testConstraint() {
    let mut response = Response::new(None::<PhpString>, 200, ResponseHeaderBag::empty()).unwrap();
    response.headers_mut().set_cookie(
        Cookie::create(
            "foo",
            Options {
                value: Some(PhpString::from("bar")),
                ..Options::default()
            },
        )
        .unwrap(),
    );
    let constraint = ResponseHasCookie::new("foo", "/", None);
    assert!(constraint.evaluate(&response, "", true).unwrap());
    let constraint = ResponseHasCookie::new("bar", "/", None);
    assert!(!constraint.evaluate(&response, "", true).unwrap());

    let Err(Error::ExpectationFailed(message)) = constraint.evaluate(&response, "", false) else {
        panic!("ExpectationFailedException expected");
    };
    assert!(message.contains("Failed asserting that the Response has cookie \"bar\"."));
}
