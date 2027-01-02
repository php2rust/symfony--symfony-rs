//! RequestMatcher/QueryParameterRequestMatcherTest.php at symfony/http-foundation v8.2.3. Names
//! and assertions are PHPUnit's; each data set of a provider is a case
//! of the same test.
//!
//! Upstream: symfony/http-foundation Tests/RequestMatcher/QueryParameterRequestMatcherTest.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_http_foundation::request::{Content, Create, Request};
use php2rs_rustfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use rstest::rstest;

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

use php2rs_rustfony_http_foundation::request_matcher::query_parameter_request_matcher::QueryParameterRequestMatcher;

fn get_data_for_array() -> [(&'static str, bool); 8] {
    [
        ("https://example.com?foo=&bar=", true),
        ("https://example.com?foo=foo1&bar=bar1", true),
        ("https://example.com?bar=bar1&foo=foo1", true),
        ("https://example.com?foo=foo1&bar=bar1&baz=baz1", true),
        ("https://example.com?baz=baz1&foo=foo1&bar=bar1", true),
        ("https://example.com?foo=foo1&baz=baz1&bar=bar1", true),
        ("https://example.com?foo=", false),
        ("https://example.com", false),
    ]
}

fn get_data_for_single_string() -> [(&'static str, bool); 6] {
    [
        ("https://example.com?foo=&bar=", true),
        ("https://example.com?foo=foo1", true),
        ("https://example.com?bar=bar1&foo=foo1", true),
        ("https://example.com?foo=", true),
        ("https://example.com?bar=bar1&baz=baz1", false),
        ("https://example.com", false),
    ]
}

#[test]
fn testArray() -> TestResult {
    for (uri, expected) in get_data_for_array() {
        let matcher = QueryParameterRequestMatcher::new(["foo", "bar"]);
        let mut request = Request::create(uri)?;
        assert_eq!(expected, matches(&matcher, &mut request)?, "{uri}");
    }
    Ok(())
}

#[test]
fn testCommaSeparatedString() -> TestResult {
    for (uri, expected) in get_data_for_array() {
        let matcher = QueryParameterRequestMatcher::new(["foo, bar"]);
        let mut request = Request::create(uri)?;
        assert_eq!(expected, matches(&matcher, &mut request)?, "{uri}");
    }
    Ok(())
}

#[test]
fn testSingleString() -> TestResult {
    for (uri, expected) in get_data_for_single_string() {
        let matcher = QueryParameterRequestMatcher::new(["foo"]);
        let mut request = Request::create(uri)?;
        assert_eq!(expected, matches(&matcher, &mut request)?, "{uri}");
    }
    Ok(())
}

/// `getDataForParameterNames()`.
#[rstest]
#[case(&["authorizationCode"], "https://example.com?authorizationCode=abc", true)]
#[case(&["authorizationCode"], "https://example.com?authorizationcode=abc", false)]
#[case(&["foo"], "https://example.com?Foo=1", false)]
#[case(&["foo", "foo"], "https://example.com?foo=1", true)]
#[case(&["0"], "https://example.com?extra=1&0=2", true)]
#[case(&[], "https://example.com?foo=1", true)]
fn testParameterNames(
    #[case] parameters: &[&str],
    #[case] uri: &str,
    #[case] expected: bool,
) -> TestResult {
    let matcher = QueryParameterRequestMatcher::new(parameters.iter().copied());

    assert_eq!(expected, matches(&matcher, &mut Request::create(uri)?)?);
    Ok(())
}
