//! What the tests of the bridges share: a client that records its
//! requests, answers, and providers of tokens. The bridges include this
//! file.
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::object::Closure;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value, json};
use symfony_http_client::HttpClientInterface as _;
use symfony_http_client::mock_http_client::{MockHttpClient, ResponseFactory, Returned};
use symfony_http_client::response::mock_response::{MockBody, MockResponse};
use symfony_key_management::DataKey;
use symfony_key_management::exception::{Result, is_a};
use symfony_key_management::http::TokenProviderInterface;

/// `expectException($class)`, with a class of the component or its parent.
#[track_caller]
pub fn assert_throws<T>(class: &str, result: Result<T>) -> Thrown {
    let Err(e) = result else {
        panic!("no exception, {class} expected");
    };
    assert!(is_a(&e, class), "{class} expected, got {e:?}");
    e
}

/// `expectException($class)` and `expectExceptionMessage($message)`.
#[track_caller]
pub fn assert_throws_message<T>(class: &str, message: &str, result: Result<T>) -> Thrown {
    let e = assert_throws(class, result);
    let given = e.message.to_string_lossy();
    assert!(
        given.contains(message),
        "{message:?} expected, got {given:?}"
    );
    e
}

/// `$dataKey->use(static fn (string $p): string => $p)`.
pub fn plaintext(data_key: &DataKey) -> Vec<u8> {
    data_key.use_key(|key| Ok(key.to_vec())).unwrap()
}

/// `json_decode($json, true)`.
pub fn decoded(text: &str) -> PhpArray {
    let value = json::decode_assoc(text.as_bytes(), 512, false).unwrap();
    value.as_array().unwrap().clone()
}

/// One request that the client got.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub method: String,
    pub url: String,
    pub body: String,
    pub headers: Vec<String>,
    pub options: PhpArray,
}

impl Request {
    /// `json_decode($options['body'], true)`.
    pub fn json(&self) -> PhpArray {
        decoded(&self.body)
    }

    /// `json_decode($options['body'], true)[$key]`, a string or absent.
    pub fn field(&self, key: &str) -> Option<String> {
        let value = self.json().get(&Key::from(key)).cloned()?;
        Some(value.as_string().unwrap().to_string_lossy().into_owned())
    }

    /// The value of a header.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find_map(|line| line.strip_prefix(name)?.strip_prefix(": "))
    }

    /// `[$options['timeout'], $options['max_duration']]`.
    pub fn timeouts(&self) -> [f64; 2] {
        ["timeout", "max_duration"].map(|name| float(self.options.get(&Key::from(name))))
    }
}

/// A float option.
#[track_caller]
pub fn float(value: Option<&Value>) -> f64 {
    match value {
        Some(Value::Float(value)) => *value,
        other => panic!("no float: {other:?}"),
    }
}

/// The requests of a client, in their order.
#[derive(Clone, Default)]
pub struct Requests(Arc<Mutex<Vec<Request>>>);

impl Requests {
    pub fn all(&self) -> Vec<Request> {
        self.0.lock().unwrap().clone()
    }

    pub fn count(&self) -> usize {
        self.0.lock().unwrap().len()
    }

    /// The only request.
    #[track_caller]
    pub fn one(&self) -> Request {
        let mut all = self.all();
        assert_eq!(1, all.len());
        all.remove(0)
    }

    pub fn urls(&self) -> Vec<String> {
        self.all().into_iter().map(|request| request.url).collect()
    }
}

/// `new MockHttpClient($callback, $baseUri)`: `answer` gets the request
/// and the number of requests, this one included.
pub fn mock_with(
    base_uri: Option<&str>,
    answer: impl Fn(&Request, usize) -> Arc<MockResponse> + Send + Sync + 'static,
) -> (MockHttpClient, Requests) {
    let requests = Requests::default();
    let log = requests.clone();
    let factory = ResponseFactory::callback(move |method, url, options| {
        let headers = options.get(&Key::from("headers")).and_then(Value::as_array);
        let body = options.get(&Key::from("body")).and_then(Value::as_string);
        let request = Request {
            method: method.to_owned(),
            url: String::from_utf8_lossy(url).into_owned(),
            body: body.map_or_else(String::new, |body| body.to_string_lossy().into_owned()),
            headers: headers.map_or_else(Vec::new, |headers| {
                headers
                    .values()
                    .map(|line| line.as_string().unwrap().to_string_lossy().into_owned())
                    .collect()
            }),
            options: options.clone(),
        };
        let count = {
            let mut log = log.0.lock().unwrap();
            log.push(request.clone());
            log.len()
        };
        Ok(Returned::from(answer(&request, count)))
    });
    let client = MockHttpClient::new(factory, base_uri.or(Some("https://example.com")));
    (client, requests)
}

/// [`mock_with`], as the client that a bridge takes.
pub fn mock(
    base_uri: &str,
    answer: impl Fn(&Request, usize) -> Arc<MockResponse> + Send + Sync + 'static,
) -> (Arc<MockHttpClient>, Requests) {
    let (client, requests) = mock_with(Some(base_uri), answer);
    (Arc::new(client), requests)
}

/// `new MockHttpClient([...], $baseUri)`: one response after the other.
pub fn sequence(
    base_uri: &str,
    responses: Vec<Arc<MockResponse>>,
) -> (Arc<MockHttpClient>, Requests) {
    let responses = Mutex::new(responses.into_iter());
    mock(base_uri, move |request, _| {
        let next = responses.lock().unwrap().next();
        next.unwrap_or_else(|| panic!("Unexpected request: {}", request.url))
    })
}

/// `new MockHttpClient($response, $baseUri)`.
pub fn single(base_uri: &str, response: Arc<MockResponse>) -> Arc<MockHttpClient> {
    sequence(base_uri, vec![response]).0
}

/// A client that must not be called.
pub fn never(base_uri: &str) -> Arc<MockHttpClient> {
    sequence(base_uri, vec![]).0
}

/// `$client->withOptions(['buffer' => false])`.
pub fn unbuffered(client: &MockHttpClient) -> Arc<MockHttpClient> {
    let mut options = PhpArray::new();
    options.insert("buffer", Value::Bool(false));
    Arc::new(client.with_options(options).unwrap())
}

/// `$client->withOptions(['on_progress' => ...])`, that counts the
/// canceled responses.
pub fn counting_cancels(client: &MockHttpClient) -> (Arc<MockHttpClient>, Arc<Mutex<usize>>) {
    let canceled = Arc::new(Mutex::new(0));
    let count = Arc::clone(&canceled);
    let mut options = PhpArray::new();
    options.insert(
        "on_progress",
        Closure::object(move |arguments| {
            let info = arguments.get(2).and_then(Value::as_array);
            let is_canceled = info.and_then(|info| info.get(&Key::from("canceled")));
            if is_canceled.is_some_and(Value::is_truthy) {
                *count.lock().unwrap() += 1;
            }
            Value::Null
        }),
    );
    (Arc::new(client.with_options(options).unwrap()), canceled)
}

/// `new MockResponse($body, ['http_code' => $status])`.
pub fn response(status: i64, body: impl Into<MockBody>) -> Arc<MockResponse> {
    let mut info = PhpArray::new();
    info.insert("http_code", Value::Int(status));
    MockResponse::new(body, info)
}

/// `new MockResponse(json_encode($data))`.
pub fn ok(body: impl Into<MockBody>) -> Arc<MockResponse> {
    response(200, body)
}

/// A response whose body stops with an idle timeout after `start`.
pub fn cut(status: i64, start: &'static str) -> Arc<MockResponse> {
    response(status, MockBody::pieces([start, ""]))
}

/// A redirection to another host.
pub fn redirection() -> Arc<MockResponse> {
    let mut headers = PhpArray::new();
    headers.insert("location", Value::from("https://elsewhere.example.com/"));
    let mut info = PhpArray::new();
    info.insert("http_code", Value::Int(307));
    info.insert("response_headers", Value::Array(headers));
    MockResponse::new("", info)
}

/// `$client->withOptions(['timeout' => 42.0, 'max_duration' => 120.0])`.
pub fn with_own_timeouts(client: &MockHttpClient) -> Arc<MockHttpClient> {
    let mut options = PhpArray::new();
    options.insert("timeout", Value::Float(42.0));
    options.insert("max_duration", Value::Float(120.0));
    Arc::new(client.with_options(options).unwrap())
}

/// A provider that gives the tokens in their order, and an exception when
/// none is left.
pub struct Tokens {
    tokens: Mutex<std::vec::IntoIter<Result<PhpString>>>,
    pub invalidated: Mutex<Vec<String>>,
}

impl Tokens {
    pub fn new(tokens: Vec<Result<PhpString>>) -> Arc<Self> {
        Arc::new(Self {
            tokens: Mutex::new(tokens.into_iter()),
            invalidated: Mutex::default(),
        })
    }

    pub fn of(tokens: &[&str]) -> Arc<Self> {
        Self::new(
            tokens
                .iter()
                .map(|token| Ok(PhpString::from(*token)))
                .collect(),
        )
    }

    pub fn invalidated(&self) -> Vec<String> {
        self.invalidated.lock().unwrap().clone()
    }
}

impl TokenProviderInterface for Tokens {
    fn get_token(&self) -> Result<PhpString> {
        let next = self.tokens.lock().unwrap().next();
        next.unwrap_or_else(|| Err(Thrown::new("LogicException", "No token left.", 0)))
    }

    fn invalidate_token(&self, token: &[u8]) {
        let token = String::from_utf8_lossy(token).into_owned();
        self.invalidated.lock().unwrap().push(token);
    }
}

/// A provider with one token that is never rejected.
pub struct StaticToken(pub &'static str);

impl TokenProviderInterface for StaticToken {
    fn get_token(&self) -> Result<PhpString> {
        Ok(PhpString::from(self.0))
    }

    fn invalidate_token(&self, _token: &[u8]) {}
}

/// `new TransportException($message)`.
pub fn transport_exception(message: &str) -> Thrown {
    symfony_http_client::Exception::transport(message).into_thrown()
}
