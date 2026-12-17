//! Helpers for the tests of the mailer bridges' API transports: what a
//! `MockHttpClient` callback reads from the request options, and the
//! `JsonMockResponse` it returns.
//!
//! Upstream: none

use php_value::{Key, PhpArray, Value};
use symfony_http_client::mock_http_client::Returned;
use symfony_http_client::response::JsonMockResponse;

use crate::transport::api_support::text;
pub use crate::transport::api_support::{at, get};

/// `$options['headers'][$index]`, as a string (`''` when not set).
#[must_use]
pub fn header_line(options: &PhpArray, index: i64) -> String {
    match at(options, "headers") {
        Value::Array(headers) => headers.get(&Key::Int(index)).map_or_default(text),
        _ => String::new(),
    }
}

/// `json_decode($options['body'], true)` (an empty array when the body
/// is not a JSON object).
#[must_use]
pub fn json_body(options: &PhpArray) -> PhpArray {
    match php_value::json::decode_assoc(text(at(options, "body")).as_bytes(), 512, false) {
        Ok(Value::Array(body)) => body,
        _ => PhpArray::new(),
    }
}

/// `(string) $value`.
#[must_use]
pub fn string_of(value: &Value) -> String {
    text(value)
}

/// The strings of a list (empty when the value is not an array).
#[must_use]
pub fn strings_of(value: &Value) -> Vec<String> {
    match value {
        Value::Array(list) => list.values().map(text).collect(),
        _ => Vec::new(),
    }
}

/// `new JsonMockResponse($body, ['http_code' => $http_code])`.
///
/// # Panics
///
/// When the body cannot be encoded as JSON (a test bug).
#[must_use]
pub fn json_response(body: &Value, http_code: i64) -> Returned {
    let mut info = PhpArray::new();
    info.insert("http_code", Value::from(http_code));
    #[expect(clippy::expect_used, reason = "test helper: a bad body is a test bug")]
    Returned::from(JsonMockResponse::new(body, info).expect("a JSON body"))
}

/// `new MockHttpClient()`.
#[must_use]
pub fn mock_client() -> crate::transport::abstract_http_transport::SharedHttpClient {
    std::sync::Arc::new(symfony_http_client::MockHttpClient::new(
        symfony_http_client::mock_http_client::ResponseFactory::None,
        None,
    ))
}

/// `new MockHttpClient($callback)`.
#[must_use]
pub fn callback_client(
    callback: impl Fn(&str, &str, &PhpArray) -> Returned + Send + Sync + 'static,
) -> crate::transport::abstract_http_transport::SharedHttpClient {
    std::sync::Arc::new(symfony_http_client::MockHttpClient::new(
        symfony_http_client::mock_http_client::ResponseFactory::callback(
            move |method, url, options| {
                Ok(callback(method, &String::from_utf8_lossy(url), options))
            },
        ),
        None,
    ))
}
