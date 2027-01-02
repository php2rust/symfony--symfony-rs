//! The tests of MockHttpClientTest.php at symfony/http-client
//! 020afd9d29ab335de99ba997346a900f8f983d5f: the class's own tests, and
//! the ones it inherits from `HttpClientTestCase` (both the contracts' and
//! http-client's) with the clients of its `getHttpClient()`: canned
//! `MockResponse`s, a stub client for `testInformationalResponseStream`,
//! or by default a `MockHttpClient` whose responses a `NativeHttpClient`
//! completed against the test server. Upstream skips
//! `testHttp2PushVulcain*`, `testUnixSocket`, `testDoesNotThrowOnDestruct*`
//! and the tests its `getHttpClient()` marks skipped (n/a in the parity
//! manifest).
//!
//! PHP generators and `\ArrayIterator` are Rust iterators here: a body
//! generator is [`MockBody::iter`], a throw in it or an exception object in
//! the body is an `Err` piece. A callable that returns a `\Generator`
//! returns an object of class `Generator`.
//!
//! Upstream: symfony/http-client Tests/MockHttpClientTest.php

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{
    Key, PhpArray, PhpObject, PhpString, Value, php_array, stream,
};
use php2rs_rustfony_http_client::callback::Callback;
use php2rs_rustfony_http_client::chunk::{DataChunk, ErrorChunk};
use php2rs_rustfony_http_client::{
    Chunk, ChunkInterface, Exception, FactoryItem, HttpClientInterface, MockBody, MockHttpClient,
    MockResponse, NativeHttpClient, Response, ResponseFactory, ResponseStream, Returned,
};

use crate::component_http_client_test_case as own;
use crate::http_client_test_case::{self as case, Harness, set_up};
use crate::php::{assoc, at, list, php_temp, s, strings};
use crate::test_logger::TestLogger;

const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\HttpClient\\Exception\\TransportException";

fn empty() -> PhpArray {
    PhpArray::new()
}

fn mock(body: &str) -> Arc<MockResponse> {
    MockResponse::new(body, empty())
}

fn body_of(options: &PhpArray) -> String {
    at(options, "body")
        .as_string()
        .map_or_else(String::new, ToString::to_string)
}

fn assert_transport_error(error: &Exception, message: &str) {
    assert!(error.is_a(TRANSPORT_EXCEPTION), "{error}");
    assert!(
        error.message().to_string().contains(message),
        "{error} / {message}"
    );
}

#[test]
fn testMocking() {
    // mockingProvider()
    let cases: Vec<(&str, ResponseFactory, [&str; 2])> = vec![
        (
            "callable",
            ResponseFactory::callback(|method, url, options| {
                let body = format!(
                    "{method}: {} (body={})",
                    String::from_utf8_lossy(url),
                    body_of(options)
                );
                Ok(Returned::from(MockResponse::new(body, empty())))
            }),
            [
                "POST: https://example.com/foo (body=payload)",
                "POST: https://example.com/bar (body=payload)",
            ],
        ),
        (
            "array of callable",
            ResponseFactory::sequence([1, 2].map(|n| {
                FactoryItem::Callback(Arc::new(
                    move |method: &str, url: &[u8], options: &PhpArray| {
                        let body = format!(
                            "{method}: {} (body={}) [{n}]",
                            String::from_utf8_lossy(url),
                            body_of(options)
                        );
                        Ok(Returned::from(MockResponse::new(body, empty())))
                    },
                ))
            })),
            [
                "POST: https://example.com/foo (body=payload) [1]",
                "POST: https://example.com/bar (body=payload) [2]",
            ],
        ),
        (
            "array of response objects",
            ResponseFactory::sequence([
                FactoryItem::from(mock("static response [1]")),
                FactoryItem::from(mock("static response [2]")),
            ]),
            ["static response [1]", "static response [2]"],
        ),
        (
            "iterator",
            ResponseFactory::sequence(
                vec![mock("static response [1]"), mock("static response [2]")]
                    .into_iter()
                    .map(FactoryItem::from),
            ),
            ["static response [1]", "static response [2]"],
        ),
        ("null", ResponseFactory::None, ["", ""]),
    ];
    for (name, factory, expected_responses) in cases {
        let client = MockHttpClient::with_factory(factory);
        assert_eq!(0, client.get_requests_count(), "{name}");

        for (i, url) in ["/foo", "/bar"].into_iter().enumerate() {
            let response = client
                .request("POST", url.as_bytes(), assoc([("body", s("payload"))]))
                .unwrap();
            assert_eq!(
                expected_responses[i],
                response.get_content(true).unwrap().to_string(),
                "{name}"
            );
        }

        assert_eq!(2, client.get_requests_count(), "{name}");
    }
}

#[test]
fn testValidResponseFactory() {
    // validResponseFactoryProvider()
    let factories = [
        ResponseFactory::callback(|_, _, _| Ok(Returned::from(mock("")))),
        ResponseFactory::response(mock("")),
        ResponseFactory::sequence([FactoryItem::from(mock(""))]),
        ResponseFactory::sequence(vec![mock("")].into_iter().map(FactoryItem::from)),
        ResponseFactory::None,
        ResponseFactory::sequence(std::iter::once_with(|| FactoryItem::from(mock("")))),
    ];
    for factory in factories {
        MockHttpClient::with_factory(factory)
            .request("GET", b"https://foo.bar", empty())
            .unwrap();
    }
}

#[test]
fn testTransportExceptionThrowsIfPerformedMoreRequestsThanConfigured() {
    // transportExceptionProvider()
    let callable = || -> FactoryItem {
        FactoryItem::Callback(Arc::new(|_: &str, _: &[u8], _: &PhpArray| {
            Ok(Returned::from(mock("")))
        }))
    };
    let factories = [
        ResponseFactory::sequence([callable(), callable()]),
        ResponseFactory::sequence([FactoryItem::from(mock("")), FactoryItem::from(mock(""))]),
        ResponseFactory::sequence(vec![mock(""), mock("")].into_iter().map(FactoryItem::from)),
    ];
    for factory in factories {
        let client = MockHttpClient::with_factory(factory);

        client.request("POST", b"/foo", empty()).unwrap();
        client.request("POST", b"/foo", empty()).unwrap();

        let error = client.request("POST", b"/foo", empty()).unwrap_err();
        assert!(error.is_a(TRANSPORT_EXCEPTION), "{error}");
    }
}

/// An object of class `Generator`, as a generator function returns.
#[derive(Debug)]
struct Generator;

impl PhpObject for Generator {
    fn class(&self) -> &'static str {
        "Generator"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

#[test]
fn testInvalidResponseFactory() {
    // invalidResponseFactoryProvider()
    let cases = [
        (
            ResponseFactory::callback(|_, _, _| Ok(Returned::Value(Value::new_object(Generator)))),
            "The response factory passed to MockHttpClient must return/yield an instance of ResponseInterface, \"Generator\" given.",
        ),
        (
            ResponseFactory::callback(|_, _, _| {
                Ok(Returned::Value(Value::Array(list([Value::Null]))))
            }),
            "The response factory passed to MockHttpClient must return/yield an instance of ResponseInterface, \"array\" given.",
        ),
        (
            ResponseFactory::sequence(std::iter::once_with(|| FactoryItem::Value(s("ccc")))),
            "The response factory passed to MockHttpClient must return/yield an instance of ResponseInterface, \"string\" given.",
        ),
    ];
    for (factory, expected_exception_message) in cases {
        let error = MockHttpClient::with_factory(factory)
            .request("GET", b"https://foo.bar", empty())
            .unwrap_err();
        assert_transport_error(&error, expected_exception_message);
    }
}

#[test]
fn testZeroStatusCode() {
    let client = MockHttpClient::with_factory(ResponseFactory::response(MockResponse::new(
        "",
        assoc([("response_headers", Value::Array(list([s("HTTP/1.1 000 ")])))]),
    )));
    let response = client.request("GET", b"https://foo.bar", empty()).unwrap();
    assert_eq!(0, response.get_status_code().unwrap());
}

fn normalized(options: &PhpArray, name: &str) -> Option<Vec<String>> {
    match at(options, "normalized_headers") {
        Value::Array(headers) => headers.get(&Key::from(name)).map(strings),
        _ => None,
    }
}

fn header_line(options: &PhpArray, i: i64) -> String {
    match at(options, "headers") {
        Value::Array(headers) => headers
            .get(&Key::Int(i))
            .and_then(Value::as_string)
            .map_or_else(String::new, ToString::to_string),
        _ => String::new(),
    }
}

#[test]
fn testFixContentLength() {
    let client = MockHttpClient::with_factory(ResponseFactory::None);

    let response = client
        .request_mock(
            "POST",
            b"http://localhost:8057/post",
            assoc([
                ("body", s("abc=def")),
                ("headers", Value::Array(list([s("Content-Length: 4")]))),
            ]),
        )
        .unwrap();

    let request_options = response.get_request_options();
    assert_eq!("Content-Length: 7", header_line(&request_options, 0));
    assert_eq!(
        Some(vec!["Content-Length: 7".to_owned()]),
        normalized(&request_options, "content-length")
    );

    let response = client
        .request_mock(
            "POST",
            b"http://localhost:8057/post",
            assoc([("body", s("abc=def"))]),
        )
        .unwrap();

    let request_options = response.get_request_options();
    assert_eq!("Content-Length: 7", header_line(&request_options, 1));
    assert_eq!(
        Some(vec!["Content-Length: 7".to_owned()]),
        normalized(&request_options, "content-length")
    );

    let response = client
        .request_mock(
            "POST",
            b"http://localhost:8057/post",
            assoc([
                (
                    "body",
                    s("8\r\nSymfony \r\n5\r\nis aw\r\n6\r\nesome!\r\n0\r\n\r\n"),
                ),
                (
                    "headers",
                    Value::Array(list([s("Transfer-Encoding: chunked")])),
                ),
            ]),
        )
        .unwrap();

    let request_options = response.get_request_options();
    assert_eq!(
        Some(vec!["Content-Length: 19".to_owned()]),
        normalized(&request_options, "content-length")
    );

    let response = client
        .request_mock(
            "POST",
            b"http://localhost:8057/post",
            assoc([("body", s(""))]),
        )
        .unwrap();

    let request_options = response.get_request_options();
    assert_eq!(None, normalized(&request_options, "content-length"));
}

/// `$this->assertEquals(new FirstChunk(0, ''), $chunks[0])` and so on.
fn assert_data_chunk(expected: &DataChunk, chunk: &Chunk) {
    let actual = chunk.as_any().downcast_ref::<DataChunk>();
    assert_eq!(Some(expected), actual);
}

/// The three chunks of the tests where the body fails after `bar`.
fn assert_failed_stream(client: &MockHttpClient, error_class: &str) {
    let mut chunks: Vec<Chunk> = Vec::new();
    let response = client
        .request("GET", b"https://symfony.com", empty())
        .unwrap();
    let mut error = None;
    for item in client.stream(vec![response], None) {
        match item {
            Ok((_, chunk)) => chunks.push(chunk),
            Err(e) => {
                error = Some(e);
                break;
            }
        }
    }
    let error = error.expect("the stream must throw");
    assert!(error.is_a(TRANSPORT_EXCEPTION), "{error}");
    let previous = error.previous().expect("a previous exception");
    assert_eq!(error_class, previous.class());
    assert_eq!("bar ccc", previous.message().to_string());
    assert_eq!("bar ccc", error.message().to_string());

    assert_eq!(3, chunks.len());
    assert_data_chunk(&DataChunk::first(0), &chunks[0]);
    assert_data_chunk(&DataChunk::new(0, "bar"), &chunks[1]);
    assert!(chunks[2].as_any().is::<ErrorChunk>());
    assert_eq!(3, chunks[2].get_offset());
    assert_eq!(Some(PhpString::from("bar ccc")), chunks[2].get_error());
}

/// The first request of the tests where the body fails after `foo`.
fn assert_failed_content(client: &MockHttpClient, error_class: &str) {
    let error = client
        .request("GET", b"https://symfony.com", empty())
        .unwrap()
        .get_content(true)
        .unwrap_err();
    assert!(error.is_a(TRANSPORT_EXCEPTION), "{error}");
    let previous = error.previous().expect("a previous exception");
    assert_eq!(error_class, previous.class());
    assert_eq!("foo ccc", previous.message().to_string());
    assert_eq!("foo ccc", error.message().to_string());
}

#[test]
fn testThrowExceptionInBodyGenerator() {
    let mock_http_client = MockHttpClient::with_factory(ResponseFactory::sequence([
        FactoryItem::from(MockResponse::new(
            MockBody::iter([Ok(b"foo".to_vec()), Err(Exception::transport("foo ccc"))].into_iter()),
            empty(),
        )),
        FactoryItem::from(MockResponse::new(
            MockBody::iter(
                [
                    Ok(b"bar".to_vec()),
                    Err(Exception::other("RuntimeException", "bar ccc")),
                ]
                .into_iter(),
            ),
            empty(),
        )),
    ]));

    assert_failed_content(&mock_http_client, TRANSPORT_EXCEPTION);
    assert_failed_stream(&mock_http_client, "RuntimeException");
}

#[test]
fn testMergeDefaultOptions() {
    let mock_http_client = MockHttpClient::new(ResponseFactory::None, Some("https://example.com"));

    let error = mock_http_client
        .request("GET", b"/foo", assoc([("base_uri", Value::Null)]))
        .unwrap_err();
    assert!(
        error.is_a("Symfony\\Component\\HttpClient\\Exception\\InvalidArgumentException"),
        "{error}"
    );
    assert!(
        error
            .message()
            .to_string()
            .contains("Invalid URL: scheme is missing"),
        "{error}"
    );
}

#[test]
fn testExceptionDirectlyInBody() {
    let mock_http_client = MockHttpClient::with_factory(ResponseFactory::sequence([
        FactoryItem::from(MockResponse::new(
            MockBody::iter(
                [
                    Ok(b"foo".to_vec()),
                    Err(Exception::other("RuntimeException", "foo ccc")),
                ]
                .into_iter(),
            ),
            empty(),
        )),
        FactoryItem::from(MockResponse::new(
            MockBody::iter([Ok(b"bar".to_vec()), Err(Exception::transport("bar ccc"))].into_iter()),
            empty(),
        )),
    ]));

    assert_failed_content(&mock_http_client, "RuntimeException");
    assert_failed_stream(&mock_http_client, TRANSPORT_EXCEPTION);
}

#[test]
fn testChangeResponseFactory() {
    // getHttpClient('testChangeResponseFactory'): one JSON response.
    let client = MockHttpClient::with_factory(ResponseFactory::response(MockResponse::new(
        "{}",
        assoc([(
            "response_headers",
            Value::Array(list([
                s("Host: localhost:8057"),
                s("Content-Type: application/json"),
            ])),
        )]),
    )));
    let expected_body = r#"{"foo": "bar"}"#;
    client.set_response_factory(ResponseFactory::response(mock(expected_body)));

    let response = client
        .request("GET", b"http://localhost:8057", empty())
        .unwrap();

    assert_eq!(
        expected_body,
        response.get_content(true).unwrap().to_string()
    );
}

/// `new class { public function __toString(): string { return 'bar'; } }`.
#[derive(Debug)]
struct Stringable;

impl PhpObject for Stringable {
    fn class(&self) -> &'static str {
        "class@anonymous"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from("bar"))
    }

    fn is_stringable(&self) -> bool {
        true
    }
}

#[test]
fn testStringableBodyParam() {
    let client = MockHttpClient::with_factory(ResponseFactory::None);

    let param = Value::new_object(Stringable);

    let response = client
        .request_mock(
            "GET",
            b"https://example.com",
            assoc([("body", Value::Array(assoc([("foo", param)])))]),
        )
        .unwrap();

    assert_eq!(s("foo=bar"), *at(&response.get_request_options(), "body"));
}

#[test]
fn testResetsRequestCount() {
    let client =
        MockHttpClient::with_factory(ResponseFactory::sequence([FactoryItem::from(mock(""))]));
    assert_eq!(0, client.get_requests_count());

    client
        .request("POST", b"/url", assoc([("body", s("payload"))]))
        .unwrap();

    assert_eq!(1, client.get_requests_count());
    client.reset();
    assert_eq!(0, client.get_requests_count());
}

#[test]
fn testCancelingMockResponseExecutesOnProgressWithUpdatedInfo() {
    let client = MockHttpClient::with_factory(ResponseFactory::response(MockResponse::new(
        MockBody::pieces(["foo", "bar", "ccc"]),
        empty(),
    )));
    let canceled = Arc::new(AtomicBool::new(false));
    let on_progress = {
        let canceled = Arc::clone(&canceled);
        Callback::object(move |arguments| {
            if let Some(Value::Array(info)) = arguments.get(2) {
                canceled.store(
                    matches!(at(info, "canceled"), Value::Bool(true)),
                    Ordering::SeqCst,
                );
            }
            Ok(Value::Null)
        })
    };
    let response = client
        .request(
            "GET",
            b"https://example.com",
            assoc([("on_progress", on_progress)]),
        )
        .unwrap();

    for item in client.stream(vec![response], None) {
        let (response, chunk) = item.unwrap();
        if chunk.get_content().unwrap().as_bytes() == b"bar" {
            response.cancel();

            break;
        }
    }

    assert!(canceled.load(Ordering::SeqCst));
}

#[test]
fn testEmptyResponseFactory() {
    let client = MockHttpClient::with_factory(ResponseFactory::sequence([]));
    let error = client
        .request("GET", b"https://example.com", empty())
        .unwrap_err();

    assert_transport_error(
        &error,
        "The response factory iterator passed to MockHttpClient is empty.",
    );
}

#[test]
fn testMoreRequestsThanResponseFactoryResponses() {
    let client =
        MockHttpClient::with_factory(ResponseFactory::sequence([FactoryItem::from(mock(""))]));
    client
        .request("GET", b"https://example.com", empty())
        .unwrap();
    let error = client
        .request("GET", b"https://example.com", empty())
        .unwrap_err();

    assert_transport_error(
        &error,
        "No more response left in the response factory iterator passed to MockHttpClient: the number of requests exceeds the number of responses.",
    );
}

#[test]
fn testMockStartTimeInfo() {
    let client = MockHttpClient::with_factory(ResponseFactory::response(MockResponse::new(
        "foobarccc",
        assoc([("start_time", Value::Float(1_701_187_598.313_123))]),
    )));

    let response = client
        .request("GET", b"https://example.com", empty())
        .unwrap();
    assert_eq!(
        Value::Float(1_701_187_598.313_123),
        response.get_info(Some("start_time"))
    );
}

// The tests `MockHttpClientTest` inherits from `HttpClientTestCase`, with
// the clients of its `getHttpClient()`.

/// The client of `getHttpClient()`: a `MockHttpClient`, or the stub of
/// `testInformationalResponseStream()`.
pub enum MockClient {
    Mock(MockHttpClient),
    Stub(StubClient),
}

impl HttpClientInterface for MockClient {
    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response, Exception> {
        match self {
            Self::Mock(client) => client.request(method, url, options),
            Self::Stub(client) => client.request(method, url, options),
        }
    }

    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        match self {
            Self::Mock(client) => client.stream(responses, timeout),
            Self::Stub(client) => client.stream(responses, timeout),
        }
    }

    fn with_options(&self, options: PhpArray) -> Result<Self, Exception> {
        Ok(match self {
            Self::Mock(client) => Self::Mock(client.with_options(options)?),
            Self::Stub(client) => Self::Stub(client.with_options(options)?),
        })
    }

    fn reset(&self) {
        match self {
            Self::Mock(client) => client.reset(),
            Self::Stub(client) => client.reset(),
        }
    }
}

/// `$this->createStub(HttpClientInterface::class)` with `request()` giving
/// one response and `stream()` one stream.
pub struct StubClient {
    response: Response,
    stream: Mutex<Option<ResponseStream>>,
}

impl HttpClientInterface for StubClient {
    fn request(
        &self,
        _method: &str,
        _url: &[u8],
        _options: PhpArray,
    ) -> Result<Response, Exception> {
        Ok(Arc::clone(&self.response))
    }

    fn stream(&self, _responses: Vec<Response>, _timeout: Option<f64>) -> ResponseStream {
        self.stream
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
            .unwrap_or_else(|| Box::new(std::iter::empty()))
    }

    fn with_options(&self, _options: PhpArray) -> Result<Self, Exception> {
        unreachable!("the stub's withOptions() is not called")
    }
}

/// `$this->createStub(ChunkInterface::class)`: PHPUnit's default answers,
/// and the ones the test sets.
#[derive(Debug, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one answer per stubbed method, as PHPUnit's stub has"
)]
struct StubChunk {
    informational_status: Option<(i64, PhpArray)>,
    first: bool,
    last: bool,
    content: &'static str,
}

impl ChunkInterface for StubChunk {
    fn is_timeout(&self) -> Result<bool, Exception> {
        Ok(false)
    }

    fn is_first(&self) -> Result<bool, Exception> {
        Ok(self.first)
    }

    fn is_last(&self) -> Result<bool, Exception> {
        Ok(self.last)
    }

    fn get_informational_status(&self) -> Result<Option<(i64, PhpArray)>, Exception> {
        Ok(self.informational_status.clone())
    }

    fn get_content(&self) -> Result<PhpString, Exception> {
        Ok(PhpString::from(self.content))
    }

    fn get_offset(&self) -> i64 {
        0
    }

    fn get_error(&self) -> Option<PhpString> {
        None
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

const JSON_BODY: &str = r#"{
    "SERVER_PROTOCOL": "HTTP/1.1",
    "SERVER_NAME": "127.0.0.1",
    "REQUEST_URI": "/",
    "REQUEST_METHOD": "GET",
    "HTTP_ACCEPT": "*/*",
    "HTTP_FOO": "baR",
    "HTTP_HOST": "localhost:8057"
}"#;

fn headers_info(headers: &[&str]) -> PhpArray {
    assoc([(
        "response_headers",
        Value::Array(PhpArray::list(headers.iter().map(|&h| s(h)))),
    )])
}

/// The stub client of `testInformationalResponseStream`.
fn informational_stub() -> MockClient {
    let response: Response = MockResponse::new(
        "Here the body",
        headers_info(&[
            "HTTP/1.1 103 ",
            "Link: </style.css>; rel=preload; as=style",
            "HTTP/1.1 200 ",
            "Date: foo",
            "Content-Length: 13",
        ]),
    );
    let link = assoc([(
        "link",
        Value::Array(list([
            s("</style.css>; rel=preload; as=style"),
            s("</script.js>; rel=preload; as=script"),
        ])),
    )]);
    let chunks: Vec<Chunk> = vec![
        Arc::new(StubChunk {
            informational_status: Some((103, link)),
            ..StubChunk::default()
        }),
        Arc::new(StubChunk {
            first: true,
            ..StubChunk::default()
        }),
        Arc::new(StubChunk {
            content: "Here the body",
            ..StubChunk::default()
        }),
        Arc::new(StubChunk {
            last: true,
            ..StubChunk::default()
        }),
    ];
    let stream_response = Arc::clone(&response);
    let stream: ResponseStream = Box::new(
        chunks
            .into_iter()
            .map(move |chunk| Ok((Arc::clone(&stream_response), chunk))),
    );

    MockClient::Stub(StubClient {
        response,
        stream: Mutex::new(Some(stream)),
    })
}

/// `MockHttpClientTest::getHttpClient($testCase)`.
fn get_mock_http_client(test_case: &str) -> MockClient {
    let mut headers = vec!["Host: localhost:8057", "Content-Type: application/json"];
    let body = JSON_BODY;

    let responses: Vec<Arc<MockResponse>> = match test_case {
        "testGetRequest" => {
            headers.insert(0, "HTTP/1.1 200 OK");
            vec![
                MockResponse::new(body, headers_info(&headers)),
                MockResponse::new(
                    body,
                    headers_info(&[
                        "Host: localhost:8057",
                        "Content-Length: 1000",
                        "Content-Type: application/json",
                    ]),
                ),
            ]
        }
        "testDnsError" => {
            let mock_response = MockResponse::new("", assoc([("error", s("DNS error"))]));
            vec![Arc::clone(&mock_response), mock_response]
        }
        "testToStream"
        | "testBadRequestBody"
        | "testOnProgressCancel"
        | "testOnProgressError"
        | "testReentrantBufferCallback"
        | "testThrowingBufferCallback"
        | "testInfoOnCanceledResponse"
        | "testChangeResponseFactory" => {
            vec![MockResponse::new(body, headers_info(&headers))]
        }
        "testTimeoutOnAccess" => vec![MockResponse::new("", assoc([("error", s("Timeout"))]))],
        "testAcceptHeader" => vec![
            MockResponse::new(body, headers_info(&headers)),
            MockResponse::new(body.replace("*/*", "foo/bar"), headers_info(&headers)),
            MockResponse::new(
                body.replace("\"HTTP_ACCEPT\": \"*/*\",", ""),
                headers_info(&headers),
            ),
        ],
        "testResolve" => vec![
            MockResponse::new(body, headers_info(&headers)),
            MockResponse::new(body, headers_info(&headers)),
            MockResponse::new(MockBody::pieces([""]), headers_info(&headers)),
        ],
        "testTimeoutOnStream" | "testUncheckedTimeoutThrows" | "testTimeoutIsNotAFatalError" => {
            vec![MockResponse::new(
                MockBody::pieces(["<1>", "", "<2>"]),
                headers_info(&headers),
            )]
        }
        "testInformationalResponseStream" => return informational_stub(),
        "testNonBlockingStream" | "testSeekAsyncStream" => vec![MockResponse::new(
            MockBody::pieces(["<1>", "", "<2>"]),
            headers_info(&headers),
        )],
        "testMaxDuration" => vec![MockResponse::new(
            "",
            assoc([("error", s("Max duration was reached."))]),
        )],
        "testMaxConnectDurationInfo" => vec![MockResponse::new("", PhpArray::new())],
        _ => return MockClient::Mock(forwarding_client(test_case)),
    };

    MockClient::Mock(MockHttpClient::with_factory(ResponseFactory::sequence(
        responses.into_iter().map(FactoryItem::from),
    )))
}

/// The default of `getHttpClient()`: each request completed by a
/// `NativeHttpClient`, then given as a `MockResponse`.
fn forwarding_client(test_case: &str) -> MockHttpClient {
    let client = NativeHttpClient::default_client();
    let test_case = test_case.to_owned();

    MockHttpClient::with_factory(ResponseFactory::callback(move |method, url, options| {
        // force the request to be completed so that we don't test side effects of the transport
        let completed = client
            .request(
                method,
                url,
                union(&assoc([("buffer", Value::Bool(false))]), options),
            )
            .and_then(|response| {
                let content = response.get_content(false)?;
                let info = match response.get_info(None) {
                    Value::Array(info) => info,
                    _ => PhpArray::new(),
                };

                Ok(MockResponse::new(content.as_bytes().to_vec(), info))
            });

        match completed {
            Ok(response) => Ok(Returned::from(response)),
            Err(e) if test_case.starts_with("testNoPrivateNetwork") => Err(e),
            Err(e) => panic!("{}", e.message()),
        }
    }))
}

/// `$a + $b` for arrays.
fn union(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut out = a.clone();
    for (k, v) in b.iter() {
        if out.get(k).is_none() {
            out.insert(k.clone(), v.clone());
        }
    }
    out
}

struct Mock;

impl Harness for Mock {
    type Client = MockClient;

    fn get_http_client(test_case: &str) -> MockClient {
        get_mock_http_client(test_case)
    }

    fn destruct(response: Response) -> Result<(), Exception> {
        let response: Arc<MockResponse> = response
            .into_any()
            .downcast()
            .unwrap_or_else(|_| panic!("a MockResponse"));
        response.destruct()
    }

    fn reset(client: &MockClient) {
        client.reset();
    }

    fn client_state(_client: &MockClient) -> (usize, usize) {
        unreachable!("upstream skips testHandleIsRemovedOnException for this client")
    }
}

#[test]
fn testBufferClosureReceivesLowercasedHeadersAndCanReturnAStream() {
    let sink = php_temp("", 0);
    let headers: Arc<Mutex<Value>> = Arc::default();
    let client = MockHttpClient::with_factory(ResponseFactory::response(MockResponse::new(
        "Hello",
        php_array!["response_headers" => php_array!["Content-Type: text/plain", "X-Foo: BaR"]],
    )));

    let buffer = {
        let (sink, headers) = (sink.clone(), Arc::clone(&headers));
        Callback::object(move |arguments| {
            *headers.lock().unwrap() = arguments[0].clone();

            Ok(Value::Resource(sink.clone()))
        })
    };
    let response = client
        .request("GET", b"http://example.com", php_array!["buffer" => buffer])
        .unwrap();

    assert_eq!("Hello", response.get_content(true).unwrap().to_string());
    let expected = php_array![
        "content-type" => php_array!["text/plain"],
        "x-foo" => php_array!["BaR"],
    ];
    assert!(Value::Array(expected).identical(&headers.lock().unwrap()));

    stream::rewind(&sink).unwrap();
    let sink = stream::stream_get_contents(&sink, None, -1).unwrap();
    assert_eq!("Hello", sink.unwrap().to_string());
}

#[test]
fn testIPv6Resolve() {
    let _guard = set_up();
    case::testIPv6Resolve::<Mock>();
}

#[test]
fn testInformationalResponseStream() {
    let _guard = set_up();
    case::testInformationalResponseStream::<Mock>();
}

#[test]
fn testRedirects() {
    let _guard = set_up();
    case::testRedirects::<Mock>(case::redirect_headers(false));
    case::testRedirects::<Mock>(case::redirect_headers(true));
}

#[test]
fn testGetRequest() {
    let _guard = set_up();
    case::testGetRequest::<Mock>();
}

#[test]
fn testHeadRequest() {
    let _guard = set_up();
    case::testHeadRequest::<Mock>();
}

#[test]
fn testNonBufferedGetRequest() {
    let _guard = set_up();
    case::testNonBufferedGetRequest::<Mock>();
}

#[test]
fn testBufferSink() {
    let _guard = set_up();
    case::testBufferSink::<Mock>();
}

#[test]
fn testConditionalBuffering() {
    let _guard = set_up();
    case::testConditionalBuffering::<Mock>();
}

#[test]
fn testReentrantBufferCallback() {
    let _guard = set_up();
    case::testReentrantBufferCallback::<Mock>();
}

#[test]
fn testThrowingBufferCallback() {
    let _guard = set_up();
    case::testThrowingBufferCallback::<Mock>();
}

#[test]
fn testHttpVersion() {
    let _guard = set_up();
    case::testHttpVersion::<Mock>();
}

#[test]
fn testClientError() {
    let _guard = set_up();
    case::testClientError::<Mock>();
}

#[test]
fn testIgnoreErrors() {
    let _guard = set_up();
    case::testIgnoreErrors::<Mock>();
}

#[test]
fn testDnsError() {
    let _guard = set_up();
    case::testDnsError::<Mock>();
}

#[test]
fn testInlineAuth() {
    let _guard = set_up();
    case::testInlineAuth::<Mock>();
}

#[test]
fn testBadRequestBody() {
    let _guard = set_up();
    case::testBadRequestBody::<Mock>();
}

#[test]
fn test304() {
    let _guard = set_up();
    case::test304::<Mock>();
}

#[test]
fn testInvalidRedirect() {
    let _guard = set_up();
    case::testInvalidRedirect::<Mock>();
}

#[test]
fn testRelativeRedirects() {
    let _guard = set_up();
    case::testRelativeRedirects::<Mock>();
}

#[test]
fn testRedirect307() {
    let _guard = set_up();
    case::testRedirect307::<Mock>();
}

#[test]
fn testMaxRedirects() {
    let _guard = set_up();
    case::testMaxRedirects::<Mock>();
}

#[test]
fn testStream() {
    let _guard = set_up();
    case::testStream::<Mock>();
}

#[test]
fn testAddToStream() {
    let _guard = set_up();
    case::testAddToStream::<Mock>();
}

#[test]
fn testOnProgress() {
    let _guard = set_up();
    case::testOnProgress::<Mock>();
}

#[test]
fn testPostJson() {
    let _guard = set_up();
    case::testPostJson::<Mock>();
}

#[test]
fn testPostArray() {
    let _guard = set_up();
    case::testPostArray::<Mock>();
}

#[test]
fn testPostResource() {
    let _guard = set_up();
    case::testPostResource::<Mock>();
}

#[test]
fn testPostCallback() {
    let _guard = set_up();
    case::testPostCallback::<Mock>();
}

#[test]
fn testCancel() {
    let _guard = set_up();
    case::testCancel::<Mock>();
}

#[test]
fn testInfoOnCanceledResponse() {
    let _guard = set_up();
    case::testInfoOnCanceledResponse::<Mock>();
}

#[test]
fn testCancelInStream() {
    let _guard = set_up();
    case::testCancelInStream::<Mock>();
}

#[test]
fn testOnProgressCancel() {
    let _guard = set_up();
    case::testOnProgressCancel::<Mock>();
}

#[test]
fn testOnProgressError() {
    let _guard = set_up();
    case::testOnProgressError::<Mock>();
}

#[test]
fn testResolve() {
    let _guard = set_up();
    case::testResolve::<Mock>();
}

#[test]
fn testIdnResolve() {
    let _guard = set_up();
    case::testIdnResolve::<Mock>();
}

#[test]
fn testNotATimeout() {
    let _guard = set_up();
    case::testNotATimeout::<Mock>();
}

#[test]
fn testTimeoutOnAccess() {
    let _guard = set_up();
    case::testTimeoutOnAccess::<Mock>();
}

#[test]
fn testTimeoutIsNotAFatalError() {
    let _guard = set_up();
    case::testTimeoutIsNotAFatalError::<Mock>();
}

#[test]
fn testTimeoutOnStream() {
    let _guard = set_up();
    case::testTimeoutOnStream::<Mock>();
}

#[test]
fn testUncheckedTimeoutThrows() {
    let _guard = set_up();
    case::testUncheckedTimeoutThrows::<Mock>();
}

#[test]
fn testGetContentAfterDestruct() {
    let _guard = set_up();
    case::testGetContentAfterDestruct::<Mock>();
}

#[test]
fn testGetEncodedContentAfterDestruct() {
    let _guard = set_up();
    case::testGetEncodedContentAfterDestruct::<Mock>();
}

#[test]
fn testProxy() {
    let _guard = set_up();
    case::testProxy::<Mock>();
}

#[test]
fn testNoProxy() {
    let _guard = set_up();
    case::testNoProxy::<Mock>();
}

#[test]
fn testAutoEncodingRequest() {
    let _guard = set_up();
    case::testAutoEncodingRequest::<Mock>();
}

#[test]
fn testBaseUri() {
    let _guard = set_up();
    case::testBaseUri::<Mock>();
}

#[test]
fn testQuery() {
    let _guard = set_up();
    case::testQuery::<Mock>();
}

#[test]
fn testInformationalResponse() {
    let _guard = set_up();
    case::testInformationalResponse::<Mock>();
}

#[test]
fn testUserlandEncodingRequest() {
    let _guard = set_up();
    case::testUserlandEncodingRequest::<Mock>();
}

#[test]
fn testMaxDuration() {
    let _guard = set_up();
    case::testMaxDuration::<Mock>();
}

#[test]
fn testMaxConnectDurationInfo() {
    let _guard = set_up();
    case::testMaxConnectDurationInfo::<Mock>();
}

#[test]
fn testWithOptions() {
    let _guard = set_up();
    case::testWithOptions::<Mock>();
}

#[test]
fn testBindToPort() {
    let _guard = set_up();
    case::testBindToPort::<Mock>();
}

#[test]
fn testBindToPortV6() {
    let _guard = set_up();
    case::testBindToPortV6::<Mock>();
}

#[test]
fn testAcceptHeader() {
    let _guard = set_up();
    own::testAcceptHeader::<Mock>();
}

#[test]
fn testStreamYieldsAllResponses() {
    let _guard = set_up();
    own::testStreamYieldsAllResponses::<Mock>();
}

#[test]
fn testDebugInfoOnDestruct() {
    let _guard = set_up();
    own::testDebugInfoOnDestruct::<Mock>();
}

#[test]
fn testDropContentRelatedHeadersWhenFollowingRequestIsUsingGet() {
    let _guard = set_up();
    own::testDropContentRelatedHeadersWhenFollowingRequestIsUsingGet::<Mock>();
}

#[test]
fn testNegativeTimeout() {
    let _guard = set_up();
    own::testNegativeTimeout::<Mock>();
}

#[test]
fn testRedirectAfterPost() {
    let _guard = set_up();
    own::testRedirectAfterPost::<Mock>();
}

#[test]
fn testEmptyPut() {
    let _guard = set_up();
    own::testEmptyPut::<Mock>();
}

#[test]
fn testNullBody() {
    let _guard = set_up();
    own::testNullBody::<Mock>();
}

#[test]
fn testMisspelledScheme() {
    let _guard = set_up();
    own::testMisspelledScheme::<Mock>();
}

#[test]
fn testNoPrivateNetwork() {
    let _guard = set_up();
    own::testNoPrivateNetwork::<Mock>();
}

#[test]
fn testNoPrivateNetworkWithResolve() {
    let _guard = set_up();
    own::testNoPrivateNetworkWithResolve::<Mock>();
}

#[test]
fn testNoPrivateNetworkWithResolveAndRedirect() {
    let _guard = set_up();
    own::testNoPrivateNetworkWithResolveAndRedirect::<Mock>();
}

#[test]
fn testNoPrivateNetwork304() {
    let _guard = set_up();
    own::testNoPrivateNetwork304::<Mock>();
}

#[test]
fn testNoPrivateNetwork302() {
    let _guard = set_up();
    own::testNoPrivateNetwork302::<Mock>();
}

#[test]
fn testNoPrivateNetworkStream() {
    let _guard = set_up();
    own::testNoPrivateNetworkStream::<Mock>();
}

#[test]
fn testNoRedirectWithInvalidLocation() {
    let _guard = set_up();
    own::testNoRedirectWithInvalidLocation::<Mock>();
}

#[test]
fn testDefaultContentType() {
    let _guard = set_up();
    own::testDefaultContentType::<Mock>();
}

#[test]
fn testHeadRequestWithClosureBody() {
    let _guard = set_up();
    own::testHeadRequestWithClosureBody::<Mock>();
}

#[test]
fn testResponseCanBeProcessedAfterClientReset() {
    let _guard = set_up();
    own::testResponseCanBeProcessedAfterClientReset::<Mock>();
}

#[test]
fn testQueryPairs() {
    let _guard = set_up();
    own::testQueryPairs::<Mock>();
}

#[test]
fn testTrailersAreExposedOnceTheResponseIsComplete() {
    let _guard = set_up();
    own::testTrailersAreExposedOnceTheResponseIsComplete::<Mock>();
}

#[test]
fn testTrailersAreEmptyWhenTheServerSentNone() {
    let _guard = set_up();
    own::testTrailersAreEmptyWhenTheServerSentNone::<Mock>();
}

#[test]
fn testTrailersAreEmptyWhenNoContentIsExpected() {
    let _guard = set_up();
    own::testTrailersAreEmptyWhenNoContentIsExpected::<Mock>();
}

#[test]
fn testTrailersOfAnErrorResponse() {
    let _guard = set_up();
    own::testTrailersOfAnErrorResponse::<Mock>();
}

#[test]
fn testTrailersOfARedirectAreNotKept() {
    let _guard = set_up();
    own::testTrailersOfARedirectAreNotKept::<Mock>();
}

#[test]
fn testRedirectFromHttpsToHttpIsNotFollowed() {
    let _guard = set_up();
    own::testRedirectFromHttpsToHttpIsNotFollowed::<Mock>();
}

#[test]
fn testWithOptionsKeepsTheQueryPairsOfPreviousCalls() {
    let _guard = set_up();
    own::testWithOptionsKeepsTheQueryPairsOfPreviousCalls::<Mock>();
}

#[test]
fn testRedirectToADifferentSchemeDropsCredentials() {
    let _guard = set_up();
    own::testRedirectToADifferentSchemeDropsCredentials::<Mock>();
}

#[test]
fn testRedirectWithAuth() {
    let _guard = set_up();
    for (_, url, redirect_with_auth) in own::REDIRECT_WITH_AUTH_TESTS {
        own::testRedirectWithAuth::<Mock>(url, redirect_with_auth);
    }
}

#[test]
fn testRedirectWithHostHeader() {
    let _guard = set_up();
    for (_, url, redirect_with_auth, expected_host) in own::REDIRECT_WITH_HOST_HEADER_TESTS {
        own::testRedirectWithHostHeader::<Mock>(url, redirect_with_auth, expected_host);
    }
}

#[test]
fn testPostToGetRedirect() {
    let _guard = set_up();
    for status in [301, 302, 303] {
        own::testPostToGetRedirect::<Mock>(status);
    }
}

#[test]
fn testToStream() {
    let _guard = set_up();
    own::testToStream::<Mock>();
}

#[test]
fn testStreamCopyToStream() {
    let _guard = set_up();
    own::testStreamCopyToStream::<Mock>();
}

#[test]
fn testToStream404() {
    let _guard = set_up();
    own::testToStream404::<Mock>();
}

#[test]
fn testNonBlockingStream() {
    let _guard = set_up();
    own::testNonBlockingStream::<Mock>();
}

#[test]
fn testSeekAsyncStream() {
    let _guard = set_up();
    own::testSeekAsyncStream::<Mock>();
}

#[test]
fn testResponseStreamRewind() {
    let _guard = set_up();
    own::testResponseStreamRewind::<Mock>();
}

#[test]
fn testStreamWrapperStreamRewind() {
    let _guard = set_up();
    own::testStreamWrapperStreamRewind::<Mock>();
}

#[test]
fn testStreamWrapperWithClientStreamRewind() {
    let _guard = set_up();
    own::testStreamWrapperWithClientStreamRewind::<Mock>();
}

#[test]
fn testGetContentThrowsWhenCanceledBeforeTheHeaders() {
    let _guard = set_up();
    own::testGetContentThrowsWhenCanceledBeforeTheHeaders::<Mock>();
}

#[test]
fn testCancelingAResponseWhileStreamingKeepsStreamingTheOthers() {
    let _guard = set_up();
    own::testCancelingAResponseWhileStreamingKeepsStreamingTheOthers::<Mock>();
}

#[test]
fn testPipeBody() {
    let _guard = set_up();
    own::testPipeBody::<Mock>();
}

#[test]
fn testNoPrivateNetworkWithUserinfoAndRedirect() {
    let _guard = set_up();
    own::testNoPrivateNetworkWithUserinfoAndRedirect::<Mock>();
}

#[test]
fn testUserinfoFollowsRedirectsToTheSameOriginOnly() {
    let _guard = set_up();
    own::testUserinfoFollowsRedirectsToTheSameOriginOnly::<Mock>();
}

#[test]
fn testProxyDoesNotReceiveTheFragment() {
    let _guard = set_up();
    own::testProxyDoesNotReceiveTheFragment::<Mock>();
}

#[test]
fn testRedirectToTheFirstLocation() {
    let _guard = set_up();
    own::testRedirectToTheFirstLocation::<Mock>();
}

#[test]
fn testWithOptionsKeepsTheQueryOfPreviousCalls() {
    let _guard = set_up();
    own::testWithOptionsKeepsTheQueryOfPreviousCalls::<Mock>();
}

#[test]
fn testDestructingATracedResponseKeepsTheResolveOptionOfPendingRequests() {
    let _guard = set_up();
    own::testDestructingATracedResponseKeepsTheResolveOptionOfPendingRequests::<Mock>();
}

#[test]
fn testUserinfoIsNotReported() {
    let _guard = set_up();
    let client = Mock::get_http_client("testUserinfoIsNotReported");
    own::testUserinfoIsNotReported::<Mock>(&client, &TestLogger::default());
}

#[test]
fn testWithOptionsKeepsAllValuesOfHeaders() {
    let headers =
        |name: &str, value: Value| assoc([("headers", Value::Array(assoc([(name, value)])))]);
    let client = MockHttpClient::with_factory(ResponseFactory::None)
        .with_options(headers("X-Foo", Value::Array(list([s("a"), s("b")]))))
        .unwrap()
        .with_options(headers("X-Bar", s("c")))
        .unwrap();

    let options = client
        .request_mock("GET", b"https://example.com/", empty())
        .unwrap()
        .get_request_options();
    assert_eq!(
        vec!["X-Bar: c", "X-Foo: a", "X-Foo: b", "Accept: */*"],
        strings(at(&options, "headers"))
    );
}

#[test]
fn testNoPrivateNetworkLetsTheClientDropCredentialsOnRedirects() {
    let _guard = set_up();
    own::testNoPrivateNetworkLetsTheClientDropCredentialsOnRedirects::<Mock>();
}

#[test]
fn testNoPrivateNetworkSendsStreamBodiesAgainOnRedirects() {
    let _guard = set_up();
    own::testNoPrivateNetworkSendsStreamBodiesAgainOnRedirects::<Mock>();
}

#[test]
fn testNoPrivateNetworkBlocksRedirectsBeforeConnecting() {
    let _guard = set_up();
    own::testNoPrivateNetworkBlocksRedirectsBeforeConnecting::<Mock>();
}

#[test]
fn testNoPrivateNetworkChecksHostNamesBehindAProxy() {
    let _guard = set_up();
    own::testNoPrivateNetworkChecksHostNamesBehindAProxy::<Mock>();
}

#[test]
fn testBodyIsKeptWhenRedirectingNonPostRequests() {
    let _guard = set_up();
    own::testBodyIsKeptWhenRedirectingNonPostRequests::<Mock>();
}

#[test]
fn testPreConnectIsCalled() {
    let (calls, pre_connect) = own::pre_connect_calls();
    let client = MockHttpClient::with_factory(ResponseFactory::None);
    let options = || php_array!["extra" => php_array!["pre_connect" => pre_connect.clone()]];
    let mut resolved = options();
    resolved.insert(
        "resolve",
        Value::Array(php_array!["example.com" => "104.26.14.7"]),
    );

    case::request(&client, "GET", "https://104.26.14.6/foo", options());
    case::request(&client, "GET", "http://example.com:8080/", resolved);
    case::request(&client, "GET", "http://[2606:4700::6810:e06]/", options());

    own::assert_calls(
        &[
            php_array!["104.26.14.6", "104.26.14.6", 443, "https://104.26.14.6/foo"],
            php_array![
                "104.26.14.7",
                "example.com",
                8080,
                "http://example.com:8080/"
            ],
            php_array![
                "2606:4700::6810:e06",
                "[2606:4700::6810:e06]",
                80,
                "http://[2606:4700::6810:e06]/",
            ],
        ],
        &calls,
    );
}

#[test]
fn testPreConnectCanRefuseTheRequest() {
    let client = MockHttpClient::with_factory(ResponseFactory::callback(|_, _, _| {
        panic!("The response factory must not be called.")
    }));
    let pre_connect = case::closure(|_| Err(Exception::transport("Blocked.")));

    let options = php_array!["extra" => php_array!["pre_connect" => pre_connect]];
    let Err(error) = client.request("GET", b"https://104.26.14.6/", options) else {
        panic!("the request is refused");
    };
    assert_transport_error(&error, "Blocked.");
}
