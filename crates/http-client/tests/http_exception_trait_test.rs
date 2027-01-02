//! HttpExceptionTraitTest.php at symfony/http-client
//! 020afd9d29ab335de99ba997346a900f8f983d5f. PHPUnit's stub response is a
//! small `ResponseInterface` here; `TestException` (a plain `\Exception`
//! that uses the trait) is `Kind::Other("TestException")`.
//!
//! Upstream: symfony/http-client Tests/Exception/HttpExceptionTraitTest.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_http_client::{
    Exception, HttpClientInterface, Kind, MockBody, MockHttpClient, MockResponse, ResponseFactory,
    ResponseInterface,
};

use crate::php::{assoc, list, s};

/// `$this->createStub(ResponseInterface::class)` with `getInfo()` and
/// `getContent()` set.
#[derive(Debug)]
struct StubResponse {
    mime_type: String,
    json: String,
}

impl ResponseInterface for StubResponse {
    fn get_status_code(&self) -> php2rs_rustfony_http_client::Result<i64> {
        Ok(0)
    }

    fn get_headers(&self, _throw: bool) -> php2rs_rustfony_http_client::Result<PhpArray> {
        Ok(PhpArray::new())
    }

    fn get_content(&self, _throw: bool) -> php2rs_rustfony_http_client::Result<PhpString> {
        Ok(PhpString::from(self.json.as_bytes()))
    }

    fn to_array(&self, _throw: bool) -> php2rs_rustfony_http_client::Result<PhpArray> {
        Ok(PhpArray::new())
    }

    fn cancel(&self) {}

    fn get_info(&self, info_type: Option<&str>) -> Value {
        match info_type {
            Some("http_code") => Value::Int(400),
            Some("url") => s("http://example.com"),
            Some("response_headers") => Value::Array(list([
                s("HTTP/1.1 400 Bad Request"),
                s(format!("Content-Type: {}", self.mime_type)),
            ])),
            _ => Value::Null,
        }
    }

    fn into_any(self: Arc<Self>) -> Arc<dyn Any + Send + Sync> {
        self
    }
}

#[test]
fn testParseError() {
    // provideParseError()
    let error_without_message = "HTTP/1.1 400 Bad Request returned for \"http://example.com\".";
    let error_with_message = "An error occurred\n\nSome details";
    let cases = [
        (
            "application/ld+json",
            r#"{"hydra:title": "An error occurred", "hydra:description": "Some details"}"#,
            error_with_message,
        ),
        (
            "application/problem+json",
            r#"{"title": "An error occurred", "detail": "Some details"}"#,
            error_with_message,
        ),
        (
            "application/vnd.api+json",
            r#"{"title": "An error occurred", "detail": "Some details"}"#,
            error_with_message,
        ),
        (
            "application/json",
            r#"{"title": "An error occurred", "detail": {"field_name": ["Some details"]}}"#,
            error_without_message,
        ),
    ];
    for (mime_type, json, expected_message) in cases {
        let response = Arc::new(StubResponse {
            mime_type: mime_type.to_owned(),
            json: json.to_owned(),
        });

        let e = Exception::http(Kind::Other("TestException".to_owned()), response, None);
        assert_eq!(400, e.code());
        assert_eq!(expected_message, e.message().to_string());
    }
}

#[test]
fn testParseErrorOnAStreamedResponse() {
    let e = request_error(
        r#"{"title": "An error occurred", "detail": "Some details"}"#,
        PhpArray::new(),
        "application/problem+json",
    );

    assert_eq!("An error occurred\n\nSome details", e.message().to_string());
}

#[test]
fn testParseErrorKeepsTheHeadOfTheBodyOnly() {
    let e = request_error(
        &long_error_body(),
        PhpArray::new(),
        "application/problem+json",
    );

    assert_eq!(
        "HTTP/1.1 400 Bad Request returned for \"http://example.com/\".",
        e.message().to_string()
    );
}

#[test]
fn testBufferedResponseStaysReadable() {
    let e = request_error(
        &long_error_body(),
        PhpArray::new(),
        "application/problem+json",
    );

    assert_eq!(
        long_error_body(),
        e.response()
            .unwrap()
            .get_content(false)
            .unwrap()
            .to_string()
    );
}

#[test]
fn testUnbufferedResponseStaysUnreadable() {
    let e = request_error(
        &long_error_body(),
        assoc([("buffer", Value::Bool(false))]),
        "application/problem+json",
    );

    let error = e.response().unwrap().get_content(false).unwrap_err();
    assert!(
        error.is_a("Symfony\\Component\\HttpClient\\Exception\\TransportException"),
        "{error}"
    );
    assert!(
        error
            .message()
            .to_string()
            .contains("Cannot get the content of the response twice: buffering is disabled."),
        "{error}"
    );
}

#[test]
fn testNonJsonResponseIsNotRead() {
    let e = request_error(
        &long_error_body(),
        assoc([("buffer", Value::Bool(false))]),
        "text/plain",
    );

    assert_eq!(
        long_error_body(),
        e.response()
            .unwrap()
            .get_content(false)
            .unwrap()
            .to_string()
    );
}

/// `json_encode(['title' => 'An error occurred', 'detail' => str_repeat('x', 64 * 1024)])`.
fn long_error_body() -> String {
    format!(
        r#"{{"title":"An error occurred","detail":"{}"}}"#,
        "x".repeat(64 * 1024)
    )
}

fn request_error(body: &str, options: PhpArray, content_type: &str) -> Exception {
    let pieces: Vec<Vec<u8>> = body.as_bytes().chunks(16384).map(<[u8]>::to_vec).collect();
    let mock = MockResponse::new(
        MockBody::pieces(pieces),
        assoc([
            ("http_code", Value::Int(400)),
            (
                "response_headers",
                Value::Array(list([
                    s("HTTP/1.1 400 Bad Request"),
                    s(format!("Content-Type: {content_type}")),
                ])),
            ),
        ]),
    );
    let client = MockHttpClient::with_factory(ResponseFactory::response(mock));

    let error = client
        .request("GET", b"http://example.com/", options)
        .unwrap()
        .get_headers(true)
        .expect_err("Symfony\\Component\\HttpClient\\Exception\\ClientException expected");
    assert!(
        error.is_a("Symfony\\Component\\HttpClient\\Exception\\ClientException"),
        "{error}"
    );
    error
}
