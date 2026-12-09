//! The tests of MockHttpClientTest.php at symfony/http-client
//! f892301df77ac25613b19fc2450139c950d1368a that the class declares
//! itself. The tests it inherits from `HttpClientTestCase` need the test
//! server and come with the real transport; upstream skips
//! `testHttp2PushVulcain*`, `testUnixSocket` and
//! `testDoesNotThrowOnDestruct*` for this client (n/a in the parity
//! manifest).
//!
//! PHP generators and `\ArrayIterator` are Rust iterators here: a body
//! generator is [`MockBody::iter`], a throw in it or an exception object in
//! the body is an `Err` piece. A callable that returns a `\Generator`
//! returns an object of class `Generator`.
//!
//! Upstream: symfony/http-client Tests/MockHttpClientTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php_value::{Key, PhpArray, PhpObject, PhpString, Value};
use symfony_http_client::callback::Callback;
use symfony_http_client::chunk::{DataChunk, ErrorChunk};
use symfony_http_client::{
    Chunk, Exception, FactoryItem, HttpClientInterface, MockBody, MockHttpClient, MockResponse,
    ResponseFactory, Returned,
};

use crate::php::{assoc, at, list, s, strings};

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
