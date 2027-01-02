//! Helpers for the tests of the bridges' transports: a `MockHttpClient`,
//! the `MockResponse`s it returns, and what a callback reads from the
//! request options.
//!
//! Upstream: none

#![cfg(feature = "http-client")]

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
pub use symfony_http_client::mock_http_client::Returned;
use symfony_http_client::mock_http_client::{FactoryItem, ResponseFactory};
use symfony_http_client::{
    HttpClientInterface, JsonMockResponse, MockHttpClient, MockResponse, Response,
};

use crate::message::SharedMessage;
pub use crate::transport::http_support::{at, get, text};
use crate::transport::{SharedHttpClient, TransportInterface};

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

/// One recorded request: the method, the URL and the options.
type Request = (String, String, PhpArray);

/// The requests that a [`recording_client`] received.
#[derive(Debug, Default)]
pub struct Requests(Mutex<Vec<Request>>);

impl Requests {
    fn all(&self) -> MutexGuard<'_, Vec<Request>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `$client->getRequestsCount()`.
    #[must_use]
    pub fn count(&self) -> usize {
        self.all().len()
    }

    /// The `METHOD URL` lines of the requests.
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        self.all()
            .iter()
            .map(|(method, url, _)| format!("{method} {url}"))
            .collect()
    }

    /// The `$options` of the last request (empty without a request).
    #[must_use]
    pub fn options(&self) -> PhpArray {
        self.all()
            .last()
            .map_or_else(PhpArray::new, |(_, _, options)| options.clone())
    }

    /// `json_decode($options['body'], true)[$key] ?? null` of the last
    /// request.
    #[must_use]
    pub fn json(&self, key: &str) -> Value {
        get(&json_body(&self.options()), key).clone()
    }

    /// `$options['body']` of the last request.
    #[must_use]
    pub fn body(&self) -> String {
        text(at(&self.options(), "body"))
    }
}

/// `new MockHttpClient($callback)`, with the requests it receives.
#[must_use]
pub fn recording_client(
    reply: impl Fn(&str, &str, &PhpArray) -> Response + Send + Sync + 'static,
) -> (SharedHttpClient, Arc<Requests>) {
    let requests = Arc::new(Requests::default());
    let recorded = Arc::clone(&requests);
    let client = callback_client(move |method, url, options| {
        recorded
            .all()
            .push((method.to_owned(), url.to_owned(), options.clone()));
        Returned::Response(reply(method, url, options))
    });
    (client, requests)
}

/// `(new MockHttpClient($response))->withOptions(['buffer' => false])`.
///
/// # Panics
///
/// When the option is refused (a test bug).
#[must_use]
pub fn unbuffered_client(response: Response) -> SharedHttpClient {
    let client = MockHttpClient::new(
        ResponseFactory::sequence([FactoryItem::Response(response)]),
        None,
    );
    let options = crate::transport::http_support::array([("buffer", Value::Bool(false))]);
    #[expect(
        clippy::expect_used,
        reason = "test helper: a bad option is a test bug"
    )]
    Arc::new(client.with_options(options).expect("the client's options"))
}

/// `$this->expectException(TransportException::class);
/// $this->expectExceptionMessage($message); $transport->send($message)`.
///
/// # Panics
///
/// When the message is sent, or for another exception.
pub fn assert_transport_exception(
    message: &str,
    transport: &dyn TransportInterface,
    sent: &SharedMessage,
) {
    match transport.send(sent) {
        #[expect(clippy::panic, reason = "test helper: an assertion")]
        Ok(_) => panic!("expected a TransportException: {message}"),
        Err(error) => {
            assert!(
                error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"),
                "{}: {error}",
                error.class_name()
            );
            assert!(error.message().contains(message), "{error}");
        }
    }
}
