//! Port of Symfony\Component\BrowserKit\Tests\ResponseTest.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/browser-kit Tests/ResponseTest.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_browser_kit::{Error, Response};

use crate::{assert_equals, assert_same};

#[test]
fn testGetUri() {
    let response = Response::new("foo", 200, PhpArray::new());
    assert_eq!(
        *response.get_content(),
        "foo",
        "->getContent() returns the content of the response"
    );
}

#[test]
fn testGetStatusCode() {
    let response = Response::new("foo", 304, PhpArray::new());
    assert_eq!(
        response.get_status_code(),
        304,
        "->getStatusCode() returns the status of the response"
    );
}

#[test]
fn testGetHeaders() {
    let response = Response::new("foo", 200, php_array!["foo" => "bar"]);
    assert_equals(&php_array!["foo" => "bar"], response.get_headers());
}

#[test]
fn testGetHeader() {
    let response = Response::new(
        "foo",
        200,
        php_array!["Content-Type" => "text/html", "Set-Cookie" => php_array!["foo=bar", "bar=foo"]],
    );
    assert_eq!(
        response.get_header("Content-Type").as_deref(),
        Some("text/html")
    );
    assert_eq!(
        response.get_header("content-type").as_deref(),
        Some("text/html")
    );
    assert_eq!(
        response.get_header("content_type").as_deref(),
        Some("text/html")
    );
    assert_eq!(
        response.get_header("Set-Cookie").as_deref(),
        Some("foo=bar"),
        "->getHeader() returns the first header value"
    );
    assert_eq!(
        response.get_header_values("Set-Cookie"),
        ["foo=bar", "bar=foo"],
        "->getHeader() returns all header values if first is false"
    );
    assert_eq!(
        response.get_header("foo"),
        None,
        "->getHeader() returns null if the header is not defined"
    );
    assert_eq!(response.get_header_values("foo"), Vec::<String>::new());
}

#[test]
fn testMagicToString() {
    let response = Response::new("foo", 304, php_array!["foo" => "bar"]);
    assert_eq!(response.to_string(), "foo: bar\n\nfoo");
}

#[test]
fn testMagicToStringWithMultipleSetCookieHeader() {
    let headers = php_array![
        "content-type" => "text/html; charset=utf-8",
        "set-cookie" => php_array!["foo=bar", "bar=foo"],
    ];
    let expected =
        "content-type: text/html; charset=utf-8\nset-cookie: foo=bar\nset-cookie: bar=foo\n\nfoo";
    let response = Response::new("foo", 304, headers);
    assert_eq!(response.to_string(), expected);
}

#[test]
fn testToArray() {
    let response = Response::new(
        r#"{"foo":"foo","bar":{"baz":"baz","qux":33,"quux":12345678901234567890}}"#,
        200,
        PhpArray::new(),
    );
    assert_same(
        &php_array![
            "foo" => "foo",
            "bar" => php_array!["baz" => "baz", "qux" => 33_i64, "quux" => "12345678901234567890"],
        ],
        &response.to_array().unwrap(),
    );
}

#[test]
fn testToArrayThrowsErrorOnInvalidJson() {
    for (name, data) in [
        ("Empty string", ""),
        ("Not json", "freferfrefer"),
        ("Malformed json", r#"{"foo", "bar", "baz"}"#),
    ] {
        let response = Response::new(data, 200, PhpArray::new());
        match response.to_array() {
            Err(error @ Error::Json { .. }) => {
                assert_eq!(error.message(), "Syntax error", "{name}");
            }
            other => panic!("{name}: {other:?}"),
        }
    }
}

#[test]
fn testToArrayThrowsErrorOnNonArray() {
    let response = Response::new(r#""foo""#, 200, PhpArray::new());
    match response.to_array() {
        Err(error @ Error::Json { .. }) => assert!(
            error
                .message()
                .contains("JSON content was expected to decode to an array")
        ),
        other => panic!("{other:?}"),
    }
}
