//! RequestMatcher/PathRequestMatcherTest.php at symfony/http-foundation v8.2.2. Names
//! and assertions are PHPUnit's; each data set of a provider is a case
//! of the same test.
//!
//! Upstream: symfony/http-foundation Tests/RequestMatcher/PathRequestMatcherTest.php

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

use php2rs_rustfony_http_foundation::request_matcher::path_request_matcher::PathRequestMatcher;

#[test]
fn test() -> TestResult {
    for (regexp, expected) in [
        ("/admin/.*", true),
        ("/admin", true),
        ("^/admin/.*$", true),
        ("/blog/.*", false),
    ] {
        let matcher = PathRequestMatcher::new(regexp);
        let mut request = Request::create("/admin/foo")?;
        assert_eq!(expected, matches(&matcher, &mut request)?, "{regexp}");
    }
    Ok(())
}

#[test]
fn testWithLocaleIsNotSupported() -> TestResult {
    let matcher = PathRequestMatcher::new("^/{_locale}/login$");
    let mut request = Request::create("/en/login")?;
    request.set_locale("en");

    assert!(!matches(&matcher, &mut request)?);
    Ok(())
}

#[test]
fn testWithEncodedCharacters() -> TestResult {
    let matcher = PathRequestMatcher::new("^/admin/fo o*$");
    let mut request = Request::create("/admin/fo%20o")?;
    assert!(matches(&matcher, &mut request)?);
    Ok(())
}

#[test]
fn testWithEncodedControlCharacters() -> TestResult {
    let mut request = Request::create("/admin/fo%0Ao")?;
    assert!(matches(&PathRequestMatcher::new("^.*$"), &mut request)?);
    assert!(matches(&PathRequestMatcher::new("^/.*$"), &mut request)?);
    assert!(matches(
        &PathRequestMatcher::new("^/admin/.*$"),
        &mut request
    )?);
    Ok(())
}

#[test]
fn testDoesNotMatchBeforeATrailingNewLine() -> TestResult {
    let matcher = PathRequestMatcher::new("^/admin$");
    assert!(matches(&matcher, &mut Request::create("/admin")?)?);
    assert!(!matches(&matcher, &mut Request::create("/admin%0A")?)?);

    let matcher = PathRequestMatcher::new("^/(?!admin$)");
    assert!(!matches(&matcher, &mut Request::create("/admin")?)?);
    assert!(matches(&matcher, &mut Request::create("/admin%0A")?)?);
    Ok(())
}

#[test]
fn testPcreErrorIsNotReadAsNoMatch() -> TestResult {
    let matcher = PathRequestMatcher::new(r"^/reports/\d+/\w+(-\w+)*$");
    let mut request = Request::create(format!("/reports/42/q3{}", "-a".repeat(200)))?;

    assert!(matches(&matcher, &mut request)?);

    assert_bad_request(
        &matcher,
        &mut request,
        r#"Cannot match the path of the request against "^/reports/\d+/\w+(-\w+)*$": "#,
    );
    Ok(())
}

#[test]
fn testInvalidPatternDoesNotMatch() -> TestResult {
    let matcher = PathRequestMatcher::new("^/admin(");
    assert!(!matches(&matcher, &mut Request::create("/admin")?)?);
    Ok(())
}
