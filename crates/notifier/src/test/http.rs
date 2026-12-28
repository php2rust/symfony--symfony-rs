//! Helpers for the tests of the bridges' transports: a `MockHttpClient`,
//! the `MockResponse`s it returns, and what a callback reads from the
//! request options.
//!
//! Upstream: none

#![cfg(feature = "http-client")]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
pub use symfony_http_client::mock_http_client::Returned;
use symfony_http_client::mock_http_client::{FactoryItem, ResponseFactory};
use symfony_http_client::{JsonMockResponse, MockHttpClient, MockResponse, Response};

use crate::transport::SharedHttpClient;
pub use crate::transport::http_support::{at, get, text};

/// `new MockHttpClient()`.
#[must_use]
pub fn mock_client() -> SharedHttpClient {
    Arc::new(MockHttpClient::new(ResponseFactory::None, None))
}

/// `new MockHttpClient($callback)`.
#[must_use]
pub fn callback_client(
    callback: impl Fn(&str, &str, &PhpArray) -> Returned + Send + Sync + 'static,
) -> SharedHttpClient {
    Arc::new(MockHttpClient::new(
        ResponseFactory::callback(move |method, url, options| {
            Ok(callback(method, &String::from_utf8_lossy(url), options))
        }),
        None,
    ))
}

/// `new MockHttpClient([$response, ...])`.
#[must_use]
pub fn responses_client(responses: Vec<Response>) -> SharedHttpClient {
    Arc::new(MockHttpClient::new(
        ResponseFactory::sequence(responses.into_iter().map(FactoryItem::Response)),
        None,
    ))
}

/// `['http_code' => $http_code]`.
#[must_use]
pub fn http_code(http_code: i64) -> PhpArray {
    let mut info = PhpArray::new();
    info.insert("http_code", Value::from(http_code));
    info
}

/// `new MockResponse($body, ['http_code' => $http_code])`.
#[must_use]
pub fn mock_response(body: &str, http_code: i64) -> Response {
    MockResponse::new(body.to_owned(), self::http_code(http_code))
}

/// `new JsonMockResponse($body, ['http_code' => $http_code])`.
///
/// # Panics
///
/// When the body cannot be encoded as JSON (a test bug).
#[must_use]
pub fn json_response(body: &Value, http_code: i64) -> Response {
    #[expect(clippy::expect_used, reason = "test helper: a bad body is a test bug")]
    JsonMockResponse::new(body, self::http_code(http_code)).expect("a JSON body")
}

/// `json_encode($value)`.
///
/// # Panics
///
/// When the value cannot be encoded (a test bug).
#[must_use]
pub fn json_encode(value: &Value) -> String {
    #[expect(clippy::expect_used, reason = "test helper: a bad value is a test bug")]
    php2rs_compatibility_tools::value::json::encode(value, 0, 512)
        .ok()
        .and_then(|encoded| encoded.json)
        .expect("JSON")
}

/// `$options['headers'][$index]`, as a string (`''` when not set).
#[must_use]
pub fn header_line(options: &PhpArray, index: i64) -> String {
    match at(options, "headers") {
        Value::Array(headers) => headers.get(&Key::Int(index)).map_or_else(String::new, text),
        _ => String::new(),
    }
}

/// The request's headers, as `Name: value` lines.
#[must_use]
pub fn header_lines(options: &PhpArray) -> Vec<String> {
    match at(options, "headers") {
        Value::Array(headers) => headers.values().map(text).collect(),
        _ => Vec::new(),
    }
}

/// `json_decode($options['body'], true)` (`null` when the body is not
/// JSON).
#[must_use]
pub fn json_body(options: &PhpArray) -> Value {
    php2rs_compatibility_tools::value::json::decode_assoc(
        text(at(options, "body")).as_bytes(),
        512,
        false,
    )
    .unwrap_or(Value::Null)
}
