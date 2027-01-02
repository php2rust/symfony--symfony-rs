//! RequestMatcher/PortRequestMatcherTest.php at symfony/http-foundation v8.2.3. Names
//! and assertions are PHPUnit's; each data set of a provider is a case
//! of the same test.
//!
//! Upstream: symfony/http-foundation Tests/RequestMatcher/PortRequestMatcherTest.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_http_foundation::request::{Content, Create, Parameters, Request};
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

use php2rs_rustfony_http_foundation::request_matcher::port_request_matcher::PortRequestMatcher;

#[test]
fn test() -> TestResult {
    for (port, expected) in [(8000, true), (9000, false)] {
        let matcher = PortRequestMatcher::new(port);
        let mut request = create(
            "",
            "get",
            &[
                ("HTTP_HOST", Value::Null),
                ("SERVER_PORT", Value::Int(8000)),
            ],
            None,
        )?;
        assert_eq!(expected, matches(&matcher, &mut request)?, "{port}");
    }
    Ok(())
}

const TRUSTED_HEADER_SET: i64 = Request::HEADER_FORWARDED
    | Request::HEADER_X_FORWARDED_FOR
    | Request::HEADER_X_FORWARDED_HOST
    | Request::HEADER_X_FORWARDED_PORT
    | Request::HEADER_X_FORWARDED_PROTO;

/// The `$proxy` of `providePortData()`.
const PROXY: [(&str, &str); 3] = [
    ("REMOTE_ADDR", "10.0.0.1"),
    ("SERVER_PORT", "80"),
    ("HTTP_HOST", "example.com:8080"),
];

/// `providePortData()`: web servers give `SERVER_PORT` as a string.
#[rstest]
#[case::port_of_the_server(8080, &[("SERVER_PORT", "8080"), ("HTTP_HOST", "example.com:8080")], true)]
#[case::port_of_the_server_not_in_the_host_header(8080, &[("SERVER_PORT", "8080"), ("HTTP_HOST", "example.com")], true)]
#[case::port_of_the_server_without_host_header(8080, &[("SERVER_PORT", "8080")], true)]
#[case::port_of_the_host_header(8080, &[("SERVER_PORT", "80"), ("HTTP_HOST", "example.com:8080")], false)]
#[case::port_of_an_ipv6_host_header(8080, &[("SERVER_PORT", "80"), ("HTTP_HOST", "[::1]:8080")], false)]
#[case::default_port_of_the_scheme(443, &[("SERVER_PORT", "8443"), ("HTTPS", "on"), ("HTTP_HOST", "example.com")], false)]
#[case::port_of_the_host_header_without_server_port(8080, &[("HTTP_HOST", "example.com:8080")], true)]
#[case::x_forwarded_port_of_a_client(8080, &[("SERVER_PORT", "80"), ("HTTP_X_FORWARDED_PORT", "8080")], false)]
#[case::x_forwarded_port_of_a_trusted_proxy(8443, &[&[("HTTP_X_FORWARDED_PORT", "8443")], &PROXY[..]].concat(), true)]
#[case::x_forwarded_port_and_forwarded_of_a_trusted_proxy(8443, &[&[("HTTP_X_FORWARDED_PORT", "8443"), ("HTTP_FORWARDED", r#"for="203.0.113.7";host="example.com:8443""#)], &PROXY[..]].concat(), true)]
#[case::port_of_the_server_behind_a_trusted_proxy(80, &PROXY, true)]
#[case::port_of_the_host_header_behind_a_trusted_proxy(8080, &PROXY, false)]
#[case::x_forwarded_host_of_a_trusted_proxy(8080, &[&[("HTTP_X_FORWARDED_HOST", "example.com:8080")], &PROXY[..]].concat(), false)]
#[case::forwarded_host_of_a_trusted_proxy(8080, &[&[("HTTP_FORWARDED", r#"for="203.0.113.7";host="example.com:8080""#)], &PROXY[..]].concat(), false)]
fn testPortIsTheOneTheRequestWasReceivedOn(
    #[case] port: i64,
    #[case] server: &[(&str, &str)],
    #[case] is_match: bool,
) -> TestResult {
    assert_port(
        port,
        server.iter().map(|(k, v)| (*k, Value::string(*v))),
        is_match,
    )
}

/// The case 'request forwarded by `HttpCache`' of the same test, as
/// `HttpKernel`'s `SubRequestHandler` forwards a request that `HttpCache`
/// can't serve.
#[test]
fn port_of_a_request_forwarded_by_http_cache() -> TestResult {
    let server = [
        ("REMOTE_ADDR", Value::string("127.0.0.1")),
        (
            Request::SUB_REQUEST_TRUSTED_HEADER_SET,
            Value::Int(TRUSTED_HEADER_SET),
        ),
        ("SERVER_PORT", Value::string("80")),
        ("HTTP_HOST", Value::string("example.com:8080")),
        ("HTTP_X_FORWARDED_FOR", Value::string("203.0.113.7")),
        (
            "HTTP_FORWARDED",
            Value::string(r#"for="203.0.113.7";host="example.com:8080";proto=http"#),
        ),
    ];
    assert_port(8080, server, false)
}

fn assert_port<'a>(
    port: i64,
    values: impl IntoIterator<Item = (&'a str, Value)>,
    is_match: bool,
) -> TestResult {
    let mut server = PhpArray::new();
    server.insert("REMOTE_ADDR", Value::string("203.0.113.7"));
    for (key, value) in values {
        server.insert(key, value);
    }
    Request::set_trusted_proxies(["10.0.0.1"], TRUSTED_HEADER_SET)?;
    let mut request = Request::new(Parameters {
        server,
        ..Parameters::default()
    })?;

    let answer = matches(&PortRequestMatcher::new(port), &mut request);
    Request::set_trusted_proxies::<&str>([], -1)?;

    assert_eq!(is_match, answer?);
    Ok(())
}
