//! Port of Symfony\Contracts\HttpClient\Test\HttpClientTestCase.php: the
//! reference tests every `HttpClientInterface` implementation runs.
//!
//! A client's test file implements [`Harness`] and calls these functions
//! from its own `#[test]` functions, which carry the names the parity
//! manifest claims. The tests talk to the test server, which runs one
//! request at a time as `php -S` does, so they run one at a time
//! ([`set_up`] holds a lock). They run as upstream's CI does, with no
//! proxy variable in `$_SERVER`.
//!
//! PHP throws from a response's destructor; Rust cannot, so where a test
//! relies on it, it calls [`Harness::destruct`] where PHP's destructor
//! would run. PHP generators given as a body are [`generator`].
//!
//! Upstream: symfony/http-client-contracts Test/HttpClientTestCase.php

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_http_client::callback::Callback;
use php2rs_rustfony_http_client::http_client_trait::{BodyCallback, set_env_var, set_server_var};
use php2rs_rustfony_http_client::{Chunk, Exception, HttpClientInterface, Response};
use symfony_http_client_contracts::test::test_http_server::TestHttpServer;

use crate::php::{assoc, at, list, s};

pub const TRANSPORT: &str =
    "Symfony\\Contracts\\HttpClient\\Exception\\TransportExceptionInterface";
pub const CLIENT: &str = "Symfony\\Contracts\\HttpClient\\Exception\\ClientExceptionInterface";
pub const REDIRECTION: &str =
    "Symfony\\Contracts\\HttpClient\\Exception\\RedirectionExceptionInterface";
pub const TIMEOUT: &str = "Symfony\\Contracts\\HttpClient\\Exception\\TimeoutExceptionInterface";

/// What a client's test class provides.
pub trait Harness {
    /// The client class.
    type Client: HttpClientInterface;

    /// `getHttpClient($testCase)`.
    fn get_http_client(test_case: &str) -> Self::Client;

    /// What PHP's destructor does when the last reference to `response`
    /// goes away.
    fn destruct(response: Response) -> Result<(), Exception>;

    /// `$client->reset()`.
    fn reset(client: &Self::Client);

    /// The sizes of `$client->multi->handlesActivity` and
    /// `->openHandles`, which upstream reads by reflection.
    fn client_state(client: &Self::Client) -> (usize, usize);
}

/// Port 8058: `native_wrapper_test` serves its recorded answers there, and
/// tests that need nothing to listen there (a network error) take this
/// lock too, so the two never run at the same time.
pub fn port_8058() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `setUpBeforeClass()`: starts the test server once; the guard keeps the
/// tests one at a time.
pub fn set_up() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    static STARTED: OnceLock<()> = OnceLock::new();
    let guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    STARTED.get_or_init(|| {
        for name in [
            "http_proxy",
            "HTTP_PROXY",
            "all_proxy",
            "ALL_PROXY",
            "https_proxy",
            "HTTPS_PROXY",
            "no_proxy",
            "NO_PROXY",
        ] {
            set_server_var(name, None);
            set_env_var(name, None);
        }
        TestHttpServer::start(8057).expect("the test server starts");
    });
    wait_for_the_server();
    guard
}

/// Waits until the test server is free. It answers one request at a time,
/// and a script of the previous test can still sleep: a test with a short
/// timeout would then fail.
fn wait_for_the_server() {
    let answer = TcpStream::connect("127.0.0.1:8057").and_then(|mut stream| {
        stream.set_read_timeout(Some(Duration::from_secs(10)))?;
        stream.write_all(b"HEAD / HTTP/1.0\r\n\r\n")?;
        stream.read_to_end(&mut Vec::new())
    });
    assert!(answer.is_ok(), "the test server is not free: {answer:?}");
}

/// Whether this machine has an IPv6 loopback; when not, a test that needs
/// one skips with a note on stderr.
pub fn ipv6_loopback() -> bool {
    let available = std::net::TcpListener::bind("[::1]:0").is_ok();
    if !available {
        eprintln!("skipped: this machine has no IPv6 loopback");
    }
    available
}

/// Whether connections to a non-routable address hang as on an open
/// network; a sandbox that answers them in place of the target makes the
/// connect timeout untestable, and the test skips with a note on stderr.
fn blackhole_hangs(address: &str) -> bool {
    let Ok(address) = address.parse() else {
        return false;
    };
    let hangs = std::net::TcpStream::connect_timeout(&address, Duration::from_millis(300))
        .is_err_and(|e| {
            matches!(
                e.kind(),
                std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
            )
        });
    if !hangs {
        eprintln!("skipped: this network answers connections to {address}");
    }
    hangs
}

/// A PHP generator closure given as a body: it yields these pieces.
pub fn generator(pieces: &[&str]) -> Value {
    let mut pieces: Vec<Vec<u8>> = pieces.iter().map(|p| p.as_bytes().to_vec()).collect();
    pieces.reverse();
    // normalizeBody() skips empty pieces of an iterator.
    BodyCallback::object(move |_| {
        while let Some(piece) = pieces.pop() {
            if !piece.is_empty() {
                return Ok(piece);
            }
        }
        Ok(Vec::new())
    })
}

/// A PHP closure.
pub fn closure(f: impl Fn(&[Value]) -> Result<Value, Exception> + Send + Sync + 'static) -> Value {
    Callback::object(f)
}

/// `$this->expectException($class)` around one call.
#[track_caller]
pub fn expect_exception<T: std::fmt::Debug>(
    result: Result<T, Exception>,
    class: &str,
) -> Exception {
    match result {
        Ok(value) => panic!("{class} expected, got {value:?}"),
        Err(e) => {
            assert!(
                e.is_a(class),
                "{class} expected, got {} ({})",
                e.class(),
                e.message()
            );
            e
        }
    }
}

/// `assertSame($a, $b)` for responses.
pub fn same(a: &Response, b: &Response) -> bool {
    std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b))
}

pub fn options<const N: usize>(entries: [(&str, Value); N]) -> PhpArray {
    assoc(entries)
}

pub fn text(value: &Value) -> String {
    value.to_php_string().map_or_else(String::new, |s| {
        String::from_utf8_lossy(s.as_bytes()).into_owned()
    })
}

fn strings(value: &Value) -> Vec<String> {
    match value {
        Value::Array(array) => array.values().map(text).collect(),
        other => panic!("not an array: {}", other.debug_type()),
    }
}

fn info_strings(response: &Response, name: &str) -> Vec<String> {
    strings(&response.get_info(Some(name)))
}

/// Drains `$client->stream($responses, $timeout)`, giving the last pair or
/// the first error.
fn drain<C: HttpClientInterface>(
    client: &C,
    responses: Vec<Response>,
    timeout: Option<f64>,
) -> Result<Option<(Response, Chunk)>, Exception> {
    let mut last = None;
    for item in client.stream(responses, timeout) {
        last = Some(item?);
    }
    Ok(last)
}

pub fn request<C: HttpClientInterface>(
    client: &C,
    method: &str,
    url: &str,
    options: PhpArray,
) -> Response {
    client
        .request(method, url.as_bytes(), options)
        .expect("request() succeeds")
}

pub fn testGetRequest<H: Harness>() {
    let client = H::get_http_client("testGetRequest");
    let data = php2rs_compatibility_tools::value::object::StdClass::object(PhpArray::new());
    let response = request(
        &client,
        "GET",
        "http://localhost:8057",
        options([
            ("headers", Value::Array(assoc([("Foo", s("baR"))]))),
            ("user_data", data.clone()),
        ]),
    );

    assert_eq!(
        Vec::<String>::new(),
        strings(&response.get_info(Some("response_headers")))
    );
    assert!(at(response.get_info(None).as_array().unwrap(), "user_data").identical(&data));
    assert_eq!(200, response.get_status_code().unwrap());

    let info = response.get_info(None);
    let info = info.as_array().unwrap();
    assert!(at(info, "error").is_null());
    assert!(at(info, "redirect_count").identical(&Value::Int(0)));
    let headers = strings(at(info, "response_headers"));
    assert_eq!("HTTP/1.1 200 OK", headers[0]);
    assert_eq!("Host: localhost:8057", headers[1]);
    assert_eq!("http://localhost:8057/", text(at(info, "url")));

    let headers = response.get_headers(true).unwrap();
    assert_eq!("localhost:8057", strings(at(&headers, "host"))[0]);
    assert_eq!(
        vec!["application/json"],
        strings(at(&headers, "content-type"))
    );

    let content = response.get_content(true).unwrap();
    let body = php2rs_compatibility_tools::value::json::decode_assoc(content.as_bytes(), 512, true)
        .unwrap();
    let array = response.to_array(true).unwrap();
    assert!(body.identical(&Value::Array(array.clone())));

    assert_eq!("HTTP/1.1", text(at(&array, "SERVER_PROTOCOL")));
    assert_eq!("/", text(at(&array, "REQUEST_URI")));
    assert_eq!("GET", text(at(&array, "REQUEST_METHOD")));
    assert_eq!("localhost:8057", text(at(&array, "HTTP_HOST")));
    assert_eq!("baR", text(at(&array, "HTTP_FOO")));

    let response = request(
        &client,
        "GET",
        "http://localhost:8057/length-broken",
        PhpArray::new(),
    );
    expect_exception(response.get_content(true), TRANSPORT);
}

pub fn testHeadRequest<H: Harness>() {
    let client = H::get_http_client("testHeadRequest");
    let response = request(
        &client,
        "HEAD",
        "http://localhost:8057/head",
        options([
            ("headers", Value::Array(assoc([("Foo", s("baR"))]))),
            (
                "user_data",
                php2rs_compatibility_tools::value::object::StdClass::object(PhpArray::new()),
            ),
            ("buffer", Value::Bool(false)),
        ]),
    );

    assert_eq!(
        Vec::<String>::new(),
        info_strings(&response, "response_headers")
    );
    assert_eq!(200, response.get_status_code().unwrap());

    let headers = info_strings(&response, "response_headers");
    assert_eq!("HTTP/1.1 200 OK", headers[0]);
    assert_eq!("Host: localhost:8057", headers[1]);

    let headers = response.get_headers(true).unwrap();
    assert_eq!("localhost:8057", strings(at(&headers, "host"))[0]);
    assert_eq!(
        vec!["application/json"],
        strings(at(&headers, "content-type"))
    );
    assert!(
        0 < text(
            &at(&headers, "content-length")
                .as_array()
                .unwrap()
                .values()
                .next()
                .cloned()
                .unwrap()
        )
        .parse::<i64>()
        .unwrap()
    );

    assert_eq!(b"", response.get_content(true).unwrap().as_bytes());
}

pub fn testNonBufferedGetRequest<H: Harness>() {
    let client = H::get_http_client("testNonBufferedGetRequest");
    let response = request(
        &client,
        "GET",
        "http://localhost:8057",
        options([
            ("buffer", Value::Bool(false)),
            ("headers", Value::Array(assoc([("Foo", s("baR"))]))),
        ]),
    );

    let body = response.to_array(true).unwrap();
    assert_eq!("baR", text(at(&body, "HTTP_FOO")));

    expect_exception(response.get_content(true), TRANSPORT);
}

pub fn testBufferSink<H: Harness>() {
    let sink = php2rs_compatibility_tools::value::stream::fopen(b"php://temp", b"w+")
        .unwrap()
        .unwrap();
    let client = H::get_http_client("testBufferSink");
    let response = request(
        &client,
        "GET",
        "http://localhost:8057",
        options([
            ("buffer", Value::Resource(sink.clone())),
            ("headers", Value::Array(assoc([("Foo", s("baR"))]))),
        ]),
    );

    let body = response.to_array(true).unwrap();
    assert_eq!("baR", text(at(&body, "HTTP_FOO")));

    php2rs_compatibility_tools::value::stream::rewind(&sink).unwrap();
    let sink = php2rs_compatibility_tools::value::stream::stream_get_contents(&sink, None, -1)
        .unwrap()
        .unwrap();
    assert_eq!(sink, response.get_content(true).unwrap());
}

pub fn testConditionalBuffering<H: Harness>() {
    let client = H::get_http_client("testConditionalBuffering");
    let response = request(&client, "GET", "http://localhost:8057", PhpArray::new());
    let first = response.get_content(true).unwrap();
    let second = response.get_content(true).unwrap();

    assert_eq!(first, second);

    let response = request(
        &client,
        "GET",
        "http://localhost:8057",
        options([("buffer", closure(|_| Ok(Value::Bool(false))))]),
    );
    response.get_content(true).unwrap();

    expect_exception(response.get_content(true), TRANSPORT);
}

pub fn testReentrantBufferCallback<H: Harness>() {
    let client = H::get_http_client("testReentrantBufferCallback");

    let slot: Arc<Mutex<Option<Response>>> = Arc::default();
    let inner = Arc::clone(&slot);
    let response = request(
        &client,
        "GET",
        "http://localhost:8057",
        options([(
            "buffer",
            closure(move |_| {
                if let Some(response) = inner.lock().unwrap().as_ref() {
                    response.cancel();
                }
                Ok(Value::Bool(true))
            }),
        )]),
    );
    *slot.lock().unwrap() = Some(Arc::clone(&response));

    assert_eq!(200, response.get_status_code().unwrap());

    expect_exception(response.get_content(true), TRANSPORT);
    slot.lock().unwrap().take();
}

pub fn testThrowingBufferCallback<H: Harness>() {
    let client = H::get_http_client("testThrowingBufferCallback");

    let response = request(
        &client,
        "GET",
        "http://localhost:8057",
        options([(
            "buffer",
            closure(|_| Err(Exception::other("Exception", "Boo."))),
        )]),
    );

    assert_eq!(200, response.get_status_code().unwrap());

    let e = expect_exception(response.get_content(true), TRANSPORT);
    assert!(text(&Value::String(e.message().clone())).contains("Boo"));
}

pub fn testUnsupportedOption<H: Harness>() {
    let client = H::get_http_client("testUnsupportedOption");

    expect_exception(
        client.request(
            "GET",
            b"http://localhost:8057",
            options([("capture_peer_cert", Value::Float(1.0))]),
        ),
        "InvalidArgumentException",
    );
}

pub fn testHttpVersion<H: Harness>() {
    let client = H::get_http_client("testHttpVersion");
    let response = request(
        &client,
        "GET",
        "http://localhost:8057",
        options([("http_version", Value::Float(1.0))]),
    );

    assert_eq!(200, response.get_status_code().unwrap());
    assert_eq!(
        "HTTP/1.0 200 OK",
        info_strings(&response, "response_headers")[0]
    );

    let body = response.to_array(true).unwrap();

    assert_eq!("HTTP/1.0", text(at(&body, "SERVER_PROTOCOL")));
    assert_eq!("GET", text(at(&body, "REQUEST_METHOD")));
    assert_eq!("/", text(at(&body, "REQUEST_URI")));
}

pub fn testChunkedEncoding<H: Harness>() {
    let client = H::get_http_client("testChunkedEncoding");
    let response = request(
        &client,
        "GET",
        "http://localhost:8057/chunked",
        PhpArray::new(),
    );

    assert_eq!(
        vec!["chunked"],
        strings(at(
            &response.get_headers(true).unwrap(),
            "transfer-encoding"
        ))
    );
    assert_eq!(
        b"Symfony is awesome!",
        response.get_content(true).unwrap().as_bytes()
    );

    let response = request(
        &client,
        "GET",
        "http://localhost:8057/chunked-broken",
        PhpArray::new(),
    );

    expect_exception(response.get_content(true), TRANSPORT);
}

pub fn testClientError<H: Harness>() {
    let client = H::get_http_client("testClientError");
    let response = request(&client, "GET", "http://localhost:8057/404", PhpArray::new());

    // $client->stream($response)->valid()
    drop(client.stream(vec![Arc::clone(&response)], None).next());

    assert!(
        response
            .get_info(Some("http_code"))
            .identical(&Value::Int(404))
    );

    expect_exception(response.get_headers(true), CLIENT);
    expect_exception(response.get_content(true), CLIENT);

    assert_eq!(404, response.get_status_code().unwrap());
    assert_eq!(
        vec!["application/json"],
        strings(at(&response.get_headers(false).unwrap(), "content-type"))
    );
    assert_ne!(0, response.get_content(false).unwrap().as_bytes().len());

    let response = request(&client, "GET", "http://localhost:8057/404", PhpArray::new());

    let result: Result<(), Exception> = (|| {
        for item in client.stream(vec![response], None) {
            let (_, chunk) = item?;
            assert!(chunk.is_first()?);
        }
        Ok(())
    })();
    expect_exception(result, CLIENT);
}

pub fn testIgnoreErrors<H: Harness>() {
    let client = H::get_http_client("testIgnoreErrors");
    let response = request(&client, "GET", "http://localhost:8057/404", PhpArray::new());

    assert_eq!(404, response.get_status_code().unwrap());
}

pub fn testDnsError<H: Harness>() {
    let client = H::get_http_client("testDnsError");
    let response = request(
        &client,
        "GET",
        "http://localhost:8057/301/bad-tld",
        PhpArray::new(),
    );

    expect_exception(response.get_status_code(), TRANSPORT);
    expect_exception(response.get_status_code(), TRANSPORT);

    let response = request(
        &client,
        "GET",
        "http://localhost:8057/301/bad-tld",
        PhpArray::new(),
    );

    let mut last: Option<(Response, Chunk)> = None;
    let result: Result<(), Exception> = (|| {
        for item in client.stream(vec![Arc::clone(&response)], None) {
            last = Some(item?);
        }
        Ok(())
    })();
    let e = expect_exception(result, TRANSPORT);
    // The pair the failing iteration gives is the response and its error
    // chunk.
    let (r, chunk) = last.unwrap_or_else(|| {
        let response = e
            .response()
            .cloned()
            .unwrap_or_else(|| Arc::clone(&response));
        let chunk: Chunk = Arc::new(php2rs_rustfony_http_client::chunk::ErrorChunk::error(
            0,
            e.clone(),
        ));
        (response, chunk)
    });
    assert!(same(&response, &r));
    assert!(chunk.get_error().is_some());

    expect_exception(drain(&client, vec![response], None), TRANSPORT);
}

pub fn testInlineAuth<H: Harness>() {
    let client = H::get_http_client("testInlineAuth");
    let response = request(
        &client,
        "GET",
        "http://foo:bar%3Dbar@localhost:8057",
        PhpArray::new(),
    );

    let body = response.to_array(true).unwrap();

    assert_eq!("foo", text(at(&body, "PHP_AUTH_USER")));
    assert_eq!("bar=bar", text(at(&body, "PHP_AUTH_PW")));
}

pub fn testBadRequestBody<H: Harness>() {
    let client = H::get_http_client("testBadRequestBody");

    // static function () { yield []; }
    let body = Callback::object(|_| Ok(Value::Array(PhpArray::new())));
    let result = client
        .request("POST", b"http://localhost:8057/", options([("body", body)]))
        .and_then(|response| response.get_status_code());
    expect_exception(result, TRANSPORT);
}

pub fn test304<H: Harness>() {
    let client = H::get_http_client("test304");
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
    assert_eq!(b"", response.get_content(false).unwrap().as_bytes());
}

const REDIRECT_HEADERS: [&str; 6] = [
    "HTTP/1.1 301 Moved Permanently",
    "Location: http://127.0.0.1:8057/302",
    "Content-Type: application/json",
    "HTTP/1.1 302 Found",
    "Location: http://localhost:8057/",
    "Content-Type: application/json",
];

fn filtered(response: &Response, skip_gzip: bool) -> Vec<String> {
    info_strings(response, "response_headers")
        .into_iter()
        .filter(|h| ["HTTP", "Loca", "Cont"].contains(&h.get(..4).unwrap_or_default()))
        .filter(|h| !skip_gzip || h != "Content-Encoding: gzip")
        .collect()
}

pub fn testRedirects<H: Harness>(headers: PhpArray) {
    let client = H::get_http_client("testRedirects");
    let response = request(
        &client,
        "POST",
        "http://localhost:8057/301",
        options([
            ("auth_basic", s("foo:bar")),
            ("headers", Value::Array(headers)),
            ("body", generator(&["foo=bar"])),
        ]),
    );

    let body = response.to_array(true).unwrap();
    assert_eq!("GET", text(at(&body, "REQUEST_METHOD")));
    assert_eq!("Basic Zm9vOmJhcg==", text(at(&body, "HTTP_AUTHORIZATION")));
    assert_eq!(
        "http://localhost:8057/",
        text(&response.get_info(Some("url")))
    );

    assert!(
        response
            .get_info(Some("redirect_count"))
            .identical(&Value::Int(2))
    );
    assert!(response.get_info(Some("redirect_url")).is_null());

    let mut expected: Vec<String> = REDIRECT_HEADERS.iter().map(ToString::to_string).collect();
    expected.push("HTTP/1.1 200 OK".to_owned());
    expected.push("Content-Type: application/json".to_owned());

    assert_eq!(expected, filtered(&response, true));
}

pub fn testInvalidRedirect<H: Harness>() {
    let client = H::get_http_client("testInvalidRedirect");
    let response = request(
        &client,
        "GET",
        "http://localhost:8057/301/invalid",
        PhpArray::new(),
    );

    assert_eq!(301, response.get_status_code().unwrap());
    assert_eq!(
        vec!["//?foo=bar"],
        strings(at(&response.get_headers(false).unwrap(), "location"))
    );
    assert!(
        response
            .get_info(Some("redirect_count"))
            .identical(&Value::Int(0))
    );
    assert!(response.get_info(Some("redirect_url")).is_null());

    expect_exception(response.get_headers(true), REDIRECTION);
}

pub fn testRelativeRedirects<H: Harness>() {
    let client = H::get_http_client("testRelativeRedirects");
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

pub fn testRedirect307<H: Harness>() {
    let client = H::get_http_client("testRedirect307");

    let response = request(
        &client,
        "POST",
        "http://localhost:8057/307",
        options([
            ("body", generator(&["foo=bar"])),
            ("max_redirects", Value::Int(0)),
        ]),
    );

    assert_eq!(307, response.get_status_code().unwrap());

    let response = request(
        &client,
        "POST",
        "http://localhost:8057/307",
        options([("body", s("foo=bar"))]),
    );

    let body = response.to_array(true).unwrap();

    assert!(Value::Array(body).identical(&Value::Array(assoc([
        ("foo", s("bar")),
        ("REQUEST_METHOD", s("POST"))
    ]))));
}

pub fn testMaxRedirects<H: Harness>() {
    let client = H::get_http_client("testMaxRedirects");
    let response = request(
        &client,
        "GET",
        "http://localhost:8057/301",
        options([
            ("max_redirects", Value::Int(1)),
            ("auth_basic", s("foo:bar")),
        ]),
    );

    expect_exception(response.get_headers(true), REDIRECTION);

    assert_eq!(302, response.get_status_code().unwrap());
    assert!(
        response
            .get_info(Some("redirect_count"))
            .identical(&Value::Int(1))
    );
    assert_eq!(
        "http://localhost:8057/",
        text(&response.get_info(Some("redirect_url")))
    );

    let expected: Vec<String> = REDIRECT_HEADERS.iter().map(ToString::to_string).collect();
    assert_eq!(expected, filtered(&response, false));
}

pub fn testStream<H: Harness>() {
    let client = H::get_http_client("testStream");

    let response = request(&client, "GET", "http://localhost:8057", PhpArray::new());
    let mut result = Vec::new();
    let mut last = None;

    for item in client.stream(vec![Arc::clone(&response)], None) {
        let (r, chunk) = item.unwrap();
        if chunk.is_timeout().unwrap() {
            result.push("t");
        } else if chunk.is_last().unwrap() {
            result.push("l");
        } else if chunk.is_first().unwrap() {
            result.push("f");
        }
        last = Some(r);
    }

    assert!(same(&response, &last.unwrap()));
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

pub fn testAddToStream<H: Harness>() {
    let client = H::get_http_client("testAddToStream");

    let r1 = request(&client, "GET", "http://localhost:8057", PhpArray::new());
    let mut r2: Option<Response> = None;

    let mut completed: Vec<Response> = Vec::new();

    let mut pool = vec![Arc::clone(&r1)];

    while !pool.is_empty() {
        let chunks = client.stream(std::mem::take(&mut pool), None);

        for item in chunks {
            let (r, chunk) = item.unwrap();
            if !chunk.is_last().unwrap() {
                continue;
            }

            if same(&r1, &r) {
                let response = request(&client, "GET", "http://localhost:8057", PhpArray::new());
                r2 = Some(Arc::clone(&response));
                pool.push(response);
            }

            completed.push(r);
        }
    }

    assert_eq!(2, completed.len());
    assert!(same(&r1, &completed[0]));
    assert!(same(&r2.unwrap(), &completed[1]));
}

fn steps_callback() -> (Value, Arc<Mutex<Vec<Vec<Value>>>>) {
    let steps: Arc<Mutex<Vec<Vec<Value>>>> = Arc::default();
    let inner = Arc::clone(&steps);
    let callback = closure(move |state| {
        inner.lock().unwrap().push(state.to_vec());
        Ok(Value::Null)
    });
    (callback, steps)
}

pub fn testOnProgress<H: Harness>() {
    let client = H::get_http_client("testOnProgress");
    let (on_progress, steps) = steps_callback();
    let response = request(
        &client,
        "POST",
        "http://localhost:8057/post",
        options([
            (
                "headers",
                Value::Array(assoc([("Content-Length", Value::Int(14))])),
            ),
            ("body", s("foo=0123456789")),
            ("on_progress", on_progress),
        ]),
    );

    let body = response.to_array(true).unwrap();

    assert!(Value::Array(body).identical(&Value::Array(assoc([
        ("foo", s("0123456789")),
        ("REQUEST_METHOD", s("POST"))
    ]))));
    let steps = steps.lock().unwrap();
    assert!(steps[0][0].identical(&Value::Int(0)) && steps[0][1].identical(&Value::Int(0)));
    let last = steps.last().unwrap();
    assert!(last[0].identical(&Value::Int(57)) && last[1].identical(&Value::Int(57)));
    assert_eq!(
        "http://localhost:8057/post",
        text(at(steps[0][2].as_array().unwrap(), "url"))
    );
}

fn post_body() -> Value {
    Value::Array(assoc([("foo", s("bar")), ("REQUEST_METHOD", s("POST"))]))
}

pub fn testPostJson<H: Harness>() {
    let client = H::get_http_client("testPostJson");

    let response = request(
        &client,
        "POST",
        "http://localhost:8057/post",
        options([("json", Value::Array(assoc([("foo", s("bar"))])))]),
    );

    let mut body = response.to_array(true).unwrap();

    assert!(text(at(&body, "content-type")).contains("json"));
    body.remove(&Key::from("content-type"));
    assert!(Value::Array(body).identical(&post_body()));
}

pub fn testPostArray<H: Harness>() {
    let client = H::get_http_client("testPostArray");

    let response = request(
        &client,
        "POST",
        "http://localhost:8057/post",
        options([("body", Value::Array(assoc([("foo", s("bar"))])))]),
    );

    assert!(Value::Array(response.to_array(true).unwrap()).identical(&post_body()));
}

fn digits_body() -> Value {
    Value::Array(assoc([
        ("foo", s("0123456789")),
        ("REQUEST_METHOD", s("POST")),
    ]))
}

pub fn testPostResource<H: Harness>() {
    let client = H::get_http_client("testPostResource");

    let h = php2rs_compatibility_tools::value::stream::fopen(b"php://temp", b"w+")
        .unwrap()
        .unwrap();
    php2rs_compatibility_tools::value::stream::fwrite(&h, b"foo=0123456789").unwrap();
    php2rs_compatibility_tools::value::stream::rewind(&h).unwrap();

    let response = request(
        &client,
        "POST",
        "http://localhost:8057/post",
        options([("body", Value::Resource(h))]),
    );

    assert!(Value::Array(response.to_array(true).unwrap()).identical(&digits_body()));
}

pub fn testPostCallback<H: Harness>() {
    let client = H::get_http_client("testPostCallback");

    let response = request(
        &client,
        "POST",
        "http://localhost:8057/post",
        options([("body", generator(&["foo", "", "=", "0123456789"]))]),
    );

    assert!(Value::Array(response.to_array(true).unwrap()).identical(&digits_body()));
}

pub fn testCancel<H: Harness>() {
    let client = H::get_http_client("testCancel");
    let response = request(
        &client,
        "GET",
        "http://localhost:8057/timeout-header",
        PhpArray::new(),
    );

    response.cancel();
    expect_exception(response.get_headers(true), TRANSPORT);
}

pub fn testInfoOnCanceledResponse<H: Harness>() {
    let client = H::get_http_client("testInfoOnCanceledResponse");

    let response = request(
        &client,
        "GET",
        "http://localhost:8057/timeout-header",
        PhpArray::new(),
    );

    assert!(
        response
            .get_info(Some("canceled"))
            .identical(&Value::Bool(false))
    );
    response.cancel();
    assert!(
        response
            .get_info(Some("canceled"))
            .identical(&Value::Bool(true))
    );
}

pub fn testCancelInStream<H: Harness>() {
    let client = H::get_http_client("testCancelInStream");
    let response = request(&client, "GET", "http://localhost:8057/404", PhpArray::new());

    for item in client.stream(vec![Arc::clone(&response)], None) {
        item.unwrap();
        response.cancel();
    }

    expect_exception(drain(&client, vec![response], None), TRANSPORT);
}

fn throw_on_progress(error: Exception) -> Value {
    closure(move |arguments| {
        if 0 < arguments
            .first()
            .map_or(0, php2rs_compatibility_tools::value::numeric::int_cast)
        {
            return Err(error.clone());
        }
        Ok(Value::Null)
    })
}

pub fn testOnProgressCancel<H: Harness>() {
    let client = H::get_http_client("testOnProgressCancel");
    let response = request(
        &client,
        "GET",
        "http://localhost:8057/timeout-body",
        options([(
            "on_progress",
            throw_on_progress(Exception::other("Exception", "Aborting the request.")),
        )]),
    );

    let e = expect_exception(drain(&client, vec![Arc::clone(&response)], None), TRANSPORT);
    assert_eq!(
        b"Aborting the request.",
        e.previous().unwrap().message().as_bytes()
    );

    assert!(!response.get_info(Some("error")).is_null());
    expect_exception(response.get_content(true), TRANSPORT);
}

pub fn testOnProgressError<H: Harness>() {
    let client = H::get_http_client("testOnProgressError");
    let response = request(
        &client,
        "GET",
        "http://localhost:8057/timeout-body",
        options([(
            "on_progress",
            throw_on_progress(Exception::other("Error", "BUG.")),
        )]),
    );

    let e = expect_exception(drain(&client, vec![Arc::clone(&response)], None), "Error");
    assert_eq!(b"BUG.", e.message().as_bytes());

    assert!(!response.get_info(Some("error")).is_null());
    expect_exception(response.get_content(true), TRANSPORT);
}

pub fn testResolve<H: Harness>() {
    let client = H::get_http_client("testResolve");
    let response = request(
        &client,
        "GET",
        "http://symfony.com:8057/",
        options([(
            "resolve",
            Value::Array(assoc([("symfony.com", s("127.0.0.1"))])),
        )]),
    );

    assert_eq!(200, response.get_status_code().unwrap());
    assert_eq!(
        200,
        request(&client, "GET", "http://symfony.com:8057/", PhpArray::new())
            .get_status_code()
            .unwrap()
    );

    drop(response);
    let response = request(
        &client,
        "GET",
        "http://symfony.com:8057/",
        options([("timeout", Value::Int(1))]),
    );
    expect_exception(H::destruct(response), TRANSPORT);
}

pub fn testIdnResolve<H: Harness>() {
    let client = H::get_http_client("testIdnResolve");

    let host = "0-------------------------------------------------------------0.com";
    let response = request(
        &client,
        "GET",
        &format!("http://{host}:8057/"),
        options([("resolve", Value::Array(assoc([(host, s("127.0.0.1"))])))]),
    );

    assert_eq!(200, response.get_status_code().unwrap());

    let response = request(
        &client,
        "GET",
        "http://Bücher.example:8057/",
        options([(
            "resolve",
            Value::Array(assoc([("xn--bcher-kva.example", s("127.0.0.1"))])),
        )]),
    );

    assert_eq!(200, response.get_status_code().unwrap());
}

pub fn testIPv6Resolve<H: Harness>() {
    if !ipv6_loopback() {
        return;
    }
    TestHttpServer::start(-8087).unwrap();

    let client = H::get_http_client("testIPv6Resolve");
    let response = request(
        &client,
        "GET",
        "http://symfony.com:8087/",
        options([("resolve", Value::Array(assoc([("symfony.com", s("::1"))])))]),
    );

    assert_eq!(200, response.get_status_code().unwrap());
}

pub fn testNotATimeout<H: Harness>() {
    let client = H::get_http_client("testNotATimeout");
    let response = request(
        &client,
        "GET",
        "http://localhost:8057/timeout-header",
        options([("timeout", Value::Float(0.9))]),
    );
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(200, response.get_status_code().unwrap());
}

pub fn testTimeoutOnAccess<H: Harness>() {
    let client = H::get_http_client("testTimeoutOnAccess");
    let response = request(
        &client,
        "GET",
        "http://localhost:8057/timeout-header",
        options([("timeout", Value::Float(0.1))]),
    );

    expect_exception(response.get_headers(true), TRANSPORT);
}

pub fn testTimeoutIsNotAFatalError<H: Harness>() {
    std::thread::sleep(Duration::from_millis(300)); // wait for the previous test to release the server
    let client = H::get_http_client("testTimeoutIsNotAFatalError");
    let response = request(
        &client,
        "GET",
        "http://localhost:8057/timeout-body",
        options([("timeout", Value::Float(0.25))]),
    );

    let mut e = expect_exception(response.get_content(true), TIMEOUT);

    let mut i = 0;
    while i < 10 {
        match response.get_content(true) {
            Ok(content) => {
                assert_eq!(b"<1><2>", content.as_bytes());
                break;
            }
            Err(error) if error.is_a(TIMEOUT) => e = error,
            Err(error) => panic!("{error}"),
        }
        i += 1;
    }

    assert!(10 != i, "{e}");
}

pub fn testTimeoutOnStream<H: Harness>() {
    let client = H::get_http_client("testTimeoutOnStream");
    let response = request(
        &client,
        "GET",
        "http://localhost:8057/timeout-body",
        PhpArray::new(),
    );

    assert_eq!(200, response.get_status_code().unwrap());

    let mut result = Vec::new();

    for item in client.stream(vec![Arc::clone(&response)], Some(0.2)) {
        let (_, chunk) = item.unwrap();
        if chunk.is_timeout().unwrap() {
            result.push("t".to_owned());
        } else {
            result.push(text(&Value::String(chunk.get_content().unwrap())));
        }
    }

    assert_eq!(vec!["<1>", "t"], result);

    if let Some(item) = client.stream(vec![Arc::clone(&response)], None).next() {
        let (r, chunk) = item.unwrap();
        assert_eq!(b"<2>", chunk.get_content().unwrap().as_bytes());
        assert_eq!(b"<1><2>", r.get_content(true).unwrap().as_bytes());

        return;
    }

    panic!("The response should have completed");
}

pub fn testUncheckedTimeoutThrows<H: Harness>() {
    let client = H::get_http_client("testUncheckedTimeoutThrows");
    let response = request(
        &client,
        "GET",
        "http://localhost:8057/timeout-body",
        PhpArray::new(),
    );

    expect_exception(drain(&client, vec![response], Some(0.1)), TRANSPORT);
}

pub fn testTimeoutOnInitialize<H: Harness>() {
    let p1 = TestHttpServer::start(8067).unwrap();
    let p2 = TestHttpServer::start(8077).unwrap();

    let client = H::get_http_client("testTimeoutOnInitialize");
    let start = Instant::now();
    let timeout = || options([("timeout", Value::Float(0.25))]);
    let responses = vec![
        request(
            &client,
            "GET",
            "http://localhost:8067/timeout-header",
            timeout(),
        ),
        request(
            &client,
            "GET",
            "http://localhost:8077/timeout-header",
            timeout(),
        ),
        request(
            &client,
            "GET",
            "http://localhost:8067/timeout-header",
            timeout(),
        ),
        request(
            &client,
            "GET",
            "http://localhost:8077/timeout-header",
            timeout(),
        ),
    ];

    let results: Vec<_> = responses.iter().map(|r| r.get_content(true)).collect();
    drop(responses);
    let duration = start.elapsed().as_secs_f64();
    p1.stop();
    p2.stop();

    for result in results {
        expect_exception(result, TRANSPORT);
    }
    assert!(1.0 > duration, "{duration}");
}

pub fn testTimeoutOnDestruct<H: Harness>() {
    let p1 = TestHttpServer::start(8067).unwrap();
    let p2 = TestHttpServer::start(8077).unwrap();

    let client = H::get_http_client("testTimeoutOnDestruct");
    let start = Instant::now();
    let timeout = || options([("timeout", Value::Float(0.25))]);
    let mut responses = vec![
        request(
            &client,
            "GET",
            "http://localhost:8067/timeout-header",
            timeout(),
        ),
        request(
            &client,
            "GET",
            "http://localhost:8077/timeout-header",
            timeout(),
        ),
        request(
            &client,
            "GET",
            "http://localhost:8067/timeout-header",
            timeout(),
        ),
        request(
            &client,
            "GET",
            "http://localhost:8077/timeout-header",
            timeout(),
        ),
    ];

    // unset($response): PHP's destructor throws.
    let mut results = Vec::new();
    while !responses.is_empty() {
        results.push(H::destruct(responses.remove(0)));
    }
    let duration = start.elapsed().as_secs_f64();
    p1.stop();
    p2.stop();

    for result in results {
        expect_exception(result, TRANSPORT);
    }
    assert!(1.0 > duration, "{duration}");
}

pub fn testTimeoutWithActiveConcurrentStream<H: Harness>() {
    let p1 = TestHttpServer::start(8067).unwrap();
    let p2 = TestHttpServer::start(8077).unwrap();

    let client = H::get_http_client("testTimeoutWithActiveConcurrentStream");
    let streaming_response = request(
        &client,
        "GET",
        "http://localhost:8067/max-duration",
        PhpArray::new(),
    );
    let blocking_response = request(
        &client,
        "GET",
        "http://localhost:8077/timeout-body",
        options([("timeout", Value::Float(0.25))]),
    );

    assert_eq!(200, streaming_response.get_status_code().unwrap());
    assert_eq!(200, blocking_response.get_status_code().unwrap());

    let result = blocking_response.get_content(true);
    p1.stop();
    p2.stop();
    expect_exception(result, TRANSPORT);
}

pub fn testDestruct<H: Harness>() {
    let client = H::get_http_client("testDestruct");

    let start = Instant::now();
    drop(request(
        &client,
        "GET",
        "http://localhost:8057/timeout-long",
        PhpArray::new(),
    ));
    drop(client);
    let duration = start.elapsed().as_secs_f64();

    assert!(1.0 < duration, "{duration}");
    assert!(4.0 > duration, "{duration}");
}

pub fn testGetContentAfterDestruct<H: Harness>() {
    let client = H::get_http_client("testGetContentAfterDestruct");

    let response = request(&client, "GET", "http://localhost:8057/404", PhpArray::new());
    let e = expect_exception(H::destruct(response), CLIENT);
    let body = e.response().unwrap().to_array(false).unwrap();
    assert_eq!("GET", text(at(&body, "REQUEST_METHOD")));
}

pub fn testGetEncodedContentAfterDestruct<H: Harness>() {
    let client = H::get_http_client("testGetEncodedContentAfterDestruct");

    let response = request(
        &client,
        "GET",
        "http://localhost:8057/404-gzipped",
        PhpArray::new(),
    );
    let e = expect_exception(H::destruct(response), CLIENT);
    assert_eq!(
        b"some text",
        e.response().unwrap().get_content(false).unwrap().as_bytes()
    );
}

/// `$_SERVER[$name] = $value`, unset again when dropped (PHP's
/// `finally`).
struct ServerVar(&'static str);

impl ServerVar {
    fn set(name: &'static str, value: &str) -> Self {
        set_server_var(name, Some(value));
        Self(name)
    }
}

impl Drop for ServerVar {
    fn drop(&mut self) {
        set_server_var(self.0, None);
    }
}

fn assert_proxied(body: &PhpArray) {
    assert_eq!("localhost:8057", text(at(body, "HTTP_HOST")));
    let uri = text(at(body, "REQUEST_URI"));
    assert!(
        uri == "http://localhost:8057/" || uri == "http://127.0.0.1:8057/",
        "{uri}"
    );
}

pub fn testProxy<H: Harness>() {
    let client = H::get_http_client("testProxy");
    let response = request(
        &client,
        "GET",
        "http://localhost:8057/",
        options([("proxy", s("http://localhost:8057"))]),
    );

    assert_proxied(&response.to_array(true).unwrap());

    let response = request(
        &client,
        "GET",
        "http://localhost:8057/",
        options([("proxy", s("http://foo:b%3Dar@localhost:8057"))]),
    );

    let body = response.to_array(true).unwrap();
    assert_eq!(
        "Basic Zm9vOmI9YXI=",
        text(at(&body, "HTTP_PROXY_AUTHORIZATION"))
    );

    {
        let _server_var = ServerVar::set("http_proxy", "http://localhost:8057");
        let response = request(&client, "GET", "http://localhost:8057/", PhpArray::new());
        assert_proxied(&response.to_array(true).unwrap());
    }

    let response = request(
        &client,
        "GET",
        "http://localhost:8057/301/proxy",
        options([("proxy", s("http://localhost:8057"))]),
    );

    assert_proxied(&response.to_array(true).unwrap());
}

pub fn testNoProxy<H: Harness>() {
    let _server_var = ServerVar::set("no_proxy", "example.com, localhost");

    {
        let client = H::get_http_client("testNoProxy");
        let response = request(
            &client,
            "GET",
            "http://localhost:8057/",
            options([("proxy", s("http://localhost:8057"))]),
        );

        let body = response.to_array(true).unwrap();

        assert_eq!("HTTP/1.1", text(at(&body, "SERVER_PROTOCOL")));
        assert_eq!("/", text(at(&body, "REQUEST_URI")));
        assert_eq!("GET", text(at(&body, "REQUEST_METHOD")));
    }
}

pub fn testAutoEncodingRequest<H: Harness>() {
    let client = H::get_http_client("testAutoEncodingRequest");
    let response = request(&client, "GET", "http://localhost:8057", PhpArray::new());

    assert_eq!(200, response.get_status_code().unwrap());

    let headers = response.get_headers(true).unwrap();

    assert_eq!(vec!["Accept-Encoding"], strings(at(&headers, "vary")));
    assert!(strings(at(&headers, "content-encoding"))[0].contains("gzip"));

    let body = response.to_array(true).unwrap();

    assert!(text(at(&body, "HTTP_ACCEPT_ENCODING")).contains("gzip"));
}

pub fn testBaseUri<H: Harness>() {
    let client = H::get_http_client("testBaseUri");
    let response = request(
        &client,
        "GET",
        "../404",
        options([("base_uri", s("http://localhost:8057/abc/"))]),
    );

    assert_eq!(404, response.get_status_code().unwrap());
    assert_eq!(
        vec!["application/json"],
        strings(at(&response.get_headers(false).unwrap(), "content-type"))
    );
}

pub fn testQuery<H: Harness>() {
    let client = H::get_http_client("testQuery");
    let response = request(
        &client,
        "GET",
        "http://localhost:8057/?a=a",
        options([("query", Value::Array(assoc([("b", s("b"))])))]),
    );

    let body = response.to_array(true).unwrap();
    assert_eq!("GET", text(at(&body, "REQUEST_METHOD")));
    assert_eq!("/?a=a&b=b", text(at(&body, "REQUEST_URI")));
}

pub fn testInformationalResponse<H: Harness>() {
    let client = H::get_http_client("testInformationalResponse");
    let response = request(&client, "GET", "http://localhost:8057/103", PhpArray::new());

    assert_eq!(
        b"Here the body",
        response.get_content(true).unwrap().as_bytes()
    );
    assert_eq!(200, response.get_status_code().unwrap());
}

pub fn testInformationalResponseStream<H: Harness>() {
    let client = H::get_http_client("testInformationalResponseStream");
    let response = request(&client, "GET", "http://localhost:8057/103", PhpArray::new());

    let chunks: Vec<Chunk> = client
        .stream(vec![Arc::clone(&response)], None)
        .map(|item| item.unwrap().1)
        .collect();

    let (status, headers) = chunks[0].get_informational_status().unwrap().unwrap();
    assert_eq!(103, status);
    assert_eq!(
        vec![
            "</style.css>; rel=preload; as=style",
            "</script.js>; rel=preload; as=script"
        ],
        crate::php::strings(at(&headers, "link"))
    );
    assert!(chunks[1].is_first().unwrap());
    assert_eq!(
        b"Here the body",
        chunks[2].get_content().unwrap().as_bytes()
    );
    assert!(chunks[3].is_last().unwrap());
    assert!(chunks[3].get_informational_status().unwrap().is_none());

    let headers = response.get_headers(true).unwrap();
    assert_eq!(
        vec!["date", "content-length"],
        headers
            .keys()
            .map(|k| match k {
                Key::Int(i) => i.to_string(),
                Key::Str(name) => name.to_string(),
            })
            .collect::<Vec<_>>()
    );
    assert!(
        crate::php::strings(&response.get_info(Some("response_headers")))
            .contains(&"Link: </style.css>; rel=preload; as=style".to_owned())
    );
}

pub fn testUserlandEncodingRequest<H: Harness>() {
    let client = H::get_http_client("testUserlandEncodingRequest");
    let response = request(
        &client,
        "GET",
        "http://localhost:8057",
        options([(
            "headers",
            Value::Array(assoc([("Accept-Encoding", s("gzip"))])),
        )]),
    );

    let headers = response.get_headers(true).unwrap();

    assert_eq!(vec!["Accept-Encoding"], strings(at(&headers, "vary")));
    assert!(strings(at(&headers, "content-encoding"))[0].contains("gzip"));

    let body = response.get_content(true).unwrap();
    assert_eq!(0x1f, body.as_bytes()[0]);

    let mut decoded = Vec::new();
    std::io::Read::read_to_end(
        &mut flate2::read::GzDecoder::new(body.as_bytes()),
        &mut decoded,
    )
    .unwrap();
    let body = php2rs_compatibility_tools::value::json::decode_assoc(&decoded, 512, true).unwrap();
    assert_eq!(
        "gzip",
        text(at(body.as_array().unwrap(), "HTTP_ACCEPT_ENCODING"))
    );
}

pub fn testGzipBroken<H: Harness>() {
    let client = H::get_http_client("testGzipBroken");
    let response = request(
        &client,
        "GET",
        "http://localhost:8057/gzip-broken",
        PhpArray::new(),
    );

    expect_exception(response.get_content(true), TRANSPORT);
}

pub fn testMaxDuration<H: Harness>() {
    let client = H::get_http_client("testMaxDuration");
    let response = request(
        &client,
        "GET",
        "http://localhost:8057/max-duration",
        options([("max_duration", Value::Float(0.1))]),
    );

    let start = Instant::now();

    if let Err(e) = response.get_content(true) {
        assert!(e.is_a(TRANSPORT), "{e}");
    }

    let duration = start.elapsed().as_secs_f64();

    assert!(10.0 > duration, "{duration}");
}

pub fn testMaxConnectDurationInfo<H: Harness>() {
    let client = H::get_http_client("testMaxConnectDurationInfo");
    let response = request(
        &client,
        "GET",
        "http://localhost:8057/",
        options([("max_connect_duration", Value::Float(10.0))]),
    );

    assert!(
        response
            .get_info(Some("max_connect_duration"))
            .identical(&Value::Float(10.0))
    );
    assert_eq!(200, response.get_status_code().unwrap());
}

pub fn testMaxConnectDuration<H: Harness>() {
    if !blackhole_hangs("10.255.255.1:80") {
        return;
    }
    let client = H::get_http_client("testMaxConnectDuration");

    let response = request(
        &client,
        "GET",
        "http://10.255.255.1/",
        options([
            ("max_connect_duration", Value::Float(0.1)),
            ("timeout", Value::Int(10)),
        ]),
    );

    let start = Instant::now();

    expect_exception(response.get_headers(true), TRANSPORT);

    let duration = start.elapsed().as_secs_f64();

    assert!(
        2.0 > duration,
        "Should timeout much faster than the 10s timeout option"
    );
    assert!(
        0.05 < duration,
        "Should take at least some time before timing out"
    );
}

pub fn testBindToPort<H: Harness>() {
    let client = H::get_http_client("testBindToPort");
    let response = request(
        &client,
        "GET",
        "http://localhost:8057",
        options([("bindto", s("127.0.0.1:9876"))]),
    );
    response.get_status_code().unwrap();

    let vars = response.to_array(true).unwrap();

    assert_eq!("127.0.0.1", text(at(&vars, "REMOTE_ADDR")));
    assert_eq!("9876", text(at(&vars, "REMOTE_PORT")));
}

pub fn testBindToPortV6<H: Harness>() {
    if !ipv6_loopback() {
        return;
    }
    TestHttpServer::start(-8087).unwrap();

    let client = H::get_http_client("testBindToPortV6");
    let response = request(
        &client,
        "GET",
        "http://[::1]:8087",
        options([("bindto", s("[::1]:9876"))]),
    );
    response.get_status_code().unwrap();

    let vars = response.to_array(true).unwrap();

    assert_eq!("::1", text(at(&vars, "REMOTE_ADDR")));
    assert_eq!("9876", text(at(&vars, "REMOTE_PORT")));
}

pub fn testWithOptions<H: Harness>() {
    let client = H::get_http_client("testWithOptions");
    let client2 = client
        .with_options(options([("base_uri", s("http://localhost:8057/"))]))
        .unwrap();

    let response = request(&client2, "GET", "/", PhpArray::new());
    assert_eq!(200, response.get_status_code().unwrap());
}

/// `[[]]` and `[["Content-Length: 7"]]` of `testRedirects`.
pub fn redirect_headers(with_length: bool) -> PhpArray {
    if with_length {
        list([s("Content-Length: 7")])
    } else {
        PhpArray::new()
    }
}
