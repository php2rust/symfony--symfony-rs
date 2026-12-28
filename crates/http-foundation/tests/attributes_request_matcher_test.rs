//! RequestMatcher/AttributesRequestMatcherTest.php at symfony/http-foundation v8.2.2. Names
//! and assertions are PHPUnit's; each data set of a provider is a case
//! of the same test.
//!
//! Upstream: symfony/http-foundation Tests/RequestMatcher/AttributesRequestMatcherTest.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_http_foundation::request::{Content, Create, Request};
use php2rs_rustfony_http_foundation::request_matcher_interface::RequestMatcherInterface;

use crate::common::assert_bad_request;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// `Request::create($uri, $method, [], [], [], $server, $content)`.
#[allow(dead_code)]
fn create(
    uri: &str,
    method: &str,
    server: &[(&str, Value)],
    content: Option<&str>,
) -> Result<Request, Box<dyn std::error::Error>> {
    let mut array = PhpArray::new();
    for (key, value) in server {
        array.insert(*key, value.clone());
    }
    Ok(Request::create_with(
        uri,
        Create {
            method: Some(PhpString::from(method)),
            server: array,
            content: content.map_or(Content::Null, |c| Content::String(PhpString::from(c))),
            ..Create::default()
        },
    )?)
}

fn matches(
    matcher: &dyn RequestMatcherInterface,
    request: &mut Request,
) -> Result<bool, Box<dyn std::error::Error>> {
    matcher
        .matches(request)
        .map_err(|e| -> Box<dyn std::error::Error> { e.to_string().into() })
}

use php2rs_compatibility_tools::value::object::Closure;
use php2rs_rustfony_http_foundation::request_matcher::attributes_request_matcher::AttributesRequestMatcher;

#[test]
fn test() -> TestResult {
    for (name, key, regexp, expected) in [
        ("0", "foo", "foo_.*", true),
        ("1", "foo", "foo", true),
        ("2", "foo", "^foo_bar$", true),
        ("3", "foo", "babar", false),
        ("with-closure", "_controller", "babar", false),
    ] {
        let matcher = AttributesRequestMatcher::new([(key, regexp)]);
        let mut request = Request::create("/admin/foo")?;
        request
            .attributes_mut()
            .set("foo", Value::string("foo_bar"));
        request
            .attributes_mut()
            .set("_controller", Closure::object(|_| Value::string("foo")));

        assert_eq!(expected, matches(&matcher, &mut request)?, "{name}");
    }
    Ok(())
}

#[test]
fn testWithNewLines() -> TestResult {
    let mut request = Request::create("/")?;

    request.attributes_mut().set("foo", Value::string("foo\n"));
    let matcher = AttributesRequestMatcher::new([("foo", "^foo$")]);
    assert!(!matches(&matcher, &mut request)?);

    request
        .attributes_mut()
        .set("foo", Value::string("foo\nbar"));
    let matcher = AttributesRequestMatcher::new([("foo", "^foo.*$")]);
    assert!(matches(&matcher, &mut request)?);
    Ok(())
}

#[test]
fn testPcreErrorIsNotReadAsNoMatch() -> TestResult {
    let matcher = AttributesRequestMatcher::new([("slug", r"^\w+(-\w+)*$")]);
    let mut request = Request::create("/reports/42")?;
    request
        .attributes_mut()
        .set("slug", Value::string(format!("q3{}", "-a".repeat(200))));

    assert!(matches(&matcher, &mut request)?);

    assert_bad_request(
        &matcher,
        &mut request,
        r#"Cannot match the "slug" attribute of the request against "^\w+(-\w+)*$": "#,
    );
    Ok(())
}

#[test]
fn testInvalidPatternDoesNotMatch() -> TestResult {
    let mut request = Request::create("/admin")?;
    request.attributes_mut().set("slug", Value::string("admin"));

    let matcher = AttributesRequestMatcher::new([("slug", "admin(")]);
    assert!(!matches(&matcher, &mut request)?);
    Ok(())
}
