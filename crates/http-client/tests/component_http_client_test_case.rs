//! Port of Symfony\Component\HttpClient\Tests\HttpClientTestCase.php: the
//! tests symfony/http-client adds to the contracts' reference tests (see
//! [`crate::http_client_test_case`]) for its own clients.
//!
//! The functions are generic over the same [`Harness`]; a client's test
//! file calls them from `#[test]` functions with upstream's names.
//! `toStream()` gives a [`ResponseResource`], php-value having no user
//! stream wrappers; its methods are PHP's stream functions. The HTTP/2
//! push tests need vulcain and an HTTP/2 client. The backpressure tests
//! need a [`Transport`], a client that reads the network itself.
//!
//! Upstream: symfony/http-client Tests/HttpClientTestCase.php

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::{Duration, Instant};
use std::{io, thread};

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_http_client::callback::call;
use php2rs_rustfony_http_client::contracts::ResponseInterface;
use php2rs_rustfony_http_client::internal::client_state::{Activity, Multi};
use php2rs_rustfony_http_client::native_http_client::with_mocked_hosts;
use php2rs_rustfony_http_client::response::{AsyncResponse, ResponseResource, StreamWrapper};
use php2rs_rustfony_http_client::{
    Exception, HttpClientInterface, NoPrivateNetworkHttpClient, Response, RetryableHttpClient,
    ScopingHttpClient, TraceableHttpClient,
};
use symfony_http_client_contracts::test::{Output, Process, Request, TestHttpServer, web};

use crate::http_client_test_case::{
    CLIENT, Harness, REDIRECTION, TIMEOUT, closure, expect_exception, options, request, same, text,
};
use crate::php::{assoc, at, list, s};
use crate::retryable_http_client_test::SocketEnd;
use crate::test_logger::TestLogger;

const INVALID_ARGUMENT: &str =
    "Symfony\\Component\\HttpClient\\Exception\\InvalidArgumentException";
const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\HttpClient\\Exception\\TransportException";

/// A client class with a `ClientState` of its own, which upstream's
/// backpressure tests read by reflection.
pub trait Transport: Harness {
    /// `new $clientClass([], 1)`: one connection per host.
    fn with_one_connection() -> Self::Client;

    /// `$client->multi`.
    fn multi(client: &Self::Client) -> Multi;

    /// Whether `$client->multi->pausedHandles` holds some; `None` for a
    /// client that has none (not a `CurlHttpClient`).
    fn has_paused_handles(client: &Self::Client) -> Option<bool>;
}

fn has(array: &PhpArray, name: &str) -> bool {
    array
        .get(&php2rs_compatibility_tools::value::Key::from(name))
        .is_some()
}

fn contains_ignoring_case(haystack: &str, needle: &str) -> bool {
    haystack
        .to_ascii_lowercase()
        .contains(&needle.to_ascii_lowercase())
}

pub fn testQueryPairs<H: Harness>() {
    let client = H::get_http_client("testQueryPairs");
    let pairs = php_array![php_array!["b" => "b"], php_array!["b" => "c"]];
    let response = request(
        &client,
        "GET",
        "http://localhost:8057/?a=a",
        php_array!["query" => pairs],
    );

    let body = response.to_array(true).unwrap();
    assert_eq!("/?a=a&b=b&b=c", text(at(&body, "REQUEST_URI")));
}

/// A GET request to the trailers server.
fn get_trailers<H: Harness>(test_case: &str, path: &str) -> Response {
    crate::test_socket_server::start_trailers();
    let client = H::get_http_client(test_case);

    request(
        &client,
        "GET",
        &format!("http://127.0.0.1:8061{path}"),
        PhpArray::new(),
    )
}

/// `assertSame($expected, $response->getInfo('trailers'))`.
#[track_caller]
fn assert_trailers(expected: impl Into<Value>, response: &Response) {
    let expected = expected.into();
    let trailers = response.get_info(Some("trailers"));
    assert!(expected.identical(&trailers), "{trailers:?}");
}

/// The trailers of the path `/trailers`.
fn sent_trailers() -> PhpArray {
    php_array!["grpc-status" => php_array!["0"], "x-repeat" => php_array!["a", "b"]]
}

fn content(response: &Response, throw: bool) -> String {
    response.get_content(throw).unwrap().to_string()
}

pub fn testTrailersAreExposedOnceTheResponseIsComplete<H: Harness>() {
    let response = get_trailers::<H>(
        "testTrailersAreExposedOnceTheResponseIsComplete",
        "/trailers",
    );

    assert_eq!("hello", content(&response, true));
    assert_trailers(sent_trailers(), &response);
    assert!(!has(&response.get_headers(true).unwrap(), "grpc-status"));
}

pub fn testTrailersAreNullBeforeTheResponseCompletes<H: Harness>() {
    let response = get_trailers::<H>("testTrailersAreNullBeforeTheResponseCompletes", "/trailers");

    assert_trailers(Value::Null, &response);
    content(&response, true);
    assert!(!response.get_info(Some("trailers")).is_null());
}

pub fn testTrailersAreEmptyWhenTheServerSentNone<H: Harness>() {
    for path in ["/no-trailers", "/content-length"] {
        let response = get_trailers::<H>("testTrailersAreEmptyWhenTheServerSentNone", path);

        assert_eq!("hello", content(&response, true));
        assert_trailers(PhpArray::new(), &response);
    }
}

pub fn testTrailersAreEmptyWhenNoContentIsExpected<H: Harness>() {
    let client = H::get_http_client("testTrailersAreEmptyWhenNoContentIsExpected");

    let url = |path: &str| format!("http://localhost:8057{path}");
    let head = request(&client, "HEAD", &url("/head"), PhpArray::new());
    let not_modified = request(&client, "GET", &url("/304"), PhpArray::new());

    assert_eq!(200, head.get_status_code().unwrap());
    assert_eq!("", content(&head, true));
    assert_trailers(PhpArray::new(), &head);
    assert_eq!(304, not_modified.get_status_code().unwrap());
    assert_eq!("", content(&not_modified, false));
    assert_trailers(PhpArray::new(), &not_modified);
}

pub fn testTrailersOfAnErrorResponse<H: Harness>() {
    let response = get_trailers::<H>("testTrailersOfAnErrorResponse", "/trailers-500");

    assert_eq!("hello", content(&response, false));
    assert_trailers(php_array!["grpc-status" => php_array!["13"]], &response);
}

pub fn testTrailersOfARedirectAreNotKept<H: Harness>() {
    let response = get_trailers::<H>("testTrailersOfARedirectAreNotKept", "/redirect");

    assert_eq!("hello", content(&response, true));
    assert_trailers(sent_trailers(), &response);
}

pub fn testTrailersOfAnIncompleteTransferAreNull<H: Harness>() {
    let response = get_trailers::<H>("testTrailersOfAnIncompleteTransferAreNull", "/broken");

    expect_exception(response.get_content(true), TRANSPORT_EXCEPTION);
    assert_trailers(Value::Null, &response);
}

pub fn testTrailersOfAnIncompleteTrailerSectionAreNull<H: Harness>(path: &str) {
    let response = get_trailers::<H>("testTrailersOfAnIncompleteTrailerSectionAreNull", path);

    expect_exception(response.get_content(true), TRANSPORT_EXCEPTION);
    assert_trailers(Value::Null, &response);
}

pub fn testHttp2WithPriorKnowledge<H: Harness>() {
    crate::test_socket_server::start_http2();
    let client = H::get_http_client("testHttp2WithPriorKnowledge");

    let response = request(
        &client,
        "POST",
        "http://127.0.0.1:8062/",
        php_array!["http_version" => "2.0", "body" => "hello"],
    );

    assert_eq!("hello", content(&response, true));
    let Value::Array(headers) = response.get_info(Some("response_headers")) else {
        panic!("no response headers");
    };
    let status = headers.values().next().map_or_else(String::new, text);
    assert!(status.starts_with("HTTP/2 200"), "{status}");
}

pub fn testRedirectFromHttpsToHttpIsNotFollowed<H: Harness>() {
    if !crate::test_socket_server::start_tls_redirect() {
        return;
    }
    let client = H::get_http_client("testRedirectFromHttpsToHttpIsNotFollowed");

    let response = request(
        &client,
        "POST",
        "https://127.0.0.1:8059/",
        php_array!["body" => "foo", "verify_peer" => false, "verify_host" => false],
    );

    assert_eq!(301, response.get_status_code().unwrap());
    assert_eq!("POST", info(&response, "http_method"));
    assert_eq!("https://127.0.0.1:8059/", info(&response, "url"));
    assert_eq!("http://127.0.0.1:8059/", info(&response, "redirect_url"));
    assert_eq!("0", info(&response, "redirect_count"));
}

pub fn testRedirectToADifferentSchemeDropsCredentials<H: Harness>() {
    if !crate::test_socket_server::start_tls_redirect() {
        return;
    }
    let client = H::get_http_client("testRedirectToADifferentSchemeDropsCredentials");

    let response = request(
        &client,
        "GET",
        "http://127.0.0.1:8059/upgrade",
        options([
            ("auth_basic", s("foo:bar")),
            (
                "headers",
                Value::Array(assoc([("Cookie", s("a=b")), ("X-Custom", s("kept"))])),
            ),
            ("verify_peer", Value::Bool(false)),
            ("verify_host", Value::Bool(false)),
        ]),
    );
    let headers = response.to_array(true).unwrap();

    assert_eq!("https://127.0.0.1:8059/echo", info(&response, "url"));
    assert_eq!("kept", text(at(&headers, "x-custom")));
    assert!(!has(&headers, "authorization"));
    assert!(!has(&headers, "cookie"));
}

pub fn testAcceptHeader<H: Harness>() {
    let client = H::get_http_client("testAcceptHeader");

    let response = request(&client, "GET", "http://localhost:8057", PhpArray::new());
    let request_headers = response.to_array(true).unwrap();

    assert_eq!("*/*", text(at(&request_headers, "HTTP_ACCEPT")));

    let response = request(
        &client,
        "GET",
        "http://localhost:8057",
        options([("headers", Value::Array(assoc([("Accept", s("foo/bar"))])))]),
    );
    let request_headers = response.to_array(true).unwrap();

    assert_eq!("foo/bar", text(at(&request_headers, "HTTP_ACCEPT")));

    let response = request(
        &client,
        "GET",
        "http://localhost:8057",
        options([("headers", Value::Array(assoc([("Accept", Value::Null)])))]),
    );
    let request_headers = response.to_array(true).unwrap();

    assert!(!has(&request_headers, "HTTP_ACCEPT"));
}

fn to_stream(response: &php2rs_rustfony_http_client::Response, throw: bool) -> ResponseResource {
    Arc::clone(response)
        .to_stream(throw)
        .expect("the response is streamable")
        .unwrap()
}

fn fread(stream: &mut ResponseResource, length: usize) -> String {
    let data = stream
        .fread(length)
        .unwrap()
        .expect("fread() gives a string");
    String::from_utf8_lossy(data.as_bytes()).into_owned()
}

fn stream_get_contents(stream: &mut ResponseResource) -> String {
    String::from_utf8_lossy(stream.stream_get_contents().unwrap().as_bytes()).into_owned()
}

pub fn testToStream<H: Harness>() {
    let client = H::get_http_client("testToStream");
    let response = request(&client, "GET", "http://localhost:8057", PhpArray::new());
    let mut stream = to_stream(&response, true);

    assert_eq!(&"{\n    \"SERVER_PROTOCOL"[..10], fread(&mut stream, 10));
    assert_eq!("VER_PROTOCOL", fread(&mut stream, 12));
    assert!(!stream.feof());
    assert!(stream.rewind().unwrap());

    let body = fread(&mut stream, 1024);
    assert!(
        php2rs_compatibility_tools::value::json::decode_assoc(body.as_bytes(), 512, true)
            .unwrap()
            .as_array()
            .is_some()
    );
    assert_eq!("", fread(&mut stream, 1));
    assert!(stream.feof());
}

pub fn testStreamCopyToStream<H: Harness>() {
    let client = H::get_http_client("testStreamCopyToStream");
    let response = request(&client, "GET", "http://localhost:8057", PhpArray::new());
    let h = php2rs_compatibility_tools::value::stream::fopen(b"php://temp", b"w+")
        .unwrap()
        .unwrap();
    to_stream(&response, true)
        .stream_copy_to_stream(&h)
        .unwrap();

    assert!(php2rs_compatibility_tools::value::stream::rewind(&h).unwrap());
    let read = |n| {
        let data = php2rs_compatibility_tools::value::stream::fread(&h, n)
            .unwrap()
            .unwrap();
        String::from_utf8_lossy(data.as_bytes()).into_owned()
    };
    assert_eq!(&"{\n    \"SERVER_PROTOCOL"[..10], read(10));
    assert_eq!("VER_PROTOCOL", read(12));
    assert!(!php2rs_compatibility_tools::value::stream::feof(&h).unwrap());
}

pub fn testToStream404<H: Harness>() {
    let client = H::get_http_client("testToStream404");
    let response = request(&client, "GET", "http://localhost:8057/404", PhpArray::new());
    let mut stream = to_stream(&response, false);

    assert_eq!(&"{\n    \"SERVER_PROTOCOL"[..10], fread(&mut stream, 10));
    assert_eq!("VER_PROTOCOL", fread(&mut stream, 12));
    assert!(Arc::ptr_eq(&response, stream.wrapper_data().get_response()));
    assert_eq!(404, response.get_status_code().unwrap());

    let response = request(&client, "GET", "http://localhost:8057/404", PhpArray::new());
    expect_exception(
        Arc::clone(&response).to_stream(true).unwrap(),
        "Symfony\\Component\\HttpClient\\Exception\\ClientException",
    );
}

pub fn testNonBlockingStream<H: Harness>() {
    let client = H::get_http_client("testNonBlockingStream");
    let response = request(
        &client,
        "GET",
        "http://localhost:8057/timeout-body",
        PhpArray::new(),
    );
    let mut stream = to_stream(&response, true);
    std::thread::sleep(std::time::Duration::from_millis(10));

    assert!(stream.stream_set_blocking(false));
    assert_eq!("<1>", fread(&mut stream, 8192));
    assert!(!stream.feof());

    assert!(stream.stream_set_blocking(true));
    assert_eq!("<2>", fread(&mut stream, 8192));
    assert_eq!("", fread(&mut stream, 8192));
    assert!(stream.feof());
}

/// The number of blocks that the backpressure server sends, one for each
/// byte value, and their size.
const BLOCKS: std::ops::RangeInclusive<u8> = 0..=255;
const BLOCK: usize = 16384;

/// `Fixtures/backpressure/index.php`.
fn backpressure(request: &Request, output: &mut Output<'_>) -> io::Result<()> {
    let chunked = match request.target() {
        b"/body" => false,
        b"/chunked" => true,
        _ => return output.echo(b"Success"),
    };

    output.header(b"Content-Type: application/octet-stream", true, 0);
    let length: &[u8] = if chunked {
        b"Transfer-Encoding: chunked"
    } else {
        b"Content-Length: 4194304"
    };
    output.header(length, true, 0);

    for byte in BLOCKS {
        let mut block = vec![byte; BLOCK];
        if chunked {
            block = [b"4000\r\n".as_slice(), &block, b"\r\n"].concat();
        }
        output.echo(&block)?;
        output.flush()?;
    }

    if chunked {
        output.echo(b"0\r\n\r\n")?;
    }
    Ok(())
}

/// `TestHttpServer::start($port, __DIR__.'/Fixtures/backpressure')`,
/// stopped at the end of the test.
pub struct BackpressureServer(i32);

impl BackpressureServer {
    pub fn start(port: i32) -> Self {
        TestHttpServer::start_with(port, backpressure).unwrap();
        Self(port)
    }
}

impl Drop for BackpressureServer {
    fn drop(&mut self) {
        TestHttpServer::stop(self.0);
    }
}

/// `$this->getBackpressureBodyHash()`: whether this is the body that the
/// server sent.
#[track_caller]
pub fn assert_backpressure_body(body: &[u8]) {
    let expected: Vec<u8> = BLOCKS.flat_map(|byte| vec![byte; BLOCK]).collect();
    assert_eq!(expected.len(), body.len());
    assert!(expected == body, "the body is not the one sent");
}

/// `assertPendingResponseDataIsBounded($client)`.
#[track_caller]
pub fn assert_pending_data_is_bounded(multi: &Multi) {
    let pending_bytes: usize = multi
        .lock()
        .handles_activity
        .values()
        .flatten()
        .map(|activity| match activity {
            Activity::Data(data) => data.len(),
            _ => 0,
        })
        .sum();
    assert!(1_048_576 + 16384 >= pending_bytes, "{pending_bytes}");
}

/// `$client->request('GET', 'http://localhost:8067/...', ['buffer' =>
/// false])`, with time for the server to send.
fn unbuffered<C: HttpClientInterface>(client: &C, path: &str) -> Response {
    let response = request(
        client,
        "GET",
        &format!("http://localhost:8067{path}"),
        php_array!["buffer" => false],
    );
    assert_eq!(200, response.get_status_code().unwrap());
    thread::sleep(Duration::from_millis(100));
    response
}

fn read(stream: &mut ResponseResource) -> Vec<u8> {
    let data = stream.fread(8192).unwrap();
    data.expect("fread() gives a string").as_bytes().to_vec()
}

/// `stream_get_contents($response->toStream(false))`.
fn rest(response: &Response) -> Vec<u8> {
    let contents = to_stream(response, false).stream_get_contents().unwrap();
    contents.as_bytes().to_vec()
}

/// `assertBackpressureLimitsResponseData()`.
fn assert_backpressure_limits<H: Transport>(test_case: &str, path: &str, mut release_pause: bool) {
    let client = H::get_http_client(test_case);
    let _server = BackpressureServer::start(8067);

    let response = unbuffered(&client, path);
    let mut stream = to_stream(&response, false);
    let mut body = Vec::new();

    while !stream.feof() {
        body.extend(read(&mut stream));
        assert_pending_data_is_bounded(&H::multi(&client));

        let paused = H::has_paused_handles(&client);
        if release_pause && Some(false) != paused {
            pause(&response, 30.0);
            pause(&response, 0.0);
            release_pause = false;
        }

        if paused.is_some() {
            // Give curl time to fill its buffers and pause; other clients only read
            // while their event loop runs, so sleeping would just slow the draining down
            thread::sleep(Duration::from_millis(1));
        }
    }

    assert!(!release_pause);
    assert_backpressure_body(&body);
}

pub fn testBackpressureLimitsUnreadResponseData<H: Transport>() {
    assert_backpressure_limits::<H>("testBackpressureLimitsUnreadResponseData", "/body", false);
}

pub fn testBackpressureLimitsUnreadChunkedResponseData<H: Transport>() {
    assert_backpressure_limits::<H>(
        "testBackpressureLimitsUnreadChunkedResponseData",
        "/chunked",
        false,
    );
}

pub fn testBackpressureRemainsAfterReleasingAManualPause<H: Transport>() {
    assert_backpressure_limits::<H>(
        "testBackpressureRemainsAfterReleasingAManualPause",
        "/body",
        true,
    );
}

/// The first bytes that a stream of `response` gives.
fn next_data<C: HttpClientInterface>(client: &C, response: &Response) -> Vec<u8> {
    client
        .stream(vec![Arc::clone(response)], None)
        .map(|item| item.unwrap().1.get_content().unwrap())
        .find(|data| !data.as_bytes().is_empty())
        .expect("the response gives data")
        .as_bytes()
        .to_vec()
}

/// Upstream skips it for clients other than `CurlHttpClient`.
pub fn testBackpressurePreservesAManualPause<H: Transport>() {
    let client = H::get_http_client("testBackpressurePreservesAManualPause");
    let _server = BackpressureServer::start(8067);

    let response = unbuffered(&client, "/body");
    let mut body = Vec::new();
    loop {
        body.extend(next_data(&client, &response));
        assert_pending_data_is_bounded(&H::multi(&client));
        thread::sleep(Duration::from_millis(1));
        if H::has_paused_handles(&client).expect("a CurlHttpClient") {
            break;
        }
    }

    pause(&response, 30.0);
    let mut timed_out = false;
    for item in client.stream(vec![Arc::clone(&response)], Some(0.1)) {
        let (_, chunk) = item.unwrap();
        if chunk.is_timeout().unwrap() {
            timed_out = true;
            break;
        }

        body.extend(chunk.get_content().unwrap().as_bytes());
        assert_pending_data_is_bounded(&H::multi(&client));
    }
    pause(&response, 0.0);

    assert!(timed_out);
    body.extend(rest(&response));
    assert_backpressure_body(&body);
}

pub fn testBackpressureCanBeCanceled<H: Transport>() {
    let client = H::get_http_client("testBackpressureCanBeCanceled");
    let _server = BackpressureServer::start(8067);

    let response = unbuffered(&client, "/body");
    let mut stream = to_stream(&response, false);
    loop {
        assert_ne!(0, read(&mut stream).len());
        assert_pending_data_is_bounded(&H::multi(&client));
        thread::sleep(Duration::from_millis(1));
        if Some(false) != H::has_paused_handles(&client) {
            break;
        }
        assert!(!stream.feof());
    }

    response.cancel();
    drop(stream);

    assert!(
        response
            .get_info(Some("canceled"))
            .identical(&Value::Bool(true))
    );
    assert_eq!((0, 0), H::client_state(&client));
    let next = request(&client, "GET", "http://localhost:8057/", PhpArray::new());
    assert_eq!(200, next.get_status_code().unwrap());
}

pub fn testBackpressureAllowsOutOfOrderResponseConsumption<H: Transport>() {
    let client = H::with_one_connection();
    let _server = BackpressureServer::start(8067);

    let first = request(
        &client,
        "GET",
        "http://localhost:8067/body",
        php_array!["buffer" => false, "timeout" => 2],
    );
    assert_eq!(200, first.get_status_code().unwrap());

    let second = request(
        &client,
        "GET",
        "http://localhost:8067/",
        php_array!["timeout" => 2],
    );

    assert_eq!("Success", content(&second, true));
    assert_backpressure_body(&rest(&first));
}

pub fn testSeekAsyncStream<H: Harness>() {
    let client = H::get_http_client("testSeekAsyncStream");
    let response = request(
        &client,
        "GET",
        "http://localhost:8057/timeout-body",
        PhpArray::new(),
    );
    let mut stream = to_stream(&response, false);

    assert_eq!(0, stream.fseek(0, 1).unwrap());
    assert_eq!("<1>", fread(&mut stream, 8192));
    assert!(!stream.feof());
    assert_eq!("<2>", stream_get_contents(&mut stream));
}

pub fn testResponseStreamRewind<H: Harness>() {
    let client = H::get_http_client("testResponseStreamRewind");
    let response = request(&client, "GET", "http://localhost:8057/103", PhpArray::new());

    let mut stream = to_stream(&response, true);

    assert_eq!("Here the body", stream_get_contents(&mut stream));
    stream.rewind().unwrap();
    assert_eq!("Here the body", stream_get_contents(&mut stream));
}

pub fn testStreamWrapperStreamRewind<H: Harness>() {
    let client = H::get_http_client("testStreamWrapperStreamRewind");
    let response = request(&client, "GET", "http://localhost:8057/103", PhpArray::new());

    let mut stream = StreamWrapper::create_resource(response, None).unwrap();

    assert_eq!("Here the body", stream_get_contents(&mut stream));
    stream.rewind().unwrap();
    assert_eq!("Here the body", stream_get_contents(&mut stream));
}

pub fn testStreamWrapperWithClientStreamRewind<H: Harness>()
where
    H::Client: 'static,
{
    let client = H::get_http_client("testStreamWrapperWithClientStreamRewind");
    let response = request(&client, "GET", "http://localhost:8057/103", PhpArray::new());

    let mut stream = StreamWrapper::create_resource(response, Some(Arc::new(client))).unwrap();

    assert_eq!("Here the body", stream_get_contents(&mut stream));
    stream.rewind().unwrap();
    assert_eq!("Here the body", stream_get_contents(&mut stream));
}

pub fn testStreamYieldsAllResponses<H: Harness>() {
    let client = H::get_http_client("testStreamYieldsAllResponses");
    let responses = vec![
        request(&client, "GET", "http://localhost:8057/", PhpArray::new()),
        request(&client, "GET", "http://localhost:8057/", PhpArray::new()),
    ];
    let mut completed: Vec<*const ()> = Vec::new();

    for item in client.stream(responses, None) {
        let (response, chunk) = item.unwrap();
        if chunk.is_last().unwrap() {
            let id = Arc::as_ptr(&response).cast::<()>();
            if !completed.contains(&id) {
                completed.push(id);
            }
        }
    }

    assert_eq!(2, completed.len());
}

fn pause(response: &php2rs_rustfony_http_client::Response, duration: f64) {
    call(
        &response.get_info(Some("pause_handler")),
        &[Value::Float(duration)],
    )
    .unwrap();
}

pub fn testPause<H: Harness>() {
    let client = H::get_http_client("testPause");
    let response = request(&client, "GET", "http://localhost:8057/", PhpArray::new());

    let time = Instant::now();
    pause(&response, 0.5);
    assert_eq!(200, response.get_status_code().unwrap());
    assert!(0.5 <= time.elapsed().as_secs_f64());

    let response = request(&client, "GET", "http://localhost:8057/", PhpArray::new());

    let time = Instant::now();
    // The pause outlasts the stream timeout by far, so that a slow machine
    // still sees the timeout first
    pause(&response, 30.0);

    for item in client.stream(vec![Arc::clone(&response)], Some(0.5)) {
        let (_, chunk) = item.unwrap();
        assert!(chunk.is_timeout().unwrap());
        response.cancel();
    }
    drop(response);
    let elapsed = time.elapsed().as_secs_f64();
    assert!(30.0 > elapsed, "{elapsed}");
    assert!(0.5 <= elapsed, "{elapsed}");
}

pub fn testPauseReplace<H: Harness>() {
    let client = H::get_http_client("testPauseReplace");
    let response = request(&client, "GET", "http://localhost:8057/", PhpArray::new());

    let time = Instant::now();
    pause(&response, 10.0);
    pause(&response, 0.5);
    assert_eq!(200, response.get_status_code().unwrap());
    let elapsed = time.elapsed().as_secs_f64();
    assert!(0.5 <= elapsed, "{elapsed}");
    assert!(5.0 >= elapsed, "{elapsed}");
}

pub fn testPauseDuringBody<H: Harness>() {
    let client = H::get_http_client("testPauseDuringBody");
    let response = request(
        &client,
        "GET",
        "http://localhost:8057/timeout-body",
        PhpArray::new(),
    );

    let time = Instant::now();
    assert_eq!(200, response.get_status_code().unwrap());
    pause(&response, 1.0);
    response.get_content(true).unwrap();
    let elapsed = time.elapsed().as_secs_f64();
    assert!(1.0 <= elapsed, "{elapsed}");
}

pub fn testDnsFailure<H: Harness>() {
    let client = H::get_http_client("testDnsFailure");
    let response = request(&client, "GET", "http://bad.host.test/", PhpArray::new());

    expect_exception(response.get_status_code(), TRANSPORT_EXCEPTION);
}

pub fn testHandleIsRemovedOnException<H: Harness>() {
    let client = H::get_http_client("testHandleIsRemovedOnException");

    // The response is a temporary: PHP destroys it, and its destructor
    // throws, in the statement that makes it.
    let response = request(&client, "GET", "http://localhost:8057/304", PhpArray::new());
    let e = expect_exception(H::destruct(response), REDIRECTION);
    // The response content-type mustn't be json as that calls getContent
    // @see src/Symfony/Component/HttpClient/Exception/HttpExceptionTrait.php:58
    let headers = e.response().unwrap().get_headers(false).unwrap();
    let content_type = headers
        .get(&php2rs_compatibility_tools::value::Key::from(
            "content-type",
        ))
        .and_then(|v| v.as_array().and_then(|a| a.values().next().cloned()))
        .map_or_else(String::new, |v| text(&v));
    assert!(!content_type.contains("json"), "{content_type}");
    drop(e);

    let (handles_activity, open_handles) = H::client_state(&client);
    assert_eq!(0, handles_activity);
    assert_eq!(0, open_handles);
}

pub fn testDebugInfoOnDestruct<H: Harness>() {
    let client = H::get_http_client("testDebugInfoOnDestruct");

    let trace_info: Arc<Mutex<PhpArray>> = Arc::default();
    let captured = Arc::clone(&trace_info);
    drop(request(
        &client,
        "GET",
        "http://localhost:8057",
        options([(
            "on_progress",
            closure(move |arguments| {
                if let Some(Value::Array(info)) = arguments.get(2) {
                    *captured.lock().unwrap_or_else(PoisonError::into_inner) = info.clone();
                }
                Ok(Value::Null)
            }),
        )]),
    ));

    let trace_info = trace_info.lock().unwrap_or_else(PoisonError::into_inner);
    assert_ne!("", text(at(&trace_info, "debug")));
}

pub fn testFixContentLength<H: Harness>() {
    let client = H::get_http_client("testFixContentLength");

    let response = request(
        &client,
        "POST",
        "http://localhost:8057/post",
        options([
            ("body", s("abc=def")),
            ("headers", Value::Array(list([s("Content-Length: 4")]))),
        ]),
    );

    let body = response.to_array(true).unwrap();

    assert!(Value::Array(body).identical(&Value::Array(assoc([
        ("abc", s("def")),
        ("REQUEST_METHOD", s("POST")),
    ]))));
}

pub fn testDropContentRelatedHeadersWhenFollowingRequestIsUsingGet<H: Harness>() {
    let client = H::get_http_client("testDropContentRelatedHeadersWhenFollowingRequestIsUsingGet");

    let response = request(
        &client,
        "POST",
        "http://localhost:8057/302",
        options([
            ("body", s("foo")),
            ("headers", Value::Array(list([s("Content-Length: 3")]))),
        ]),
    );

    assert_eq!(200, response.get_status_code().unwrap());
}

pub fn testNegativeTimeout<H: Harness>() {
    let client = H::get_http_client("testNegativeTimeout");

    assert_eq!(
        200,
        request(
            &client,
            "GET",
            "http://localhost:8057",
            options([("timeout", Value::Int(-1))]),
        )
        .get_status_code()
        .unwrap()
    );
}

pub fn testRedirectAfterPost<H: Harness>() {
    let client = H::get_http_client("testRedirectAfterPost");

    let response = request(
        &client,
        "POST",
        "http://localhost:8057/302/relative",
        options([("body", s(""))]),
    );

    assert_eq!(200, response.get_status_code().unwrap());
    let debug = text(&response.get_info(Some("debug")));
    assert!(
        contains_ignoring_case(&debug, "\r\nContent-Length: 0"),
        "{debug}"
    );
}

pub fn testEmptyPut<H: Harness>() {
    let client = H::get_http_client("testEmptyPut");

    let response = request(
        &client,
        "PUT",
        "http://localhost:8057/post",
        options([("headers", Value::Array(assoc([("Content-Length", s("0"))])))]),
    );

    assert_eq!(200, response.get_status_code().unwrap());
    let debug = text(&response.get_info(Some("debug")));
    assert!(
        contains_ignoring_case(&debug, "\r\nContent-Length: "),
        "{debug}"
    );
}

pub fn testNullBody<H: Harness>() {
    let client = H::get_http_client("testNullBody");

    drop(request(
        &client,
        "POST",
        "http://localhost:8057/post",
        options([("body", Value::Null)]),
    ));
}

pub fn testMisspelledScheme<H: Harness>() {
    let http_client = H::get_http_client("testMisspelledScheme");

    let e = expect_exception(
        http_client.request("GET", b"http:/localhost:8057/", PhpArray::new()),
        INVALID_ARGUMENT,
    );
    assert_eq!(
        b"Invalid URL: host is missing in \"http:/localhost:8057/\".",
        e.message().as_bytes()
    );
}

pub fn testNoPrivateNetwork<H: Harness<Client: 'static>>() {
    let client = H::get_http_client("testNoPrivateNetwork");
    let client = NoPrivateNetworkHttpClient::new(client, None, &[]);

    // A client that connects later throws when PHP destructs the response.
    let result = client
        .request("GET", b"http://localhost:8888", PhpArray::new())
        .and_then(|response| response.get_status_code());
    let e = expect_exception(result, TRANSPORT_EXCEPTION);
    assert!(
        e.message()
            .to_string()
            .contains("Host \"localhost\" is blocked")
    );
}

pub fn testNoPrivateNetworkWithResolve<H: Harness<Client: 'static>>() {
    let client = H::get_http_client("testNoPrivateNetworkWithResolve");
    let client = NoPrivateNetworkHttpClient::new(client, None, &[]);

    // A client that connects later throws when PHP destructs the response.
    let result = client
        .request(
            "GET",
            b"http://symfony.com",
            options([(
                "resolve",
                Value::Array(assoc([("symfony.com", s("127.0.0.1"))])),
            )]),
        )
        .and_then(|response| response.get_status_code());
    let e = expect_exception(result, TRANSPORT_EXCEPTION);
    assert!(
        e.message()
            .to_string()
            .contains("Host \"symfony.com\" is blocked")
    );
}

pub fn testNoPrivateNetworkWithResolveAndRedirect<H: Harness<Client: 'static>>() {
    with_mocked_hosts(HashMap::from([
        ("localhost".to_owned(), vec![IpAddr::from([127, 0, 0, 1])]),
        ("symfony.com".to_owned(), vec![IpAddr::from([10, 0, 0, 1])]),
    ]));

    let client = H::get_http_client("testNoPrivateNetworkWithResolveAndRedirect");
    let client = NoPrivateNetworkHttpClient::new(client, Some(&["10.0.0.1/32"]), &[]);

    // PHP throws when the response, not kept, is destructed.
    let result = client
        .request(
            "GET",
            b"http://localhost:8057/302?location=https://symfony.com/",
            PhpArray::new(),
        )
        .and_then(|response| {
            let response: Arc<AsyncResponse> = response
                .into_any()
                .downcast()
                .unwrap_or_else(|_| panic!("an AsyncResponse"));
            response.do_destruct()
        });
    with_mocked_hosts(HashMap::new());

    let e = expect_exception(result, TRANSPORT_EXCEPTION);
    assert!(
        e.message()
            .to_string()
            .contains("Host \"symfony.com\" is blocked")
    );
}

pub fn testNoPrivateNetwork304<H: Harness<Client: 'static>>() {
    let client = H::get_http_client("testNoPrivateNetwork304");
    let client = NoPrivateNetworkHttpClient::new(client, Some(&["104.26.14.6/32"]), &[]);
    let response = request(
        &client,
        "GET",
        "http://localhost:8057/304",
        options([
            ("headers", Value::Array(assoc([("If-Match", s("\"abc\""))]))),
            ("buffer", Value::Bool(false)),
        ]),
    );

    assert_eq!(304, response.get_status_code().unwrap());
    assert_eq!("", response.get_content(false).unwrap().to_string());
}

pub fn testNoPrivateNetwork302<H: Harness<Client: 'static>>() {
    let client = H::get_http_client("testNoPrivateNetwork302");
    let client = NoPrivateNetworkHttpClient::new(client, Some(&["104.26.14.6/32"]), &[]);
    let response = request(
        &client,
        "GET",
        "http://localhost:8057/302/relative",
        PhpArray::new(),
    );

    let body = response.to_array(true).unwrap();

    assert_eq!("/", text(at(&body, "REQUEST_URI")));
    assert!(response.get_info(Some("redirect_url")).is_null());

    let response = request(
        &client,
        "GET",
        "http://localhost:8057/302/relative",
        options([("max_redirects", Value::Int(0))]),
    );

    assert_eq!(302, response.get_status_code().unwrap());
    assert_eq!(
        "http://localhost:8057/",
        text(&response.get_info(Some("redirect_url")))
    );
}

pub fn testNoPrivateNetworkStream<H: Harness<Client: 'static>>() {
    let client = H::get_http_client("testNoPrivateNetworkStream");

    let response = request(&client, "GET", "http://localhost:8057", PhpArray::new());
    let client = NoPrivateNetworkHttpClient::new(client, Some(&["104.26.14.6/32"]), &[]);
    drop(response);

    let response = request(&client, "GET", "http://localhost:8057", PhpArray::new());
    let chunks = client.stream(vec![Arc::clone(&response)], None);
    let mut result = Vec::new();
    let mut r = None;

    for item in chunks {
        let (resp, chunk) = item.unwrap();
        if chunk.is_timeout().unwrap() {
            result.push("t");
        } else if chunk.is_last().unwrap() {
            result.push("l");
        } else if chunk.is_first().unwrap() {
            result.push("f");
        }
        r = Some(resp);
    }

    assert!(Arc::ptr_eq(&response, &r.unwrap()));
    assert_eq!(vec!["f", "l"], result);

    let mut chunk = None;
    let mut i = 0;

    for item in client.stream(vec![Arc::clone(&response)], None) {
        chunk = Some(item.unwrap().1);
        i += 1;
    }

    assert_eq!(1, i);
    assert!(chunk.unwrap().is_last().unwrap());
}

/// `unset($response)` of the destruct tests: runs the destructor of the
/// `AsyncResponse` a `RetryableHttpClient` gives.
fn destruct_async(
    response: php2rs_rustfony_http_client::Response,
) -> Result<(), php2rs_rustfony_http_client::Exception> {
    let response: Arc<AsyncResponse> = response
        .into_any()
        .downcast()
        .unwrap_or_else(|_| panic!("an AsyncResponse"));
    response.do_destruct()
}

pub fn testDoesNotThrowOnDestructIfExceptionCaughtEarlierWithGetStatusCode<
    H: Harness<Client: 'static>,
>() {
    let client = RetryableHttpClient::new(
        H::get_http_client("testDoesNotThrowOnDestructIfExceptionCaughtEarlierWithGetStatusCode"),
        None,
        3,
        None,
    );
    let client = client
        .with_options(options([
            ("max_duration", Value::Float(0.1)),
            ("timeout", Value::Float(0.1)),
        ]))
        .unwrap();

    let response = request(
        &client,
        "GET",
        "https://127.0.0.1:8000/api/cheeses",
        PhpArray::new(),
    );

    expect_exception(response.get_status_code(), TRANSPORT_EXCEPTION);

    if let Err(e) = destruct_async(response) {
        panic!(
            "Caught {}({}) but destruct should not throw",
            e.class(),
            e.message()
        );
    }
}

pub fn testDoesNotThrowOnDestructIfExceptionCaughtEarlierEvenWithoutGetStatusCode<
    H: Harness<Client: 'static>,
>() {
    let client = RetryableHttpClient::new(
        H::get_http_client(
            "testDoesNotThrowOnDestructIfExceptionCaughtEarlierEvenWithoutGetStatusCode",
        ),
        None,
        3,
        None,
    );
    let client = client
        .with_options(options([
            ("max_duration", Value::Float(0.1)),
            ("timeout", Value::Float(0.1)),
        ]))
        .unwrap();

    let response = request(
        &client,
        "GET",
        "https://127.0.0.1:8000/api/cheeses",
        PhpArray::new(),
    );

    let streamed: Result<(), php2rs_rustfony_http_client::Exception> = client
        .stream(vec![Arc::clone(&response)], None)
        .try_for_each(|item| item.map(drop));
    expect_exception(streamed, TRANSPORT_EXCEPTION);

    if let Err(e) = destruct_async(response) {
        panic!(
            "Caught {}({}) but destruct should not throw",
            e.class(),
            e.message()
        );
    }
}

pub fn testNoRedirectWithInvalidLocation<H: Harness>() {
    let client = H::get_http_client("testNoRedirectWithInvalidLocation");

    let response = request(
        &client,
        "GET",
        "http://localhost:8057/302?location=localhost:8067",
        PhpArray::new(),
    );

    assert_eq!(302, response.get_status_code().unwrap());

    let response = request(
        &client,
        "GET",
        "http://localhost:8057/302?location=http:localhost",
        PhpArray::new(),
    );

    assert_eq!(302, response.get_status_code().unwrap());
}

/// `getRedirectWithAuthTests()`: `[$url, $redirectWithAuth]` by name.
pub const REDIRECT_WITH_AUTH_TESTS: [(&str, &str, bool); 3] = [
    ("same host and port", "http://localhost:8057/302", true),
    ("other port", "http://localhost:8067/302", false),
    ("other host", "http://127.0.0.1:8057/302", false),
];

pub fn testRedirectWithAuth<H: Harness>(url: &str, redirect_with_auth: bool) {
    let p = TestHttpServer::start(8067).unwrap();

    let client = H::get_http_client("testRedirectWithAuth");
    let body = request(
        &client,
        "GET",
        url,
        options([("headers", Value::Array(assoc([("cookie", s("foo=bar"))])))]),
    )
    .to_array(true);
    p.stop();
    let body = body.unwrap();

    assert_eq!(redirect_with_auth, has(&body, "HTTP_COOKIE"), "{url}");
}

/// `getRedirectWithHostHeaderTests()`: `[$url, $redirectWithAuth,
/// $expectedHost]` by name.
pub const REDIRECT_WITH_HOST_HEADER_TESTS: [(&str, &str, bool, &str); 3] = [
    (
        "same host and port",
        "http://localhost:8057/custom",
        true,
        "localhost:8057",
    ),
    (
        "other port",
        "http://localhost:8067/custom",
        false,
        "localhost:8057",
    ),
    (
        "other host",
        "http://127.0.0.1:8057/custom",
        false,
        "localhost:8057",
    ),
];

pub fn testRedirectWithHostHeader<H: Harness>(
    url: &str,
    redirect_with_auth: bool,
    expected_host: &str,
) {
    let p = TestHttpServer::start(8067).unwrap();

    let client = H::get_http_client("testRedirectWithHostHeader");
    let response = request(
        &client,
        "GET",
        url,
        options([
            (
                "query",
                Value::Array(assoc([
                    ("status", Value::Int(302)),
                    (
                        "headers",
                        Value::Array(list([s("Location: http://localhost:8057/")])),
                    ),
                ])),
            ),
            (
                "headers",
                Value::Array(assoc([
                    ("Host", s("foo.example.com")),
                    ("Authorization", s("Basic Zm9vOmJhcg==")),
                ])),
            ),
        ]),
    );
    let body = response.to_array(true);
    p.stop();
    let body = body.unwrap();

    assert_eq!(
        "http://localhost:8057/",
        text(&response.get_info(Some("url")))
    );
    assert_eq!(expected_host, text(at(&body, "HTTP_HOST")));

    if redirect_with_auth {
        assert_eq!("Basic Zm9vOmJhcg==", text(at(&body, "HTTP_AUTHORIZATION")));
    } else {
        assert!(!has(&body, "HTTP_AUTHORIZATION"), "{url}");
    }
}

pub fn testDefaultContentType<H: Harness>() {
    let client = H::get_http_client("testDefaultContentType");
    let client = client
        .with_options(options([(
            "headers",
            Value::Array(list([s("Content-Type: application/json")])),
        )]))
        .unwrap();

    let response = request(
        &client,
        "POST",
        "http://localhost:8057/post",
        options([("body", Value::Array(assoc([("abc", s("def"))])))]),
    );

    assert!(
        Value::Array(response.to_array(true).unwrap()).identical(&Value::Array(assoc([
            ("abc", s("def")),
            ("REQUEST_METHOD", s("POST")),
        ])))
    );

    let response = request(
        &client,
        "POST",
        "http://localhost:8057/post",
        options([("body", s("{\"abc\": \"def\"}"))]),
    );

    assert!(
        Value::Array(response.to_array(true).unwrap()).identical(&Value::Array(assoc([
            ("abc", s("def")),
            ("content-type", s("application/json")),
            ("REQUEST_METHOD", s("POST")),
        ])))
    );
}

pub fn testHeadRequestWithClosureBody<H: Harness>() {
    let p = TestHttpServer::start(8067).unwrap();

    let client = H::get_http_client("testHeadRequestWithClosureBody");
    let response = request(
        &client,
        "HEAD",
        "http://localhost:8057/head",
        options([("body", closure(|_| Ok(s(""))))]),
    );
    let headers = response.get_headers(true);
    p.stop();
    let headers = headers.unwrap();

    assert!(has(&headers, "x-request-vars"));

    let first = at(&headers, "x-request-vars")
        .as_array()
        .unwrap()
        .values()
        .next()
        .cloned()
        .unwrap();
    let vars =
        php2rs_compatibility_tools::value::json::decode_assoc(text(&first).as_bytes(), 512, true)
            .unwrap();
    let vars = vars.as_array().unwrap();
    assert_eq!("HEAD", text(at(vars, "REQUEST_METHOD")));
}

pub fn testPostToGetRedirect<H: Harness>(status: i64) {
    let p = TestHttpServer::start(8067).unwrap();

    let client = H::get_http_client("testPostToGetRedirect");
    let url = format!("http://localhost:8057/custom?status={status}&headers[]=Location%3A%20%2F");
    let body = request(&client, "POST", &url, PhpArray::new()).to_array(true);
    p.stop();
    let body = body.unwrap();

    assert_eq!("GET", text(at(&body, "REQUEST_METHOD")), "{status}");
    assert_eq!("/", text(at(&body, "REQUEST_URI")), "{status}");
}

pub fn testResponseCanBeProcessedAfterClientReset<H: Harness>() {
    let client = H::get_http_client("testResponseCanBeProcessedAfterClientReset");
    let response = request(
        &client,
        "GET",
        "http://127.0.0.1:8057/timeout-body",
        PhpArray::new(),
    );
    let mut stream = client.stream(vec![Arc::clone(&response)], None);

    response.get_status_code().unwrap();
    H::reset(&client);
    if let Some(item) = stream.next() {
        item.unwrap();
    }
}

/// `$start = hrtime(true)`, then `(hrtime(true) - $start) / 1E9`.
fn seconds(time: Instant) -> f64 {
    time.elapsed().as_secs_f64()
}

pub fn testPauseBeforeTheRequestIsSent<H: Harness>() {
    let client = H::get_http_client("testPauseBeforeTheRequestIsSent");

    let shortest = (0..5)
        .map(|_| {
            let time = Instant::now();
            let response = request(&client, "GET", "http://localhost:8057/", PhpArray::new());
            pause(&response, 0.1);
            assert_eq!(200, response.get_status_code().unwrap());
            seconds(time)
        })
        .fold(f64::INFINITY, f64::min);

    assert!(0.9 > shortest, "{shortest}");
}

pub fn testPauseLongerThanTimeout<H: Harness>() {
    let client = H::get_http_client("testPauseLongerThanTimeout");
    let response = request(
        &client,
        "GET",
        "http://localhost:8057/",
        options([("timeout", Value::Float(0.5))]),
    );

    let time = Instant::now();
    pause(&response, 1.0);
    assert_eq!(200, response.get_status_code().unwrap());
    let elapsed = seconds(time);
    assert!(0.9 <= elapsed, "{elapsed}");
}

pub fn testPauseDuringBodyLongerThanTimeout<H: Harness>() {
    let client = H::get_http_client("testPauseDuringBodyLongerThanTimeout");
    let response = request(
        &client,
        "GET",
        "http://localhost:8057/timeout-body",
        options([("timeout", Value::Float(0.3))]),
    );

    assert_eq!(200, response.get_status_code().unwrap());
    pause(&response, 0.8);
    assert_eq!("<1><2>", response.get_content(true).unwrap().to_string());
}

pub fn testPauseCountsTowardMaxDuration<H: Harness>() {
    let client = H::get_http_client("testPauseCountsTowardMaxDuration");
    let response = request(
        &client,
        "GET",
        "http://localhost:8057/",
        options([("max_duration", Value::Int(1))]),
    );

    let time = Instant::now();
    // The pause outlasts max_duration by far, so that a slow machine still sees max_duration first
    pause(&response, 30.0);

    let e = expect_exception(response.get_status_code(), TRANSPORT_EXCEPTION);
    let duration = seconds(time);
    assert_eq!(
        "Max duration was reached for \"http://localhost:8057/\".",
        e.message().to_string()
    );

    assert!(0.9 <= duration, "{duration}");
    assert!(30.0 > duration, "{duration}");
}

pub fn testTransferAfterPauseCountsTowardMaxDuration<H: Harness>() {
    let client = H::get_http_client("testTransferAfterPauseCountsTowardMaxDuration");
    let response = request(
        &client,
        "GET",
        "http://localhost:8057/timeout-long",
        options([("max_duration", Value::Float(1.5))]),
    );

    // The headers come after 1s, which is less than max_duration but far more than the 0.1s left after the pause
    pause(&response, 1.4);

    let e = expect_exception(response.get_status_code(), TRANSPORT_EXCEPTION);
    assert!(!e.is_a(TIMEOUT), "{e}");

    assert_eq!(
        200,
        request(&client, "GET", "http://localhost:8057/", PhpArray::new())
            .get_status_code()
            .unwrap()
    );
}

pub fn testPauseDoesNotDelayTheTimeoutOfOtherResponses<H: Harness>() {
    let client = H::get_http_client("testPauseDoesNotDelayTheTimeoutOfOtherResponses");
    let timeout = || options([("timeout", Value::Float(0.2))]);
    let paused = request(&client, "GET", "http://localhost:8057/", timeout());
    pause(&paused, 1.2);
    let idle = request(
        &client,
        "GET",
        "http://localhost:8057/timeout-body",
        timeout(),
    );

    let time = Instant::now();
    let mut timeouts = Vec::new();

    for item in client.stream(vec![Arc::clone(&paused), Arc::clone(&idle)], None) {
        let (response, chunk) = item.unwrap();
        if chunk.is_timeout().unwrap() {
            timeouts.push((response, seconds(time)));
        }
    }

    let [(response, elapsed)] = timeouts.as_slice() else {
        panic!("{} timeouts", timeouts.len());
    };
    assert!(same(&idle, response));
    assert!(1.0 > *elapsed, "{elapsed}");
    assert_eq!(200, paused.get_status_code().unwrap());
    let elapsed = seconds(time);
    assert!(1.1 <= elapsed, "{elapsed}");
}

const CANCELED: &str = "Response has been canceled.";

pub fn testGetContentThrowsWhenCanceledBeforeTheHeaders<H: Harness>() {
    let client = H::get_http_client("testGetContentThrowsWhenCanceledBeforeTheHeaders");
    let response = request(
        &client,
        "GET",
        "http://localhost:8057/timeout-body",
        PhpArray::new(),
    );
    response.cancel();

    let e = expect_exception(response.get_content(true), TRANSPORT_EXCEPTION);
    assert_eq!(CANCELED, e.message().to_string());
}

/// The `on_progress` closure of the tests that cancel the response from
/// it: `use (&$response, &$cancel)`.
#[derive(Default)]
pub struct CancelFromOnProgress {
    response: Mutex<Option<Weak<dyn ResponseInterface>>>,
    cancel: AtomicBool,
}

impl CancelFromOnProgress {
    /// `if ($cancel && $dlNow) { $cancel = false; $response->cancel(); }`.
    fn on_progress(&self, arguments: &[Value]) {
        let downloaded = arguments
            .first()
            .map_or(0, php2rs_compatibility_tools::value::numeric::int_cast);
        if 0 == downloaded || !self.cancel.swap(false, Ordering::SeqCst) {
            return;
        }
        let response = self
            .response
            .lock()
            .unwrap()
            .as_ref()
            .and_then(Weak::upgrade);
        if let Some(response) = response {
            response.cancel();
        }
    }

    /// The response to `/max-duration` once its headers are there, and the
    /// closure that cancels it after [`Self::arm()`].
    pub fn request(client: &impl HttpClientInterface) -> (Response, Arc<Self>) {
        let this = Arc::<Self>::default();
        let progress = Arc::clone(&this);
        let response = request(
            client,
            "GET",
            "http://localhost:8057/max-duration",
            options([
                ("max_duration", Value::Int(10)),
                (
                    "on_progress",
                    closure(move |arguments| {
                        progress.on_progress(arguments);
                        Ok(Value::Null)
                    }),
                ),
            ]),
        );
        *this.response.lock().unwrap() = Some(Arc::downgrade(&response));
        assert_eq!(200, response.get_status_code().unwrap());
        (response, this)
    }

    /// `$cancel = true`.
    pub fn arm(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }
}

pub fn testGetContentThrowsWhenCanceledDuringTheBody<H: Harness>() {
    let client = H::get_http_client("testGetContentThrowsWhenCanceledDuringTheBody");
    let (response, cancel) = CancelFromOnProgress::request(&client);
    cancel.arm();

    let e = expect_exception(response.get_content(true), TRANSPORT_EXCEPTION);
    assert_eq!(CANCELED, e.message().to_string());
}

pub fn testCancelingAResponseWhileStreamingKeepsStreamingTheOthers<H: Harness>() {
    let client = H::get_http_client("testCancelingAResponseWhileStreamingKeepsStreamingTheOthers");
    let kept = request(
        &client,
        "GET",
        "http://localhost:8057/chunked",
        PhpArray::new(),
    );
    let canceled = request(
        &client,
        "GET",
        "http://localhost:8057/timeout-body",
        PhpArray::new(),
    );

    for item in client.stream(vec![Arc::clone(&kept), Arc::clone(&canceled)], None) {
        let (response, chunk) = item.unwrap();
        if chunk.is_first().unwrap() && same(&response, &canceled) {
            response.cancel();
        }
    }

    assert_eq!(
        "Symfony is awesome!",
        kept.get_content(true).unwrap().to_string()
    );
    assert!(
        canceled
            .get_info(Some("canceled"))
            .identical(&Value::Bool(true))
    );
}

/// `['foo' => '0123456789', 'REQUEST_METHOD' => 'POST']`.
#[track_caller]
pub fn assert_posted(response: &Response) {
    let expected = assoc([("foo", s("0123456789")), ("REQUEST_METHOD", s("POST"))]);
    assert_eq!(expected, response.to_array(true).unwrap());
}

/// The pipe of `proc_open()` is a stream that is not seekable.
pub fn testPipeBody<H: Harness>() {
    let client = H::get_http_client("testPipeBody");

    let response = request(
        &client,
        "POST",
        "http://localhost:8057/post",
        options([("body", SocketEnd::with("foo=0123456789"))]),
    );

    assert_posted(&response);
}

pub fn testNoPrivateNetworkWithUserinfoAndRedirect<H: Harness<Client: 'static>>() {
    let client = H::get_http_client("testNoPrivateNetworkWithUserinfoAndRedirect");
    let client = NoPrivateNetworkHttpClient::new(client, Some(&["104.26.14.6/32"]), &[]);
    let response = request(
        &client,
        "GET",
        "http://foo:bar@localhost:8057/302/relative",
        PhpArray::new(),
    );

    let body = response.to_array(true).unwrap();
    assert_eq!("foo", text(at(&body, "PHP_AUTH_USER")));
    assert_eq!("http://localhost:8057/", info(&response, "url"));
}

/// `$response->getInfo($name)`, a string.
fn info(response: &Response, name: &str) -> String {
    text(&response.get_info(Some(name)))
}

pub fn testUserinfoFollowsRedirectsToTheSameOriginOnly<H: Harness<Client: 'static>>() {
    fn check(client: &impl HttpClientInterface) {
        // "/301" redirects to another origin when it gets the credentials, and "/302" redirects back when it doesn't
        let response = request(
            client,
            "GET",
            "http://foo:bar@localhost:8057/301",
            PhpArray::new(),
        );

        let body = response.to_array(true).unwrap();
        assert_eq!("foo", text(at(&body, "PHP_AUTH_USER")));
        assert_eq!("http://localhost:8057/", info(&response, "url"));
        assert_eq!("2", info(&response, "redirect_count"));
    }

    let client = H::get_http_client("testUserinfoFollowsRedirectsToTheSameOriginOnly");
    check(&client);
    check(&NoPrivateNetworkHttpClient::new(
        client,
        Some(&["104.26.14.6/32"]),
        &[],
    ));
}

/// The messages of the client's logger, for a client that has one, are in
/// `logs` (upstream sets it when the client is a `LoggerAwareInterface`).
pub fn testUserinfoIsNotReported<H: Harness>(client: &H::Client, logs: &TestLogger) {
    let progress_info: Arc<Mutex<Vec<String>>> = Arc::default();
    let progress = Arc::clone(&progress_info);
    let response = request(
        client,
        "GET",
        "http://foo:bar@localhost:8057/302/relative",
        options([(
            "on_progress",
            closure(move |arguments| {
                let Some(Value::Array(info)) = arguments.get(2) else {
                    panic!("the info of the response");
                };
                let urls = ["url", "original_url", "redirect_url"]
                    .into_iter()
                    .filter_map(|name| info.get(&name.into()).map(text));
                progress.lock().unwrap().extend(urls);
                Ok(Value::Null)
            }),
        )]),
    );

    let body = response.to_array(true).unwrap();
    assert_eq!("foo", text(at(&body, "PHP_AUTH_USER")));
    assert_eq!("http://localhost:8057/", info(&response, "url"));
    assert_eq!(
        "http://localhost:8057/302/relative",
        info(&response, "original_url")
    );

    let response = request(
        client,
        "GET",
        "http://foo:bar@localhost:8057/302/relative",
        options([("max_redirects", Value::Int(0))]),
    );

    assert_eq!(302, response.get_status_code().unwrap());
    assert_eq!("http://localhost:8057/", info(&response, "redirect_url"));

    let response = request(
        client,
        "GET",
        "http://foo:bar@localhost:8057/404",
        PhpArray::new(),
    );
    let e = expect_exception(response.get_content(true), CLIENT);
    assert_eq!(
        "HTTP/1.1 404 Not Found returned for \"http://localhost:8057/404\".",
        e.message().to_string()
    );

    let progress_info = progress_info.lock().unwrap();
    let logs = logs.logs.lock().unwrap();
    for reported in progress_info.iter().chain(logs.iter()) {
        assert!(!reported.contains("foo:bar"), "{reported}");
    }
}

pub fn testProxyDoesNotReceiveTheFragment<H: Harness>() {
    let client = H::get_http_client("testProxyDoesNotReceiveTheFragment");
    let get = |url: &str| {
        let proxy = options([("proxy", s("http://localhost:8057"))]);
        let response = request(&client, "GET", url, proxy);
        let body = response.to_array(true).unwrap();
        assert_eq!("http://localhost:8057/", text(at(&body, "REQUEST_URI")));
        response
    };

    let response = get("http://localhost:8057/#fragment");
    assert_eq!("http://localhost:8057/#fragment", info(&response, "url"));

    get("http://localhost:8057/302?location=http://localhost:8057/%23fragment");
}

/// The contracts' test server, with the route that symfony/symfony's has
/// and the released package has not (upstream skips the test there).
fn two_locations(request: &Request, output: &mut Output<'_>) -> io::Result<()> {
    if b"/302/two-locations" == request.target() {
        output.header(b"Location: /", true, 302);
        output.header(b"Location: /404", false, 302);
        return output.echo(b"");
    }
    web::index(request, output)
}

pub fn two_locations_server() -> Process {
    TestHttpServer::start_with(8067, two_locations).unwrap()
}

pub fn testRedirectToTheFirstLocation<H: Harness>() {
    let p = two_locations_server();
    let client = H::get_http_client("testRedirectToTheFirstLocation");
    let url = "http://localhost:8067/302/two-locations";

    let unfollowed = request(
        &client,
        "GET",
        url,
        options([("max_redirects", Value::Int(0))]),
    );
    let unfollowed_status = unfollowed.get_status_code();

    let followed = request(&client, "GET", url, PhpArray::new());
    let followed_status = followed.get_status_code();
    p.stop();

    assert_eq!(302, unfollowed_status.unwrap());
    assert_eq!("http://localhost:8067/", info(&unfollowed, "redirect_url"));
    assert_eq!(200, followed_status.unwrap());
    assert_eq!("http://localhost:8067/", info(&followed, "url"));
}

pub fn testWithOptionsKeepsTheQueryOfPreviousCalls<H: Harness>() {
    let query = |query: PhpArray| options([("query", Value::Array(query))]);
    let mut first = query(assoc([("a", s("a")), ("b", s("b"))]));
    first.insert("base_uri", s("http://localhost:8057/"));

    let client = H::get_http_client("testWithOptionsKeepsTheQueryOfPreviousCalls")
        .with_options(first)
        .and_then(|client| client.with_options(query(assoc([("b", s("c"))]))))
        .and_then(|client| client.with_options(options([("timeout", Value::Int(5))])))
        .unwrap();

    let body = request(&client, "GET", "/", PhpArray::new())
        .to_array(true)
        .unwrap();
    assert_eq!("/?b=c&a=a", text(at(&body, "REQUEST_URI")));
}

pub fn testWithOptionsKeepsTheQueryPairsOfPreviousCalls<H: Harness>() {
    let pairs = php_array![
        php_array!["a" => "a"],
        php_array!["a" => "b"],
        php_array!["c" => "c"],
    ];
    let client = H::get_http_client("testWithOptionsKeepsTheQueryPairsOfPreviousCalls")
        .with_options(php_array!["base_uri" => "http://localhost:8057/", "query" => pairs])
        .and_then(|client| client.with_options(php_array!["query" => php_array!["c" => "d"]]))
        .and_then(|client| client.with_options(php_array!["timeout" => 5]))
        .unwrap();

    let body = request(&client, "GET", "/", PhpArray::new())
        .to_array(true)
        .unwrap();
    assert_eq!("/?a=a&a=b&c=d", text(at(&body, "REQUEST_URI")));
}

pub fn testDestructingATracedResponseKeepsTheResolveOptionOfPendingRequests<
    H: Harness<Client: 'static>,
>() {
    let client =
        H::get_http_client("testDestructingATracedResponseKeepsTheResolveOptionOfPendingRequests");
    let client = TraceableHttpClient::new(client, None, None);

    let response = request(&client, "GET", "http://localhost:8057/", PhpArray::new());
    response.get_content(true).unwrap();

    let resolve = assoc([("symfony.invalid", s("127.0.0.1"))]);
    let pending = request(
        &client,
        "GET",
        "http://symfony.invalid:8057/",
        options([("resolve", Value::Array(resolve))]),
    );
    drop(response);

    assert_eq!(200, pending.get_status_code().unwrap());
}

/// Waits for the blocking call to time out after `stream()` gave a timeout
/// chunk, which counts toward the timeout.
fn assert_short_timeout(response: &Response) {
    let time = Instant::now();
    expect_exception(response.get_status_code(), TIMEOUT);
    let elapsed = seconds(time);
    assert!(0.4 > elapsed, "{elapsed}");
}

/// The chunks of a response that sends nothing for a long time.
fn stream_of_a_slow_response<H: Harness>(test_case: &str, stop: bool) {
    let client = H::get_http_client(test_case);
    let p = TestHttpServer::start(8067).unwrap();
    let response = request(
        &client,
        "GET",
        "http://localhost:8067/timeout-long",
        php_array!["timeout" => 0.5],
    );

    for item in client.stream(vec![Arc::clone(&response)], None) {
        assert!(item.unwrap().1.is_timeout().unwrap());
        if stop {
            break;
        }
        assert_short_timeout(&response);
    }
    if stop {
        assert_short_timeout(&response);
    }
    response.cancel();
    p.stop();
}

pub fn testTimeoutOnStreamCountsTowardTheTimeoutOfBlockingCalls<H: Harness>() {
    stream_of_a_slow_response::<H>(
        "testTimeoutOnStreamCountsTowardTheTimeoutOfBlockingCalls",
        false,
    );
}

pub fn testTimeoutOnStreamCountsTowardTheTimeoutOfBlockingCallsAfterBreak<H: Harness>() {
    stream_of_a_slow_response::<H>(
        "testTimeoutOnStreamCountsTowardTheTimeoutOfBlockingCallsAfterBreak",
        true,
    );
}

/// `new NoPrivateNetworkHttpClient($this->getHttpClient($testCase),
/// $subnets)`.
fn no_private_network<H: Harness<Client: 'static>>(
    test_case: &str,
    subnets: &[&str],
) -> NoPrivateNetworkHttpClient<H::Client> {
    NoPrivateNetworkHttpClient::new(H::get_http_client(test_case), Some(subnets), &[])
}

/// `expectException(TransportException::class)` with the message, around
/// a request and `getStatusCode()`.
#[track_caller]
fn assert_fails<C: HttpClientInterface>(client: &C, url: &str, options: PhpArray, message: &str) {
    let result = client
        .request("GET", url.as_bytes(), options)
        .and_then(|response| response.get_status_code());
    let e = expect_exception(result, TRANSPORT_EXCEPTION);
    assert_eq!(message, e.message().to_string());
}

pub fn testNoPrivateNetworkLetsTheClientDropCredentialsOnRedirects<H: Harness<Client: 'static>>() {
    let client = H::get_http_client("testNoPrivateNetworkLetsTheClientDropCredentialsOnRedirects")
        .with_options(php_array!["headers" => php_array!["Cookie" => "a=b"]])
        .unwrap();
    let scopes = vec![("http://localhost:8057/".to_owned(), PhpArray::new())];
    let client = ScopingHttpClient::new(client, scopes, None).unwrap();
    let client = NoPrivateNetworkHttpClient::new(client, Some(&["10.0.0.0/8"]), &[])
        .with_options(php_array!["auth_bearer" => "SECRET"])
        .unwrap();

    let response = request(
        &client,
        "GET",
        "http://127.0.0.1:8057/301/proxy",
        PhpArray::new(),
    );
    let body = response.to_array(true).unwrap();

    assert_eq!("http://localhost:8057/", info(&response, "url"));
    assert_eq!("1", info(&response, "redirect_count"));
    assert!(!has(&body, "HTTP_AUTHORIZATION"));
    assert!(!has(&body, "HTTP_COOKIE"));
}

pub fn testNoPrivateNetworkSendsStreamBodiesAgainOnRedirects<H: Harness<Client: 'static>>() {
    let body = crate::php::php_temp("skipped foo=0123456789", 8);

    let client = no_private_network::<H>(
        "testNoPrivateNetworkSendsStreamBodiesAgainOnRedirects",
        &["10.0.0.0/8"],
    );
    let response = request(
        &client,
        "POST",
        "http://localhost:8057/307",
        php_array!["body" => Value::Resource(body)],
    );

    assert_posted(&response);
}

pub fn testNoPrivateNetworkBlocksRedirectsBeforeConnecting<H: Harness<Client: 'static>>() {
    let client = no_private_network::<H>(
        "testNoPrivateNetworkBlocksRedirectsBeforeConnecting",
        &["10.0.0.0/8", "127.0.0.2/32"],
    );

    assert_fails(
        &client,
        "http://127.0.0.1:8057/302?location=http://127.0.0.2:8057/",
        PhpArray::new(),
        "Host \"127.0.0.2\" is blocked for \"http://127.0.0.2:8057/\".",
    );
}

pub fn testNoPrivateNetworkChecksHostNamesBehindAProxy<H: Harness<Client: 'static>>() {
    let client = no_private_network::<H>(
        "testNoPrivateNetworkChecksHostNamesBehindAProxy",
        &["127.0.0.1/32"],
    );

    assert_fails(
        &client,
        "http://localhost:8057/",
        php_array!["proxy" => "http://127.0.0.2:8057"],
        "Host \"localhost\" is blocked for \"http://localhost:8057/\".",
    );
}

/// `$calls` of a `pre_connect` callback, and the callback.
pub fn pre_connect_calls() -> (Arc<Mutex<Vec<PhpArray>>>, Value) {
    let calls: Arc<Mutex<Vec<PhpArray>>> = Arc::default();
    let log = Arc::clone(&calls);
    let callback = closure(move |arguments| {
        log.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(PhpArray::list(arguments.iter().cloned()));
        Ok(Value::Null)
    });
    (calls, callback)
}

/// `assertSame($expected, $calls)`.
#[track_caller]
pub fn assert_calls(expected: &[PhpArray], calls: &Mutex<Vec<PhpArray>>) {
    let calls = calls.lock().unwrap_or_else(PoisonError::into_inner);
    assert_eq!(expected, calls.as_slice());
}

pub fn testPreConnect<H: Harness>() {
    let client = H::get_http_client("testPreConnect");
    let (calls, pre_connect) = pre_connect_calls();

    let url = "http://localhost:8057/302?location=http://127.0.0.1:8057/";
    let response = request(
        &client,
        "GET",
        url,
        php_array![
            "resolve" => php_array!["localhost" => "127.0.0.1"],
            "extra" => php_array!["pre_connect" => pre_connect],
        ],
    );

    assert_eq!(200, response.get_status_code().unwrap());
    assert_calls(
        &[
            php_array!["127.0.0.1", "localhost", 8057, url],
            php_array!["127.0.0.1", "127.0.0.1", 8057, "http://127.0.0.1:8057/"],
        ],
        &calls,
    );
}

pub fn testPreConnectPreventsTheConnection<H: Harness>() {
    let client = H::get_http_client("testPreConnectPreventsTheConnection");
    let pre_connect = closure(|arguments| {
        if Some(&Value::Int(8067)) == arguments.get(2) {
            return Err(Exception::transport(format!(
                "Blocked {}:8067.",
                text(&arguments[0])
            )));
        }
        Ok(Value::Null)
    });

    assert_fails(
        &client,
        "http://localhost:8057/302?location=http://127.0.0.1:8067/",
        php_array![
            "resolve" => php_array!["localhost" => "127.0.0.1"],
            "extra" => php_array!["pre_connect" => pre_connect],
        ],
        "Blocked 127.0.0.1:8067.",
    );
}

pub fn testPreConnectWithProxy<H: Harness>() {
    let client = H::get_http_client("testPreConnectWithProxy");
    let (calls, log) = pre_connect_calls();
    let pre_connect = closure(move |arguments| {
        call(&log, arguments)?;
        if "127.0.0.1" == text(&arguments[0]) {
            return Err(Exception::transport("Blocked."));
        }
        Ok(Value::Null)
    });

    assert_fails(
        &client,
        "http://example.com/",
        php_array![
            "proxy" => "http://127.0.0.1:8057",
            "resolve" => php_array!["example.com" => "104.26.14.6"],
            "extra" => php_array!["pre_connect" => pre_connect],
        ],
        "Blocked.",
    );

    assert_calls(
        &[
            php_array!["104.26.14.6", "example.com", 80, "http://example.com/"],
            php_array!["127.0.0.1", "127.0.0.1", 8057, "http://example.com/"],
        ],
        &calls,
    );
}

pub fn testPreConnectMaxRedirects<H: Harness>() {
    let client = H::get_http_client("testPreConnectMaxRedirects");
    let url = "http://localhost:8057/301/proxy";

    let response = request(
        &client,
        "GET",
        url,
        php_array![
            "max_redirects" => 0,
            "extra" => php_array!["pre_connect_max_redirects" => 1],
        ],
    );

    assert_eq!(301, response.get_status_code().unwrap());

    let response = request(
        &client,
        "GET",
        url,
        php_array![
            "max_redirects" => 0,
            "extra" => php_array![
                "pre_connect" => closure(|_| Ok(Value::Null)),
                "pre_connect_max_redirects" => 1,
            ],
        ],
    );

    assert_eq!(200, response.get_status_code().unwrap());
    assert_eq!("1", info(&response, "redirect_count"));
}

pub fn testPreConnectIsNotCalledForRedirectsThatAreNotFollowed<H: Harness>() {
    let client = H::get_http_client("testPreConnectIsNotCalledForRedirectsThatAreNotFollowed");
    let (calls, pre_connect) = pre_connect_calls();

    let url = "http://localhost:8057/302?location=http://foo.example:8057/";
    let response = request(
        &client,
        "GET",
        url,
        php_array![
            "max_redirects" => 0,
            "resolve" => php_array!["localhost" => "127.0.0.1"],
            "extra" => php_array!["pre_connect" => pre_connect],
        ],
    );

    assert_eq!(302, response.get_status_code().unwrap());
    assert_eq!("http://foo.example:8057/", info(&response, "redirect_url"));
    assert_calls(&[php_array!["127.0.0.1", "localhost", 8057, url]], &calls);
}

/// The method and the status of a redirect that keeps the body.
pub const KEPT_BODIES: [(&str, i64); 8] = [
    ("PUT", 301),
    ("PUT", 302),
    ("PUT", 307),
    ("PUT", 308),
    ("PATCH", 301),
    ("PATCH", 302),
    ("DELETE", 301),
    ("DELETE", 302),
];

pub fn testBodyIsKeptWhenRedirectingNonPostRequests<H: Harness>() {
    for (method, status) in KEPT_BODIES {
        let client = H::get_http_client("testBodyIsKeptWhenRedirectingNonPostRequests");
        let response = request(
            &client,
            method,
            &format!(
                "http://localhost:8057/custom?status={status}&headers[]=Location%3A%20%2Fpost"
            ),
            php_array!["json" => php_array!["abc" => "def"]],
        );
        let body = response.to_array(true).unwrap();

        assert_eq!(method, text(at(&body, "REQUEST_METHOD")));
        assert_eq!("def", text(at(&body, "abc")), "{method} {status}");
        assert_eq!("application/json", text(at(&body, "content-type")));
    }
}
