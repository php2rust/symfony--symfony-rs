//! The tests of ScopingHttpClientTest.php at symfony/http-client
//! f892301df77ac25613b19fc2450139c950d1368a.
//!
//! Upstream: symfony/http-client Tests/ScopingHttpClientTest.php

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_http_client::retry::GenericRetryStrategy;
use symfony_http_client::retry::generic_retry_strategy::default_retry_status_codes;
use symfony_http_client::scoping_http_client::ScopingHttpClient;
use symfony_http_client::{
    FactoryItem, HttpClientInterface, MockHttpClient, MockResponse, Response, ResponseFactory,
    RetryableHttpClient,
};

use crate::php::{assoc, at, s};

fn mock() -> MockHttpClient {
    MockHttpClient::with_factory(ResponseFactory::None)
}

fn requested(response: Response) -> PhpArray {
    let mock: Arc<MockResponse> = response
        .into_any()
        .downcast()
        .unwrap_or_else(|_| panic!("a MockResponse"));
    mock.get_request_options()
}

fn text(value: &Value) -> String {
    value
        .as_string()
        .map_or_else(String::new, ToString::to_string)
}

#[test]
fn testRelativeUrl() {
    let client = ScopingHttpClient::new(mock(), Vec::new(), None).unwrap();

    let e = client.request("GET", b"/foo", PhpArray::new()).unwrap_err();
    assert!(e.is_a("Symfony\\Component\\HttpClient\\Exception\\InvalidArgumentException"));
}

#[test]
fn testRelativeUrlWithDefaultRegexp() {
    let options = assoc([
        ("base_uri", s("http://example.com")),
        ("query", Value::Array(assoc([("a", s("b"))]))),
    ]);
    let client = ScopingHttpClient::new(
        mock(),
        vec![(".*".to_owned(), options)],
        Some(".*".to_owned()),
    )
    .unwrap();

    let response = client.request("GET", b"/foo?f=g", PhpArray::new()).unwrap();
    assert_eq!(
        "http://example.com/foo?f=g&a=b",
        text(&response.get_info(Some("url")))
    );
}

fn matching_options() -> Vec<(String, PhpArray)> {
    vec![
        (".*/foo-bar".to_owned(), assoc([("case", Value::Int(1))])),
        (".*".to_owned(), assoc([("case", Value::Int(2))])),
    ]
}

fn matching_url(regexp: &str, url: &str) {
    let options = matching_options();
    let expected = options
        .iter()
        .find(|(r, _)| r == regexp)
        .map(|(_, o)| at(o, "case").clone())
        .unwrap();
    let client = ScopingHttpClient::new(mock(), options, None).unwrap();

    let response = client
        .request("GET", url.as_bytes(), PhpArray::new())
        .unwrap();
    let requested = requested(response);

    assert!(expected.identical(at(&requested, "case")));
}

#[test]
fn testMatchingUrls() {
    matching_url(".*/foo-bar", "http://example.com/foo-bar");
    matching_url(".*", "http://example.com/bar-foo");
    matching_url(".*", "http://example.com/foobar");
}

fn header(options: &PhpArray, i: usize) -> String {
    at(options, "headers")
        .as_array()
        .and_then(|h| h.values().nth(i))
        .map_or_else(String::new, text)
}

#[test]
fn testMatchingUrlsAndOptions() {
    let default_options = vec![
        (
            ".*/foo-bar".to_owned(),
            assoc([(
                "headers",
                Value::Array(assoc([("X-FooBar", s("unit-test-foo-bar"))])),
            )]),
        ),
        (
            ".*".to_owned(),
            assoc([(
                "headers",
                Value::Array(assoc([("Content-Type", s("text/html"))])),
            )]),
        ),
    ];

    let client = ScopingHttpClient::new(mock(), default_options, None).unwrap();

    let response = client
        .request(
            "GET",
            b"http://example.com/foo-bar",
            assoc([(
                "json",
                Value::Array(assoc([("url", s("http://example.com"))])),
            )]),
        )
        .unwrap();
    let request_options = requested(response);
    assert_eq!(
        "Content-Type: application/json",
        header(&request_options, 1)
    );
    let json = php_value::json::decode_assoc(
        at(&request_options, "body").as_string().unwrap().as_bytes(),
        512,
        true,
    )
    .unwrap();
    assert_eq!(
        "http://example.com",
        text(at(json.as_array().unwrap(), "url"))
    );
    assert_eq!("X-FooBar: unit-test-foo-bar", header(&request_options, 0));

    let response = client
        .request(
            "GET",
            b"http://example.com/bar-foo",
            assoc([(
                "headers",
                Value::Array(assoc([("X-FooBar", s("unit-test"))])),
            )]),
        )
        .unwrap();
    let request_options = requested(response);
    assert_eq!("X-FooBar: unit-test", header(&request_options, 0));
    assert_eq!("Content-Type: text/html", header(&request_options, 1));

    let response = client
        .request(
            "GET",
            b"http://example.com/foobar-foo",
            assoc([(
                "headers",
                Value::Array(assoc([("X-FooBar", s("unit-test"))])),
            )]),
        )
        .unwrap();
    let request_options = requested(response);
    assert_eq!("X-FooBar: unit-test", header(&request_options, 0));
    assert_eq!("Content-Type: text/html", header(&request_options, 1));
}

#[test]
fn testForBaseUri() {
    let client = ScopingHttpClient::for_base_uri(
        MockHttpClient::new(ResponseFactory::None, None),
        "http://example.com/foo",
        PhpArray::new(),
        None,
    )
    .unwrap();

    let response = client.request("GET", b"/bar", PhpArray::new()).unwrap();
    assert_eq!(
        "http://example.com/bar",
        text(&response.get_info(Some("url")))
    );

    let response = client
        .request("GET", b"http://foo.bar/", PhpArray::new())
        .unwrap();
    assert_eq!("http://foo.bar/", text(&response.get_info(Some("url"))));
}

#[test]
fn testRetryableHttpClientIntegration() {
    let responses = vec![
        FactoryItem::from(MockResponse::new(
            "",
            assoc([("http_code", Value::Int(503))]),
        )),
        FactoryItem::from(MockResponse::new(
            "",
            assoc([("http_code", Value::Int(503))]),
        )),
        FactoryItem::from(MockResponse::new(
            "",
            assoc([("http_code", Value::Int(503))]),
        )),
        FactoryItem::from(MockResponse::new("", PhpArray::new())),
    ];

    let client = ScopingHttpClient::for_base_uri(
        RetryableHttpClient::new(
            MockHttpClient::with_factory(ResponseFactory::sequence(responses)),
            Some(Arc::new(
                GenericRetryStrategy::with_codes(default_retry_status_codes(), 0).unwrap(),
            )),
            3,
            None,
        ),
        "https://foo.example.com/app/",
        PhpArray::new(),
        None,
    )
    .unwrap();

    let response = client
        .request("GET", b"santysisi", PhpArray::new())
        .unwrap();
    assert_eq!(200, response.get_status_code().unwrap());
    assert_eq!(
        "https://foo.example.com/app/santysisi",
        text(&response.get_info(Some("url")))
    );
}
