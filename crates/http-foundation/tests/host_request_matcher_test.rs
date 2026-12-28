//! RequestMatcher/HostRequestMatcherTest.php at symfony/http-foundation v8.2.2. Names
//! and assertions are PHPUnit's; each data set of a provider is a case
//! of the same test.
//!
//! Upstream: symfony/http-foundation Tests/RequestMatcher/HostRequestMatcherTest.php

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

use php2rs_rustfony_http_foundation::request_matcher::host_request_matcher::HostRequestMatcher;

#[test]
fn test() -> TestResult {
    for (pattern, is_match) in [
        (r".*\.example\.com", true),
        (r"\.example\.com$", true),
        (r"^.*\.example\.com$", true),
        (r".*\.sensio\.com", false),
        (r".*\.example\.COM", true),
        (r"\.example\.COM$", true),
        (r"^.*\.example\.COM$", true),
        (r".*\.sensio\.COM", false),
    ] {
        let matcher = HostRequestMatcher::new(pattern);
        let mut request = create(
            "",
            "get",
            &[("HTTP_HOST", Value::string("foo.example.com"))],
            None,
        )?;
        assert_eq!(is_match, matches(&matcher, &mut request)?, "{pattern}");
    }
    Ok(())
}

#[test]
fn testPcreErrorIsNotReadAsNoMatch() -> TestResult {
    let matcher = HostRequestMatcher::new(r"^([\w-]+\.)*internal\.example$");
    let host = format!("{}internal.example", "a.".repeat(200));
    let mut request = create("", "GET", &[("HTTP_HOST", Value::string(host))], None)?;

    assert!(matches(&matcher, &mut request)?);

    assert_bad_request(
        &matcher,
        &mut request,
        r#"Cannot match the host of the request against "^([\w-]+\.)*internal\.example$": "#,
    );
    Ok(())
}

#[test]
fn testInvalidPatternDoesNotMatch() -> TestResult {
    let matcher = HostRequestMatcher::new("localhost(");
    assert!(!matches(&matcher, &mut Request::create("/")?)?);
    Ok(())
}
