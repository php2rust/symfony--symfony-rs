//! Port of ResponseHeaderLocationSameTest.php at symfony/http-foundation. Names and assertions
//! are PHPUnit's.
//!
//! Upstream: symfony/http-foundation Tests/Test/Constraint/ResponseHeaderLocationSameTest.php
#![allow(clippy::unwrap_used, reason = "test code; a panic is a test failure")]

use php2rs_compatibility_tools::value::PhpString;
use php2rs_rustfony_http_foundation::header_bag::ResponseHeaderBag;
use php2rs_rustfony_http_foundation::request::Request;
use php2rs_rustfony_http_foundation::response::Response;
use php2rs_rustfony_http_foundation::test::constraint::{
    Constraint, Error, ResponseHeaderLocationSame,
};

/// The request URL, the Location header (or none), the expected value.
type Case = (&'static str, Option<&'static str>, &'static str);

const SUCCESS_CASES: &[Case] = &[
    (
        "http://example.com",
        Some("http://example.com"),
        "http://example.com",
    ),
    (
        "http://example.com",
        Some("http://example.com"),
        "//example.com",
    ),
    ("http://example.com", Some("http://example.com"), "/"),
    (
        "http://example.com",
        Some("//example.com"),
        "http://example.com",
    ),
    ("http://example.com", Some("//example.com"), "//example.com"),
    ("http://example.com", Some("//example.com"), "/"),
    ("http://example.com", Some("/"), "http://example.com"),
    ("http://example.com", Some("/"), "//example.com"),
    ("http://example.com", Some("/"), "/"),
    (
        "http://example.com/",
        Some("http://example.com/"),
        "http://example.com/",
    ),
    (
        "http://example.com/",
        Some("http://example.com/"),
        "//example.com/",
    ),
    ("http://example.com/", Some("http://example.com/"), "/"),
    (
        "http://example.com/",
        Some("//example.com/"),
        "http://example.com/",
    ),
    (
        "http://example.com/",
        Some("//example.com/"),
        "//example.com/",
    ),
    ("http://example.com/", Some("//example.com/"), "/"),
    ("http://example.com/", Some("/"), "http://example.com/"),
    ("http://example.com/", Some("/"), "//example.com/"),
    ("http://example.com/", Some("/"), "/"),
    (
        "http://example.com/foo",
        Some("http://example.com/"),
        "http://example.com/",
    ),
    (
        "http://example.com/foo",
        Some("http://example.com/"),
        "//example.com/",
    ),
    ("http://example.com/foo", Some("http://example.com/"), "/"),
    (
        "http://example.com/foo",
        Some("//example.com/"),
        "http://example.com/",
    ),
    (
        "http://example.com/foo",
        Some("//example.com/"),
        "//example.com/",
    ),
    ("http://example.com/foo", Some("//example.com/"), "/"),
    ("http://example.com/foo", Some("/"), "http://example.com/"),
    ("http://example.com/foo", Some("/"), "//example.com/"),
    ("http://example.com/foo", Some("/"), "/"),
    (
        "http://example.com/foo",
        Some("http://example.com/bar"),
        "http://example.com/bar",
    ),
    (
        "http://example.com/foo",
        Some("http://example.com/bar"),
        "//example.com/bar",
    ),
    (
        "http://example.com/foo",
        Some("http://example.com/bar"),
        "/bar",
    ),
    (
        "http://example.com/foo",
        Some("//example.com/bar"),
        "http://example.com/bar",
    ),
    (
        "http://example.com/foo",
        Some("//example.com/bar"),
        "//example.com/bar",
    ),
    ("http://example.com/foo", Some("//example.com/bar"), "/bar"),
    (
        "http://example.com/foo",
        Some("/bar"),
        "http://example.com/bar",
    ),
    ("http://example.com/foo", Some("/bar"), "//example.com/bar"),
    ("http://example.com/foo", Some("/bar"), "/bar"),
    (
        "http://example.com",
        Some("http://example.com/bar"),
        "http://example.com/bar",
    ),
    (
        "http://example.com",
        Some("http://example.com/bar"),
        "//example.com/bar",
    ),
    ("http://example.com", Some("http://example.com/bar"), "/bar"),
    (
        "http://example.com",
        Some("//example.com/bar"),
        "http://example.com/bar",
    ),
    (
        "http://example.com",
        Some("//example.com/bar"),
        "//example.com/bar",
    ),
    ("http://example.com", Some("//example.com/bar"), "/bar"),
    ("http://example.com", Some("/bar"), "http://example.com/bar"),
    ("http://example.com", Some("/bar"), "//example.com/bar"),
    ("http://example.com", Some("/bar"), "/bar"),
    (
        "http://example.com/",
        Some("http://another-example.com"),
        "http://another-example.com",
    ),
];

const FAILURE_CASES: &[Case] = &[
    ("http://example.com", None, "http://example.com"),
    ("http://example.com", None, "//example.com"),
    ("http://example.com", None, "/"),
    (
        "http://example.com",
        Some("http://another-example.com"),
        "http://example.com",
    ),
    (
        "http://example.com",
        Some("http://another-example.com"),
        "//example.com",
    ),
    (
        "http://example.com",
        Some("http://another-example.com"),
        "/",
    ),
    (
        "http://example.com",
        Some("http://example.com/bar"),
        "http://example.com",
    ),
    (
        "http://example.com",
        Some("http://example.com/bar"),
        "//example.com",
    ),
    ("http://example.com", Some("http://example.com/bar"), "/"),
    (
        "http://example.com/foo",
        Some("http://example.com/bar"),
        "http://example.com",
    ),
    (
        "http://example.com/foo",
        Some("http://example.com/bar"),
        "//example.com",
    ),
    (
        "http://example.com/foo",
        Some("http://example.com/bar"),
        "/",
    ),
    (
        "http://example.com/foo",
        Some("http://example.com/bar"),
        "http://example.com/foo",
    ),
    (
        "http://example.com/foo",
        Some("http://example.com/bar"),
        "//example.com/foo",
    ),
    (
        "http://example.com/foo",
        Some("http://example.com/bar"),
        "/foo",
    ),
];

/// The constraint and the response of one case.
fn case(
    &(request_url, location, expected_location): &Case,
) -> (ResponseHeaderLocationSame, Response) {
    let request = Request::create(request_url).unwrap();

    let mut response = Response::new(None::<PhpString>, 200, ResponseHeaderBag::empty()).unwrap();
    if let Some(location) = location {
        response
            .headers_mut()
            .set(b"Location", location, true)
            .unwrap();
    }

    (
        ResponseHeaderLocationSame::new(request, expected_location),
        response,
    )
}

#[test]
fn testConstraintSuccess() {
    for provided in SUCCESS_CASES {
        let (constraint, response) = case(provided);

        assert!(
            constraint.evaluate(&response, "", true).unwrap(),
            "{provided:?}"
        );
    }
}

#[test]
fn testConstraintFailure() {
    for provided in FAILURE_CASES {
        let (constraint, response) = case(provided);

        assert!(
            !constraint.evaluate(&response, "", true).unwrap(),
            "{provided:?}"
        );

        assert!(
            matches!(
                constraint.evaluate(&response, "", false),
                Err(Error::ExpectationFailed(_))
            ),
            "{provided:?}"
        );
    }
}
