//! Port of Symfony\Component\HttpClient\Tests\EventSourceHttpClientTest.php.
//!
//! PHPUnit's `createStub(HttpClientInterface::class)` is [`StubClient`]:
//! its `request()` runs the test's checks and its `stream()` gives the
//! test's stream once. `assertEquals()` on chunks is [`Expected`]: the
//! same class and the same properties.
//!
//! Upstream: symfony/http-client Tests/EventSourceHttpClientTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php_value::{Key, PhpArray, Value};
use symfony_http_client::chunk::{DataChunk, ErrorChunk, ServerSentEvent};
use symfony_http_client::{
    Chunk, EventSourceHttpClient, Exception, FactoryItem, HttpClientInterface, MockBody,
    MockHttpClient, MockResponse, Response, ResponseFactory, ResponseStream, Returned,
};

use crate::php::{assoc, list, s};

/// The checks of the stub's `request()` callback.
type RequestCheck = dyn Fn(&str, &[u8], &PhpArray) + Send + Sync;

/// `$this->createStub(HttpClientInterface::class)`.
struct StubClient {
    check: Box<RequestCheck>,
    response: Response,
    stream: Mutex<Option<ResponseStream>>,
}

impl HttpClientInterface for StubClient {
    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response, Exception> {
        (self.check)(method, url, &options);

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

/// An expected chunk.
#[derive(Debug)]
enum Expected {
    First,
    Event(&'static str),
    Data(&'static str),
    Last(i64),
}

#[track_caller]
fn assert_chunk(expected: &Expected, chunk: &Chunk) {
    let any = chunk.as_any();
    match expected {
        Expected::First => assert_eq!(Some(&DataChunk::first(0)), any.downcast_ref()),
        Expected::Event(content) => {
            assert_eq!(Some(&ServerSentEvent::new(*content)), any.downcast_ref());
        }
        Expected::Data(content) => {
            assert_eq!(Some(&DataChunk::new(-1, *content)), any.downcast_ref());
        }
        Expected::Last(offset) => {
            assert_eq!(Some(&DataChunk::last(*offset)), any.downcast_ref());
        }
    }
}

fn get(array: &PhpArray, name: &str) -> Value {
    array.get(&Key::from(name)).cloned().unwrap_or(Value::Null)
}

fn event_stream_headers() -> Value {
    Value::Array(list([
        s("Accept: text/event-stream"),
        s("Cache-Control: no-cache"),
    ]))
}

/// The stub's stream: a first chunk, an empty data chunk and a timeout.
fn stub_stream(response: &Response) -> ResponseStream {
    let chunks: Vec<Chunk> = vec![
        Arc::new(DataChunk::first(0)),
        Arc::new(DataChunk::new(0, "")),
        Arc::new(ErrorChunk::timeout(0, "timeout")),
    ];
    let response = Arc::clone(response);
    Box::new(
        chunks
            .into_iter()
            .map(move |chunk| Ok((Arc::clone(&response), chunk))),
    )
}

fn event_stream_info(method: &str, content_type: &str) -> PhpArray {
    assoc([
        ("canceled", Value::Bool(false)),
        ("http_method", s(method)),
        ("url", s("http://localhost:8080/events")),
        (
            "response_headers",
            Value::Array(list([s(format!("content-type: {content_type}"))])),
        ),
    ])
}

fn get_server_sent_events(sep: &str) {
    let first = "event: builderror\nid: 46\ndata: {\"foo\": \"bar\"}\n\nevent: reload\nid: 47\ndata: {}\n\n: this is a oneline comment\n\n: this is a\n: multiline comment\n\n: comments are ignored\nevent: reload\n";
    let second = ": anywhere\nid: 48\ndata: {}\n\ndata: test\ndata:test\nid: 49\nevent: testEvent\n\n\nid: 50\ndata: <tag>\ndata\ndata:   <foo />\ndata\ndata: </tag>\n\nid: 60\ndata";
    let pieces = [first.replace('\n', sep), second.replace('\n', sep)];
    let es = EventSourceHttpClient::new(
        MockHttpClient::with_factory(ResponseFactory::callback(move |_, _, options| {
            assert_eq!(event_stream_headers(), get(options, "headers"));

            Ok(Returned::from(MockResponse::new(
                MockBody::pieces(pieces.clone()),
                event_stream_info("GET", "text/event-stream"),
            )))
        })),
        10.0,
    );
    let res = es
        .connect(b"http://localhost:8080/events", PhpArray::new(), "GET")
        .unwrap();

    let replaced =
        |text: &str| -> &'static str { Box::leak(text.replace('\n', sep).into_boxed_str()) };
    let mut expected = vec![
        Expected::First,
        Expected::Event(replaced(
            "event: builderror\nid: 46\ndata: {\"foo\": \"bar\"}\n\n",
        )),
        Expected::Event(replaced("event: reload\nid: 47\ndata: {}\n\n")),
        Expected::Data(replaced(": this is a oneline comment\n\n")),
        Expected::Data(replaced(": this is a\n: multiline comment\n\n")),
        Expected::Event(replaced(
            ": comments are ignored\nevent: reload\n: anywhere\nid: 48\ndata: {}\n\n",
        )),
        Expected::Event(replaced(
            "data: test\ndata:test\nid: 49\nevent: testEvent\n\n\n",
        )),
        Expected::Event(replaced(
            "id: 50\ndata: <tag>\ndata\ndata:   <foo />\ndata\ndata: </tag>\n\n",
        )),
        Expected::Data(replaced("id: 60\ndata")),
        Expected::Last(if "\r\n" == sep { 355 } else { 322 }),
    ]
    .into_iter();
    for item in es.stream(vec![res], None) {
        let (_, chunk) = item.unwrap();
        assert_chunk(&expected.next().expect("no more chunks expected"), &chunk);
    }
    assert_eq!(0, expected.len());
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testGetServerSentEvents() {
    for sep in ["\n", "\r", "\r\n"] {
        get_server_sent_events(sep);
    }
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testPostServerSentEvents() {
    let response: Response = MockResponse::new("", event_stream_info("POST", "text/event-stream"));
    let response_stream = stub_stream(&response);

    let http_client = StubClient {
        check: Box::new(|method, url, options| {
            assert_eq!("POST", method);
            assert_eq!(b"http://localhost:8080/events", url);
            assert_eq!(event_stream_headers(), get(options, "headers"));
            assert_eq!(s("mybody"), get(options, "body"));
        }),
        response,
        stream: Mutex::new(Some(response_stream)),
    };

    let es = EventSourceHttpClient::new(http_client, 10.0);
    es.connect(
        b"http://localhost:8080/events",
        assoc([("body", s("mybody"))]),
        "POST",
    )
    .unwrap();
}

/// `contentTypeProvider()`: the content type, and the message of the
/// expected `EventSourceException`.
const CONTENT_TYPES: [(&str, Option<&str>); 9] = [
    ("text/event-stream", None),
    ("text/event-stream;charset=utf-8", None),
    ("text/event-stream;charset=UTF-8", None),
    ("Text/EVENT-STREAM;Charset=\"utf-8\"", None),
    ("text/event-stream; charset=\"utf-8\"", None),
    ("text/event-stream; charset=iso-8859-15", None),
    (
        "text/html",
        Some(
            "Response content-type is \"text/html\" while \"text/event-stream\" was expected for \"http://localhost:8080/events\".",
        ),
    ),
    (
        "text/html; charset=\"utf-8\"",
        Some(
            "Response content-type is \"text/html; charset=\"utf-8\"\" while \"text/event-stream\" was expected for \"http://localhost:8080/events\".",
        ),
    ),
    (
        "text/event-streambla",
        Some(
            "Response content-type is \"text/event-streambla\" while \"text/event-stream\" was expected for \"http://localhost:8080/events\".",
        ),
    ),
];

fn content_type(content_type: &str, expected: Option<&str>) {
    let response: Response = MockResponse::new("", event_stream_info("GET", content_type));
    let response_stream = stub_stream(&response);

    let http_client = StubClient {
        check: Box::new(|method, url, options| {
            assert_eq!("GET", method);
            assert_eq!(b"http://localhost:8080/events", url);
            assert_eq!(event_stream_headers(), get(options, "headers"));
        }),
        response,
        stream: Mutex::new(Some(response_stream)),
    };

    let es = EventSourceHttpClient::new(http_client, 10.0);
    let res = es
        .connect(b"http://localhost:8080/events", PhpArray::new(), "GET")
        .unwrap();

    // The foreach: an error from the stream or from a chunk is thrown.
    let thrown = es.stream(vec![res], None).find_map(|item| {
        let stop = item.and_then(|(_, chunk)| {
            if chunk.is_timeout()? {
                return Ok(false);
            }

            chunk.is_last()
        });
        match stop {
            Ok(true) => Some(None),
            Ok(false) => None,
            Err(e) => Some(Some(e)),
        }
    });
    if let Some(Some(e)) = thrown {
        let message = expected.unwrap_or_else(|| panic!("{content_type}: {e:?}"));
        assert_eq!(message.as_bytes(), e.message().as_bytes());

        return;
    }
    assert!(
        expected.is_none(),
        "{content_type}: the exception was not thrown"
    );
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testContentType() {
    for (content_type_header, expected) in CONTENT_TYPES {
        content_type(content_type_header, expected);
    }
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testFirstChunkIsYieldedAfterTimeout() {
    let es = EventSourceHttpClient::new(
        MockHttpClient::with_factory(ResponseFactory::sequence([
            // Throws TransportException before any chunks are sent, emulating a stream timeout
            FactoryItem::from(MockResponse::new(
                "",
                assoc([
                    (
                        "response_headers",
                        Value::Array(list([s("content-type: text/event-stream")])),
                    ),
                    ("error", s("timeout")),
                ]),
            )),
            FactoryItem::from(MockResponse::new(
                "data: hello\n\n",
                assoc([(
                    "response_headers",
                    Value::Array(list([s("content-type: text/event-stream")])),
                )]),
            )),
        ])),
        0.0,
    );

    let res = es
        .connect(b"http://localhost:8080/events", PhpArray::new(), "GET")
        .unwrap();

    let mut expected = [
        Expected::First,
        Expected::Event("data: hello\n\n"),
        Expected::Last(13),
    ]
    .into_iter();

    for item in es.stream(vec![res], None) {
        let (_, chunk) = item.unwrap();
        assert_chunk(&expected.next().expect("no more chunks expected"), &chunk);
    }

    assert_eq!(0, expected.len());
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testFirstChunkIsNotYieldedAgainAfterReconnect() {
    let event_stream = || {
        assoc([(
            "response_headers",
            Value::Array(list([s("content-type: text/event-stream")])),
        )])
    };
    let es = EventSourceHttpClient::new(
        MockHttpClient::with_factory(ResponseFactory::sequence([
            FactoryItem::from(MockResponse::new(
                MockBody::iter(
                    [
                        Ok(b"id: 1\nevent: message\ndata: hello\n\n".to_vec()),
                        Err(Exception::transport("Connection dropped")),
                    ]
                    .into_iter(),
                ),
                event_stream(),
            )),
            FactoryItem::from(MockResponse::new(
                "id: 2\nevent: message\ndata: world\n\n",
                event_stream(),
            )),
        ])),
        0.0,
    );

    let res = es
        .connect(b"http://localhost:8080/events", PhpArray::new(), "GET")
        .unwrap();

    let mut events = Vec::new();
    for item in es.stream(vec![res], None) {
        let (_, chunk) = item.unwrap();
        if chunk.is_timeout().unwrap() {
            continue;
        }

        if chunk.is_last().unwrap() {
            break;
        }

        if let Some(event) = chunk.as_any().downcast_ref::<ServerSentEvent>() {
            events.push((
                String::from_utf8_lossy(event.get_id()).into_owned(),
                String::from_utf8_lossy(event.get_data()).trim().to_owned(),
            ));
        }
    }

    assert_eq!(
        vec![
            ("1".to_owned(), "hello".to_owned()),
            ("2".to_owned(), "world".to_owned())
        ],
        events
    );
}
