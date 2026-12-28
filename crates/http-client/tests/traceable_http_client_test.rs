//! Port of Symfony\Component\HttpClient\Tests\TraceableHttpClientTest.php.
//!
//! PHPUnit's `createStub(HttpClientInterface::class)` is [`RequestStub`]:
//! its `request()` runs the test's callback.
//!
//! Upstream: symfony/http-client Tests/TraceableHttpClientTest.php

use std::any::Any;
use std::fmt;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::stream::stream_get_contents;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_http_client::response::TraceableResponse;
use php2rs_rustfony_http_client::response::stream_wrapper::StreamWrapper;
use php2rs_rustfony_http_client::{
    CurlHttpClient, Exception, HttpClientInterface, MockBody, MockHttpClient, MockResponse,
    NativeHttpClient, Response, ResponseFactory, ResponseInterface, ResponseStream, Returned,
    ScopingHttpClient, TraceableHttpClient,
};
use symfony_stopwatch::{Section, Stopwatch, StopwatchEvent};

use crate::http_client_test_case::{closure, expect_exception, options, request, set_up};
use crate::php::{assoc, s};
use crate::shutdown_clients::client_forwards_the_shutdown_flag;

const CLIENT_EXCEPTION: &str = "Symfony\\Component\\HttpClient\\Exception\\ClientException";
const CLIENT_EXCEPTION_INTERFACE: &str =
    "Symfony\\Contracts\\HttpClient\\Exception\\ClientExceptionInterface";

type RequestFn = dyn Fn(&str, &[u8], PhpArray) -> Result<Response, Exception> + Send + Sync;

/// `$this->createStub(HttpClientInterface::class)` with a `request()`
/// callback.
struct RequestStub(Box<RequestFn>);

impl HttpClientInterface for RequestStub {
    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response, Exception> {
        (self.0)(method, url, options)
    }

    fn stream(&self, _responses: Vec<Response>, _timeout: Option<f64>) -> ResponseStream {
        Box::new(std::iter::empty())
    }

    fn with_options(&self, _options: PhpArray) -> Result<Self, Exception> {
        unreachable!("the stub's withOptions() is not called")
    }
}

fn mock_client() -> MockHttpClient {
    MockHttpClient::new(ResponseFactory::None, None)
}

fn native() -> NativeHttpClient {
    NativeHttpClient::new(PhpArray::new(), 6).expect("the client")
}

fn at(array: &PhpArray, key: &str) -> Value {
    array.get(&Key::from(key)).cloned().unwrap_or(Value::Null)
}

fn traced(client: &TraceableHttpClient<impl HttpClientInterface + 'static>, i: i64) -> PhpArray {
    match client.get_traced_requests().get(&Key::Int(i)) {
        Some(Value::Array(request)) => request.clone(),
        other => panic!("traced request {i} is {other:?}"),
    }
}

/// `$sw->getSections()['__root__']->getEvents()`, checked to hold one
/// event, and that event by its name.
fn only_root_event(stopwatch: &Stopwatch, name: &str) -> StopwatchEvent {
    let sections = stopwatch.get_sections();
    let root: &Section = sections
        .iter()
        .find_map(|(id, section)| (id == "__root__").then_some(section))
        .expect("the __root__ section");
    let events = root.get_events();
    assert_eq!(1, events.len());
    events
        .into_iter()
        .find_map(|(id, event)| (id == name).then_some(event))
        .unwrap_or_else(|| panic!("no event {name}"))
}

fn same(a: &Response, b: &Response) -> bool {
    std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b))
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testItTracesRequest() {
    let http_client = RequestStub(Box::new(|method, url, mut options| {
        assert_eq!("GET", method);
        assert_eq!(b"/foo/bar", url);
        options.remove(&Key::from("on_progress"));
        options.remove(&Key::from("extra"));
        assert_eq!(assoc([("options1", s("foo"))]), options);

        let response: Response = MockResponse::from_request(
            "GET",
            b"/foo/bar",
            assoc([("options1", s("foo"))]),
            MockResponse::new("hello", PhpArray::new()),
        )?;
        Ok(response)
    }));

    let sut = TraceableHttpClient::new(http_client, None, None);

    request(&sut, "GET", "/foo/bar", assoc([("options1", s("foo"))]))
        .get_content(true)
        .unwrap();

    assert_eq!(1, sut.get_traced_requests().len());
    assert_eq!(
        assoc([
            ("method", s("GET")),
            ("url", s("/foo/bar")),
            ("options", Value::Array(assoc([("options1", s("foo"))]))),
            ("info", Value::Array(PhpArray::new())),
            ("content", s("hello")),
        ]),
        traced(&sut, 0)
    );

    let extra = Value::Array(assoc([("trace_content", Value::Bool(false))]));
    request(
        &sut,
        "GET",
        "/foo/bar",
        assoc([("options1", s("foo")), ("extra", extra.clone())]),
    )
    .get_content(true)
    .unwrap();

    assert_eq!(2, sut.get_traced_requests().len());
    assert_eq!(
        assoc([
            ("method", s("GET")),
            ("url", s("/foo/bar")),
            (
                "options",
                Value::Array(assoc([("options1", s("foo")), ("extra", extra)]))
            ),
            ("info", Value::Array(PhpArray::new())),
            ("content", Value::Null),
        ]),
        traced(&sut, 1)
    );
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testItCollectsInfoOnRealRequest() {
    let _guard = set_up();
    let sut = TraceableHttpClient::new(mock_client(), None, None);
    request(&sut, "GET", "http://localhost:8057", PhpArray::new());
    assert_eq!(1, sut.get_traced_requests().len());
    let Value::Array(info) = at(&traced(&sut, 0), "info") else {
        panic!("info is an array");
    };
    assert_eq!(s("GET"), at(&info, "http_method"));
    assert_eq!(s("http://localhost:8057/"), at(&info, "url"));
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testItExecutesOnProgressOption() {
    let _guard = set_up();
    let sut = TraceableHttpClient::new(mock_client(), None, None);
    let foo = Arc::new(AtomicI64::new(0));
    let on_progress = {
        let foo = Arc::clone(&foo);
        closure(move |_| {
            foo.fetch_add(1, Ordering::SeqCst);
            Ok(Value::Null)
        })
    };
    request(
        &sut,
        "GET",
        "http://localhost:8057",
        options([("on_progress", on_progress)]),
    );
    assert_eq!(1, sut.get_traced_requests().len());
    assert!(foo.load(Ordering::SeqCst) > 0);
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testItResetsTraces() {
    let sut = TraceableHttpClient::new(mock_client(), None, None);
    request(&sut, "GET", "https://example.com/foo/bar", PhpArray::new());
    sut.reset();
    assert_eq!(0, sut.get_traced_requests().len());
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testStream() {
    let _guard = set_up();
    let sut = TraceableHttpClient::new(native(), None, None);
    let response = request(
        &sut,
        "GET",
        "http://localhost:8057/chunked",
        PhpArray::new(),
    );
    let mut chunks = Vec::new();
    let mut last = None;
    for item in sut.stream(vec![Arc::clone(&response)], None) {
        let (r, chunk) = item.unwrap();
        chunks.push(chunk.get_content().unwrap().as_bytes().to_vec());
        last = Some(r);
    }
    assert!(same(&response, &last.expect("a chunk")));
    assert!(chunks.len() > 1);
    assert_eq!(b"Symfony is awesome!".as_slice(), chunks.concat());
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testToArrayChecksStatusCodeBeforeDecoding() {
    let sut = TraceableHttpClient::new(
        MockHttpClient::with_factory(ResponseFactory::callback(|_, _, _| {
            Ok(Returned::from(MockResponse::new(
                MockBody::from("Errored."),
                assoc([("http_code", Value::Int(400))]),
            )))
        })),
        None,
        None,
    );

    let response = request(&sut, "GET", "https://example.com/foo/bar", PhpArray::new());
    expect_exception(response.to_array(true), CLIENT_EXCEPTION_INTERFACE);
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testStopwatch() {
    let _guard = set_up();
    let sw = Arc::new(Stopwatch::new(true));
    let sut = TraceableHttpClient::new(native(), Some(Arc::clone(&sw)), None);
    let response = request(&sut, "GET", "http://localhost:8057", PhpArray::new());

    response.get_status_code().unwrap();
    response.get_headers(true).unwrap();
    response.get_content(true).unwrap();

    let event = only_root_event(&sw, "GET http://localhost:8057");
    assert_eq!(3, event.get_periods().len());
    assert!(event.get_duration().as_f64() > 0.0);
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testStopwatchError() {
    let _guard = set_up();
    let sw = Arc::new(Stopwatch::new(true));
    let sut = TraceableHttpClient::new(native(), Some(Arc::clone(&sw)), None);
    let response = request(&sut, "GET", "http://localhost:8057/404", PhpArray::new());

    expect_exception(response.get_content(true), CLIENT_EXCEPTION);

    let event = only_root_event(&sw, "GET http://localhost:8057/404");
    assert_eq!(1, event.get_periods().len());
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testStopwatchStream() {
    let _guard = set_up();
    let sw = Arc::new(Stopwatch::new(true));
    let sut = TraceableHttpClient::new(native(), Some(Arc::clone(&sw)), None);
    let response = request(&sut, "GET", "http://localhost:8057", PhpArray::new());

    let mut chunk_count = 0;
    for item in sut.stream(vec![response], None) {
        item.unwrap();
        chunk_count += 1;
    }

    let event = only_root_event(&sw, "GET http://localhost:8057");
    assert!(event.get_periods().len() >= chunk_count);
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testStopwatchStreamError() {
    let _guard = set_up();
    let sw = Arc::new(Stopwatch::new(true));
    let sut = TraceableHttpClient::new(native(), Some(Arc::clone(&sw)), None);
    let response = request(&sut, "GET", "http://localhost:8057/404", PhpArray::new());

    let mut chunk_count = 0;
    let error = sut
        .stream(vec![response], None)
        .find_map(|item| match item {
            Ok(_) => {
                chunk_count += 1;
                None
            }
            Err(e) => Some(e),
        });
    let error = error.expect("Response should have thrown an exception");
    assert!(error.is_a(CLIENT_EXCEPTION), "{error:?}");

    let event = only_root_event(&sw, "GET http://localhost:8057/404");
    assert!(event.get_periods().len() >= chunk_count);
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testStopwatchDestruct() {
    let _guard = set_up();
    let sw = Arc::new(Stopwatch::new(true));
    let sut = TraceableHttpClient::new(native(), Some(Arc::clone(&sw)), None);
    drop(request(
        &sut,
        "GET",
        "http://localhost:8057",
        PhpArray::new(),
    ));

    let event = only_root_event(&sw, "GET http://localhost:8057");
    assert_eq!(1, event.get_periods().len());
    assert!(event.get_duration().as_f64() > 0.0);
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testWithOptions() {
    let _guard = set_up();
    let sut = TraceableHttpClient::new(native(), None, None);

    let sut2 = sut
        .with_options(options([("base_uri", s("http://localhost:8057"))]))
        .unwrap();

    let response = request(&sut2, "GET", "/", PhpArray::new());

    assert_eq!(200, response.get_status_code().unwrap());
    assert_eq!(s("http://localhost:8057/"), response.get_info(Some("url")));

    assert_eq!(1, sut.get_traced_requests().len());
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testToStreamOutlivesTheResponse() {
    let _guard = set_up();
    let sut = TraceableHttpClient::new(CurlHttpClient::default_client(), None, None);
    let url = "http://localhost:8057/chunked";
    let stream = request(&sut, "GET", url, PhpArray::new())
        .to_stream(true)
        .expect("a stream")
        .unwrap();
    let stream = StreamWrapper::into_resource(stream);

    let content = stream_get_contents(&stream, None, -1).unwrap().unwrap();
    assert_eq!("Symfony is awesome!", content.to_string());
}

/// `new class extends MockResponse` with an own `__destruct()`, which
/// calls `on_destruct`.
struct DestructedResponse {
    parent: Arc<MockResponse>,
    on_destruct: Box<dyn Fn() + Send + Sync>,
}

impl DestructedResponse {
    fn new(on_destruct: impl Fn() + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self {
            parent: MockResponse::new("", PhpArray::new()),
            on_destruct: Box::new(on_destruct),
        })
    }
}

impl fmt::Debug for DestructedResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.parent.fmt(f)
    }
}

impl ResponseInterface for DestructedResponse {
    fn get_status_code(&self) -> Result<i64, Exception> {
        self.parent.get_status_code()
    }

    fn get_headers(&self, throw: bool) -> Result<PhpArray, Exception> {
        self.parent.get_headers(throw)
    }

    fn get_content(&self, throw: bool) -> Result<PhpString, Exception> {
        self.parent.get_content(throw)
    }

    fn to_array(&self, throw: bool) -> Result<PhpArray, Exception> {
        self.parent.to_array(throw)
    }

    fn cancel(&self) {
        self.parent.cancel();
    }

    fn get_info(&self, info_type: Option<&str>) -> Value {
        self.parent.get_info(info_type)
    }

    fn into_any(self: Arc<Self>) -> Arc<dyn Any + Send + Sync> {
        self
    }

    fn destruct(self: Arc<Self>) -> Result<(), Exception> {
        (self.on_destruct)();
        Ok(())
    }
}

/// `new TraceableResponse(new MockHttpClient(), $response, false, $event)`.
fn traceable(response: Response, event: Option<StopwatchEvent>) -> Arc<TraceableResponse> {
    let content = Arc::new(Mutex::new(Value::Bool(false)));
    TraceableResponse::new(Arc::new(mock_client()), response, Some(content), event)
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testDestructLeavesTheWrappedResponseAlone() {
    let destruct_count = Arc::new(AtomicI64::new(0));
    let count = Arc::clone(&destruct_count);
    let response = DestructedResponse::new(move || {
        count.fetch_add(1, Ordering::SeqCst);
    });
    drop(traceable(Arc::clone(&response) as Response, None));

    assert_eq!(0, destruct_count.load(Ordering::SeqCst));
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testResponseIsUsableAfterShutdownDestructors() {
    let client = mock_answering("OK");
    let sut = TraceableHttpClient::new(client, None, None);
    let response = request(&sut, "GET", "https://example.com/", PhpArray::new());

    // At shutdown, PHP calls the destructors of the remaining objects in no particular order, so another destructor can still use the response afterwards
    Arc::clone(&response).destruct().unwrap();

    assert_eq!(200, response.get_status_code().unwrap());
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testStopwatchIncludesTheDestructorOfTheWrappedResponse() {
    let event = Stopwatch::new(true).start("GET https://example.com/", None);
    let event_was_started = Arc::new(Mutex::new(None));
    let (started, seen) = (Arc::clone(&event_was_started), event.clone());
    let response = DestructedResponse::new(move || {
        *started.lock().unwrap() = Some(seen.is_started());
    });
    drop(traceable(response, Some(event.clone())));

    assert_eq!(Some(true), *event_was_started.lock().unwrap());
    assert!(!event.is_started());
}

/// `new MockHttpClient(new MockResponse($body))`.
fn mock_answering(body: &str) -> MockHttpClient {
    MockHttpClient::with_factory(ResponseFactory::response(MockResponse::new(
        body,
        PhpArray::new(),
    )))
}

/// `['extra' => ['trace_content' => $traceContent]]`.
fn trace_content(trace_content: bool) -> PhpArray {
    php_array!["extra" => php_array!["trace_content" => trace_content]]
}

/// `new TraceableHttpClient(ScopingHttpClient::forBaseUri($client,
/// 'https://example.com/', $options))`.
fn traced_scope(
    client: MockHttpClient,
    options: PhpArray,
) -> TraceableHttpClient<ScopingHttpClient<MockHttpClient>> {
    let client =
        ScopingHttpClient::for_base_uri(client, "https://example.com/", options, None).unwrap();
    TraceableHttpClient::new(client, None, None)
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testDefaultOptionsCanDisableContentTracing() {
    fn check<C: HttpClientInterface + 'static>(sut: &TraceableHttpClient<C>) {
        let options = php_array!["body" => "payload"];
        let response = request(sut, "POST", "https://example.com/", options);
        assert_eq!("hello", response.get_content(true).unwrap().to_string());

        let traced_request = traced(sut, 0);
        assert_eq!(Value::Bool(false), at(&traced_request, "content"));
        let Value::Array(options) = at(&traced_request, "options") else {
            panic!("the options");
        };
        assert!(!options.contains_key(&Key::from("body")));
    }

    let sut = TraceableHttpClient::new(mock_answering("hello"), None, None);
    check(&sut.with_options(trace_content(false)).unwrap());
    check(&traced_scope(mock_answering("hello"), trace_content(false)));
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testRequestOptionOverridesTheDefaultContentTracing() {
    let sut = traced_scope(mock_answering("hello"), trace_content(false));

    request(&sut, "GET", "/", trace_content(true))
        .get_content(true)
        .unwrap();

    assert_eq!(s("hello"), at(&traced(&sut, 0), "content"));
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testDefaultOptionsOfTheOuterClientOverrideTheContentTracingOfTheInnerOne() {
    let inner = mock_answering("hello")
        .with_options(trace_content(false))
        .unwrap();
    let sut = traced_scope(inner, trace_content(true));

    request(&sut, "GET", "/", PhpArray::new())
        .get_content(true)
        .unwrap();

    assert_eq!(s("hello"), at(&traced(&sut, 0), "content"));
}

#[test]
fn testResetForwardsTheShutdownFlagToShutdownAwareClientsOnly() {
    client_forwards_the_shutdown_flag(|inner| TraceableHttpClient::new(inner, None, None));
}
