//! MockResponseTest.php at symfony/http-client
//! 020afd9d29ab335de99ba997346a900f8f983d5f.
//!
//! Upstream: symfony/http-client Tests/Response/MockResponseTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array, stream};
use php2rs_rustfony_http_client::response::stream_wrapper::StreamWrapper;
use php2rs_rustfony_http_client::{
    FactoryItem, HttpClientInterface, MockBody, MockHttpClient, MockResponse, ResponseFactory,
    ResponseInterface,
};

use crate::php::{assoc, s, upstream_fixture};

fn from_request(url: &str, mock: &std::sync::Arc<MockResponse>) -> std::sync::Arc<MockResponse> {
    MockResponse::from_request("GET", url.as_bytes(), PhpArray::new(), mock.clone()).unwrap()
}

#[test]
fn testTotalTimeShouldBeSimulatedWhenNotProvided() {
    let response = MockResponse::new("body", PhpArray::new());
    let response = from_request("https://example.com/file.txt", &response);

    let total_time = response.get_info(Some("total_time"));
    assert!(!total_time.is_null());
    assert!(
        matches!(total_time, Value::Float(t) if t > 0.0),
        "{total_time:?}"
    );
}

#[test]
fn testTotalTimeShouldNotBeSimulatedWhenProvided() {
    let total_time = 4.2;
    let response = MockResponse::new("body", assoc([("total_time", Value::Float(total_time))]));
    let response = from_request("https://example.com/file.txt", &response);

    assert_eq!(
        Value::Float(total_time),
        response.get_info(Some("total_time"))
    );
}

#[test]
fn testToArray() {
    let data = assoc([("color", s("orange")), ("size", Value::Int(42))]);
    let response = MockResponse::new(r#"{"color":"orange","size":42}"#, PhpArray::new());
    let response = from_request("https://example.com/file.json", &response);

    assert_eq!(data, response.to_array(true).unwrap());
}

#[test]
fn testToArrayError() {
    // toArrayErrors(), with the PHP < 8.6 messages.
    let cases = [
        ("", "Response body is empty."),
        (
            "not json",
            "Syntax error for \"https://example.com/file.json\".",
        ),
        (
            "[1,2}",
            "State mismatch (invalid or malformed JSON) for \"https://example.com/file.json\".",
        ),
        (
            "\"not an array\"",
            "JSON content was expected to decode to an array, \"string\" returned for \"https://example.com/file.json\".",
        ),
        (
            "8",
            "JSON content was expected to decode to an array, \"int\" returned for \"https://example.com/file.json\".",
        ),
    ];
    for (content, message) in cases {
        let response = MockResponse::new(
            content,
            assoc([("response_headers", Value::Array(PhpArray::new()))]),
        );
        let response = from_request("https://example.com/file.json", &response);
        let error = response.to_array(true).unwrap_err();

        assert!(
            error.is_a("Symfony\\Contracts\\HttpClient\\Exception\\DecodingExceptionInterface")
                && error.is_a("Symfony\\Component\\HttpClient\\Exception\\JsonException"),
            "{error}"
        );
        assert!(
            error.message().to_string().contains(message),
            "{error} / {message}"
        );
    }
}

#[test]
fn testUrlHttpMethodMockResponse() {
    let response_mock = MockResponse::new(r#"{"foo":"bar"}"#, PhpArray::new());
    let url = "https://example.com/some-endpoint";
    let response = from_request(url, &response_mock);

    assert_eq!(s("GET"), response.get_info(Some("http_method")));
    assert_eq!(Some("GET".to_owned()), response_mock.get_request_method());

    assert_eq!(s(url), response.get_info(Some("url")));
    assert_eq!(
        Some(url.to_owned()),
        response_mock.get_request_url().map(|u| u.to_string())
    );
}

#[test]
fn testRedirectUrlIsResolvedFromTheLocationHeader() {
    let check = |url, info: PhpArray, status, redirect_url: Option<&str>| {
        let response = from_request(url, &MockResponse::new("", info));

        assert_eq!(status, response.get_status_code().unwrap());
        assert_eq!(
            redirect_url.map_or(Value::Null, s),
            response.get_info(Some("redirect_url"))
        );
    };
    let location = |url: &str| php_array!["Location" => url];

    check(
        "https://example.com/foo/bar?a=b",
        php_array!["http_code" => 302, "response_headers" => location("../baz?c=d")],
        302,
        Some("https://example.com/baz?c=d"),
    );
    check(
        "https://example.com/",
        php_array![
            "http_code" => 307,
            "response_headers" => location("https://example.org/"),
            "redirect_url" => "https://example.net/",
        ],
        307,
        Some("https://example.net/"),
    );
    check(
        "https://example.com/",
        php_array![
            "http_code" => 301,
            "response_headers" => location("https://example.org/"),
            "redirect_url" => Value::Null,
        ],
        301,
        None,
    );
    check(
        "https://example.com/",
        php_array!["http_code" => 201, "response_headers" => location("https://example.org/")],
        201,
        None,
    );
    check(
        "https://example.com/",
        php_array!["http_code" => 302],
        302,
        None,
    );
}

#[test]
fn testErrorIsTakenIntoAccountInInitialization() {
    let mock = MockResponse::new("", assoc([("error", s("ccc error"))]));
    let error = from_request("https://symfony.com", &mock)
        .get_status_code()
        .unwrap_err();

    assert!(
        error.is_a("Symfony\\Component\\HttpClient\\Exception\\TransportException"),
        "{error}"
    );
    assert!(error.message().to_string().contains("ccc error"), "{error}");
}

#[test]
fn testCancelingAMockResponseNotIssuedByMockHttpClient() {
    let mock_response = MockResponse::new("", PhpArray::new());
    mock_response.cancel();

    assert_eq!(Value::Bool(true), mock_response.get_info(Some("canceled")));
}

#[test]
fn testMustBeIssuedByMockHttpClient() {
    let error = MockResponse::new("", PhpArray::new())
        .get_content(true)
        .unwrap_err();

    assert!(
        error.is_a("Symfony\\Component\\HttpClient\\Exception\\InvalidArgumentException"),
        "{error}"
    );
    assert!(
        error
            .message()
            .to_string()
            .contains("MockResponse instances must be issued by MockHttpClient before processing."),
        "{error}"
    );
}

#[test]
fn testFromFile() {
    let Some(path) = upstream_fixture("Response/Fixtures/response.txt") else {
        return;
    };
    let response = MockResponse::from_file(path.as_bytes(), PhpArray::new()).unwrap();
    let client = MockHttpClient::with_factory(ResponseFactory::response(response));
    let response = client
        .request("GET", b"https://symfony.com", PhpArray::new())
        .unwrap();

    assert_eq!(
        "foo bar ccc",
        response.get_content(true).unwrap().to_string()
    );
}

#[test]
fn testTrailersAreHeldUntilTheResponseCompletes() {
    let trailers = php_array!["grpc-status" => php_array!["0"]];
    let client = MockHttpClient::with_factory(ResponseFactory::response(MockResponse::new(
        MockBody::pieces(["hel", "lo"]),
        php_array!["trailers" => trailers.clone()],
    )));
    let response = client
        .request("GET", b"https://example.com", PhpArray::new())
        .unwrap();
    let mut seen = Vec::new();

    for item in client.stream(vec![Arc::clone(&response)], None) {
        let (_, chunk) = item.unwrap();
        seen.push((
            chunk.is_last().unwrap(),
            response.get_info(Some("trailers")),
        ));
    }

    assert_eq!(Some(&(false, Value::Null)), seen.first());
    assert_eq!(Some(&(true, Value::Array(trailers))), seen.last());
}

#[test]
fn testTrailersOfAFailedResponseAreNull() {
    let client = MockHttpClient::with_factory(ResponseFactory::response(MockResponse::new(
        "",
        php_array![
            "error" => "boom",
            "trailers" => php_array!["grpc-status" => php_array!["0"]],
        ],
    )));
    let response = client
        .request("GET", b"https://example.com", PhpArray::new())
        .unwrap();

    let error = response.get_content(true).unwrap_err();
    assert!(
        error.is_a("Symfony\\Component\\HttpClient\\Exception\\TransportException"),
        "{error}"
    );

    assert_eq!(Value::Null, response.get_info(Some("trailers")));
}

#[test]
fn testStreamSizeIsReadFromContentLength() {
    let headers = |headers: PhpArray| php_array!["response_headers" => headers];
    let client = MockHttpClient::with_factory(ResponseFactory::sequence(
        [
            headers(php_array!["Content-Length" => "4"]),
            PhpArray::new(),
            headers(php_array!["Content-Length" => "4", "Content-Encoding" => "gzip"]),
            headers(php_array!["Content-Length" => "4", "Transfer-Encoding" => "chunked"]),
        ]
        .map(|info| FactoryItem::from(MockResponse::new("body", info))),
    ));

    let size = || {
        let response = client
            .request("GET", b"http://example.com/", PhpArray::new())
            .unwrap();
        let stream = response.to_stream(true).unwrap().unwrap();
        let resource = StreamWrapper::into_resource(stream);
        stream::fstat(&resource)
            .unwrap()
            .and_then(|stat| stat.get(&Key::from("size")).cloned())
    };
    assert_eq!(Some(Value::Int(4)), size());
    assert_eq!(None, size());
    assert_eq!(None, size());
    assert_eq!(None, size());
}
