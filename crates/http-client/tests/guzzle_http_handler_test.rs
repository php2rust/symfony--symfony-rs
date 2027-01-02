//! The tests of GuzzleHttpHandlerTest.php at symfony/http-client
//! 020afd9d29ab335de99ba997346a900f8f983d5f.
//!
//! `$handler($request, $options)` is [`GuzzleHttpHandler::invoke`]; Guzzle
//! requests and responses are the `guzzle-psr7` types, and a promise's
//! value is the one of [`guzzle::php::response_value()`]. The spy `\stdClass` of
//! `makeHandler()` is a [`Spy`] behind a mutex. PHP closures that capture
//! by reference capture an `Arc<Mutex<_>>`. The anonymous
//! `DecoratorTrait` client of
//! `testWaitingFromACallbackDoesNotConsumeASecondStream` is
//! [`CountingClient`]. `\ReflectionMethod` on `buildSymfonyOptions` is
//! [`GuzzleHttpHandler::build_symfony_options`]. The curl extension is
//! always there (`CurlHttpClient` is ported), so the
//! `#[RequiresPhpExtension('curl')]` tests run.
//!
//! Upstream: symfony/http-client Tests/GuzzleHttpHandlerTest.php

use std::any::Any;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::{env, fs, process, time};

use guzzle::TransferStats;
use guzzle::client::Client;
use guzzle::exception::{CONNECT_EXCEPTION, REQUEST_EXCEPTION, as_transfer_exception};
use guzzle::handler_stack::HandlerStack;
use guzzle::php::{as_request, as_response};
use guzzle_promises::exception::{REJECTION_EXCEPTION, instance_of};
use guzzle_promises::promise_interface::{PromiseRef, State, callback};
use guzzle_psr7::pump_stream::PumpStream;
use guzzle_psr7::utils::{self, StreamSource};
use guzzle_psr7::{Request, Response as GuzzleResponse};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_http_client::callback::{self as http_callback, Callback};
use php2rs_rustfony_http_client::chunk::DataChunk;
use php2rs_rustfony_http_client::contracts::ResponseInterface;
use php2rs_rustfony_http_client::guzzle_http_handler::{StreamObject, TransferStatsObject};
use php2rs_rustfony_http_client::uri_template_http_client::Expander;
use php2rs_rustfony_http_client::{
    Chunk, Exception, GuzzleHttpHandler, HttpClientInterface, MockBody, MockHttpClient,
    MockResponse, Response, ResponseFactory, ResponseStream, Returned, UriTemplateHttpClient,
};
use psr_http_message::{MessageInterface, RequestInterface as _, ResponseInterface as _};
use rstest::rstest;
use symfony_http_client_contracts::STREAM_CRYPTO_METHOD_TLSV1_3_CLIENT;

use crate::recorder::{Log, sent_header};
use crate::unknown_size_stream::UnknownSizeStream;

const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\HttpClient\\Exception\\TransportException";

/// PHP's `CURLOPT_*` values used here.
const CURLOPT_BUFFERSIZE: i64 = 98;
const CURLOPT_CAINFO: i64 = 10065;
const CURLOPT_SSL_VERIFYPEER: i64 = 64;
const CURLOPT_LOW_SPEED_LIMIT: i64 = 19;
const CURLOPT_VERBOSE: i64 = 41;
const CURLOPT_PINNEDPUBLICKEY: i64 = 10230;
const CURLOPT_MAXREDIRS: i64 = 68;
const CURLOPT_SSL_CIPHER_LIST: i64 = 10083;
const CURLOPT_REFERER: i64 = 10016;
const CURLOPT_CERTINFO: i64 = 172;
const CURLOPT_PROTOCOLS: i64 = 181;
const CURLOPT_REDIR_PROTOCOLS: i64 = 182;
const CURLOPT_PROTOCOLS_STR: i64 = 10318;
const CURLOPT_REDIR_PROTOCOLS_STR: i64 = 10319;
const CURLPROTO_HTTP: i64 = 1;
const CURLPROTO_HTTPS: i64 = 2;

/// The spy `\stdClass`: the last request's method, URL and options.
#[derive(Default)]
struct Spy {
    method: Option<String>,
    url: Option<String>,
    options: Option<PhpArray>,
}

type SharedSpy = Arc<Mutex<Spy>>;

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A response factory callable of `makeHandler()`.
type Factory = fn() -> Arc<MockResponse>;

fn default_response() -> Arc<MockResponse> {
    MockResponse::new(
        "{\"ok\":true}",
        php_array![
            "http_code" => 200,
            "response_headers" => Value::Array(php_array!["content-type: application/json"]),
        ],
    )
}

/// `makeHandler($responseFactory)`: a handler on a spy `MockHttpClient`.
fn make_handler(response_factory: Option<Factory>) -> (GuzzleHttpHandler, SharedSpy) {
    make_url_handler(move |_| response_factory.map_or_else(default_response, |f| f()))
}

/// [`make_handler`] for a response factory that reads the URL.
fn make_url_handler(
    response_factory: impl Fn(&str) -> Arc<MockResponse> + Send + Sync + 'static,
) -> (GuzzleHttpHandler, SharedSpy) {
    let spy: SharedSpy = Arc::default();
    let recorder = Arc::clone(&spy);
    let client =
        MockHttpClient::with_factory(ResponseFactory::callback(move |method, url, options| {
            let mut spy = lock(&recorder);
            spy.method = Some(method.to_owned());
            spy.url = Some(String::from_utf8_lossy(url).into_owned());
            spy.options = Some(options.clone());
            Ok(Returned::from(response_factory(&String::from_utf8_lossy(
                url,
            ))))
        }));
    (handler(client), spy)
}

fn handler(client: impl HttpClientInterface + 'static) -> GuzzleHttpHandler {
    GuzzleHttpHandler::new(Some(Arc::new(client)), true).unwrap()
}

fn mock(responses: Vec<Arc<MockResponse>>) -> MockHttpClient {
    MockHttpClient::with_factory(ResponseFactory::sequence(
        responses.into_iter().map(Into::into),
    ))
}

fn mock_response(body: &str, info: PhpArray) -> Arc<MockResponse> {
    MockResponse::new(body, info)
}

fn request(method: &str, uri: &str) -> Request {
    Request::new(method.as_bytes(), uri, &PhpArray::new(), None, b"1.1").unwrap()
}

fn request_with(
    uri: &str,
    headers: &PhpArray,
    body: Option<StreamSource>,
    version: &[u8],
) -> Request {
    Request::new(b"GET", uri, headers, body, version).unwrap()
}

/// `$promise->wait()` of a fulfilled promise: the response.
fn wait(promise: &PromiseRef) -> GuzzleResponse {
    let value = promise.wait(true).unwrap();
    as_response(&value).unwrap().clone()
}

fn body(response: &GuzzleResponse) -> String {
    String::from_utf8_lossy(response.get_body().to_php_string().unwrap().as_bytes()).into_owned()
}

fn text(value: &Value) -> String {
    value.to_php_string().map_or_else(String::new, |s| {
        String::from_utf8_lossy(s.as_bytes()).into_owned()
    })
}

/// `$spy->options[$key]`, or null.
fn option(spy: &SharedSpy, key: &str) -> Value {
    lock(spy)
        .options
        .as_ref()
        .and_then(|o| o.get(&Key::from(key)).cloned())
        .unwrap_or_default()
}

fn has_option(spy: &SharedSpy, key: &str) -> bool {
    lock(spy)
        .options
        .as_ref()
        .is_some_and(|o| o.contains_key(&Key::from(key)))
}

/// `$spy->options['normalized_headers'][$name] ?? []`, as strings.
fn normalized(spy: &SharedSpy, name: &str) -> Vec<String> {
    match option(spy, "normalized_headers") {
        Value::Array(headers) => match headers.get(&Key::from(name)) {
            Some(Value::Array(lines)) => lines.values().map(text).collect(),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

fn has_normalized(spy: &SharedSpy, name: &str) -> bool {
    match option(spy, "normalized_headers") {
        Value::Array(headers) => headers.contains_key(&Key::from(name)),
        _ => false,
    }
}

/// `$spy->options['extra']['curl'] ?? []`.
fn extra_curl(spy: &SharedSpy) -> PhpArray {
    match option(spy, "extra") {
        Value::Array(extra) => match extra.get(&Key::from("curl")) {
            Some(Value::Array(curl)) => curl.clone(),
            _ => PhpArray::new(),
        },
        _ => PhpArray::new(),
    }
}

fn curl_options(entries: &[(i64, Value)]) -> PhpArray {
    let mut curl = PhpArray::new();
    for (key, value) in entries {
        curl.insert(Key::Int(*key), value.clone());
    }
    php_array!["curl" => Value::Array(curl)]
}

/// Sends a GET request to `https://example.com/` with `options` and waits.
fn send(handler: &GuzzleHttpHandler, options: &PhpArray) -> GuzzleResponse {
    wait(
        &handler
            .invoke(&request("GET", "https://example.com/"), options)
            .unwrap(),
    )
}

fn temp_path(prefix: &str) -> std::path::PathBuf {
    static COUNTER: AtomicI64 = AtomicI64::new(0);
    env::temp_dir().join(format!(
        "{prefix}{}-{}",
        process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ))
}

/// A PHP closure that records its calls.
fn recorder() -> (Value, Arc<Mutex<Vec<Value>>>) {
    let calls: Arc<Mutex<Vec<Value>>> = Arc::default();
    let record = Arc::clone(&calls);
    let closure = Callback::object(move |arguments| {
        lock(&record).push(arguments.first().cloned().unwrap_or_default());
        Ok(Value::Null)
    });
    (closure, calls)
}

fn call_method(value: &Value, method: &str) -> Value {
    value
        .as_object()
        .unwrap()
        .call_method(method, &[])
        .unwrap()
        .unwrap()
}

fn same_value(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Object(a), Value::Object(b)) => {
            php2rs_compatibility_tools::value::value::same_object(a, b)
        }
        _ => false,
    }
}

#[test]
fn testBasicGetRequest() {
    let (handler, _) = make_handler(None);
    let promise = handler
        .invoke(&request("GET", "https://example.com/foo"), &PhpArray::new())
        .unwrap();

    let response = promise.wait(true).unwrap();
    let response = as_response(&response).unwrap();
    assert_eq!(200, response.get_status_code());
}

#[test]
fn testMethodAndUrlAreForwarded() {
    let (handler, spy) = make_handler(None);

    wait(
        &handler
            .invoke(
                &request("DELETE", "https://example.com/resource/42"),
                &PhpArray::new(),
            )
            .unwrap(),
    );

    assert_eq!(Some("DELETE".to_owned()), lock(&spy).method);
    assert_eq!(
        Some("https://example.com/resource/42".to_owned()),
        lock(&spy).url
    );
}

#[test]
fn testRequestHeadersAreForwarded() {
    let (handler, spy) = make_handler(None);

    let request = request_with(
        "https://example.com/",
        &php_array!["X-Custom-Header" => "my-value"],
        None,
        b"1.1",
    );
    wait(&handler.invoke(&request, &PhpArray::new()).unwrap());

    // MockHttpClient normalises headers into normalized_headers as "Name: value" strings.
    assert!(normalized(&spy, "x-custom-header").contains(&"X-Custom-Header: my-value".to_owned()));
}

#[test]
fn testGuzzleHeadersOptionMergesWithRequestHeaders() {
    let (handler, spy) = make_handler(None);

    let request = request_with(
        "https://example.com/",
        &php_array!["X-From-Request" => "req"],
        None,
        b"1.1",
    );
    let options = php_array!["headers" => Value::Array(php_array!["X-From-Options" => "opt"])];
    wait(&handler.invoke(&request, &options).unwrap());

    assert!(normalized(&spy, "x-from-request").contains(&"X-From-Request: req".to_owned()));
    assert!(normalized(&spy, "x-from-options").contains(&"X-From-Options: opt".to_owned()));
}

fn post(uri: &str, headers: &PhpArray, body: StreamSource) -> Request {
    Request::new(b"POST", uri, headers, Some(body), b"1.1").unwrap()
}

#[test]
fn testBodyIsForwarded() {
    let (handler, spy) = make_handler(None);

    let request = post(
        "https://example.com/",
        &php_array!["Content-Type" => "text/plain"],
        StreamSource::from("hello body"),
    );
    wait(&handler.invoke(&request, &PhpArray::new()).unwrap());

    assert_eq!(Value::from("hello body"), option(&spy, "body"));
}

#[test]
fn testEmptyBodyIsNotSent() {
    let (handler, spy) = make_handler(None);

    let request = post(
        "https://example.com/",
        &PhpArray::new(),
        StreamSource::from(""),
    );
    wait(&handler.invoke(&request, &PhpArray::new()).unwrap());

    assert!(!has_option(&spy, "body"));
}

#[test]
fn testKnownSizeBodySetsContentLengthHeader() {
    let (handler, spy) = make_handler(None);

    let request = post(
        "https://example.com/",
        &PhpArray::new(),
        StreamSource::from("hello body"),
    );
    wait(&handler.invoke(&request, &PhpArray::new()).unwrap());

    assert!(normalized(&spy, "content-length").contains(&"Content-Length: 10".to_owned()));
}

#[test]
fn testBodyWithUnknownSizeIsStreamedAsGenerator() {
    let (handler, spy) = make_handler(None);

    // PumpStream has no known size (getSize() === null), triggering the streaming path.
    let mut content = Some("streamed content");
    let body = PumpStream::new(
        Box::new(move |_| Ok(content.take().map(PhpString::from))),
        &PhpArray::new(),
    )
    .unwrap();

    let request = post(
        "https://example.com/",
        &PhpArray::new(),
        StreamSource::Stream(body),
    );
    wait(&handler.invoke(&request, &PhpArray::new()).unwrap());

    assert!(http_callback::is_callable(&option(&spy, "body")));
}

#[test]
fn testAuthBasicOption() {
    let (handler, spy) = make_handler(None);

    send(
        &handler,
        &php_array!["auth" => Value::Array(php_array!["user", "pass"])],
    );

    // auth_basic is merged into the Authorization header by prepareRequest().
    let expected = format!(
        "Authorization: Basic {}",
        php2rs_compatibility_tools::value::base64::encode(b"user:pass")
    );
    assert!(normalized(&spy, "authorization").contains(&expected));
}

#[test]
fn testAuthBearerMappedWhenTypeIsBearer() {
    let (handler, spy) = make_handler(None);

    send(
        &handler,
        &php_array!["auth" => Value::Array(php_array!["mytoken", "", "bearer"])],
    );

    assert!(
        normalized(&spy, "authorization").contains(&"Authorization: Bearer mytoken".to_owned())
    );
}

#[test]
fn testAuthNtlmMapsToSymfonyOption() {
    let handler = GuzzleHttpHandler::new(None, true).unwrap();

    let options = handler
        .build_symfony_options(
            &request("GET", "https://example.com/"),
            &php_array!["auth" => Value::Array(php_array!["user", "pass", "ntlm"])],
        )
        .unwrap();

    assert_eq!(
        Some(&Value::Array(php_array!["user", "pass"])),
        options.get(&Key::from("auth_ntlm"))
    );
}

#[test]
fn testVerifyFalseMapsToVerifyPeerAndHost() {
    let (handler, spy) = make_handler(None);

    send(&handler, &php_array!["verify" => false]);

    assert_eq!(Value::Bool(false), option(&spy, "verify_peer"));
    assert_eq!(Value::Bool(false), option(&spy, "verify_host"));
}

#[test]
fn testVerifyStringCaFileMapsToSymfony() {
    let (handler, spy) = make_handler(None);

    let ca_bundle = temp_path("ca");
    fs::write(&ca_bundle, "fake-cert").unwrap();
    let ca_path = ca_bundle.to_string_lossy().into_owned();

    send(&handler, &php_array!["verify" => ca_path.as_str()]);
    let _ = fs::remove_file(&ca_bundle);
    assert_eq!(Value::from(ca_path.as_str()), option(&spy, "cafile"));
}

#[test]
fn testTimeoutMapsToMaxDuration() {
    let (handler, spy) = make_handler(None);

    send(&handler, &php_array!["timeout" => 30.5]);

    assert_eq!(Value::Float(30.5), option(&spy, "max_duration"));
}

#[test]
fn testConnectTimeoutMapsToMaxConnectDuration() {
    let (handler, spy) = make_handler(None);

    send(&handler, &php_array!["connect_timeout" => 5.0]);

    assert_eq!(Value::Float(5.0), option(&spy, "max_connect_duration"));
}

#[test]
fn testProxyStringIsForwarded() {
    let (handler, spy) = make_handler(None);

    send(
        &handler,
        &php_array!["proxy" => "http://proxy.example.com:8080"],
    );

    assert_eq!(
        Value::from("http://proxy.example.com:8080"),
        option(&spy, "proxy")
    );
}

#[test]
fn testProxyArraySelectsSchemeSpecificProxy() {
    let (handler, spy) = make_handler(None);

    send(
        &handler,
        &php_array!["proxy" => Value::Array(php_array![
            "https" => "http://secure-proxy:8080",
            "http" => "http://plain-proxy:8080",
        ])],
    );

    assert_eq!(
        Value::from("http://secure-proxy:8080"),
        option(&spy, "proxy")
    );
}

#[test]
fn testProxyArrayWithNoProxyList() {
    let (handler, spy) = make_handler(None);

    send(
        &handler,
        &php_array!["proxy" => Value::Array(php_array![
            "https" => "http://proxy:8080",
            "no" => Value::Array(php_array!["no-proxy.com", "internal.net"]),
        ])],
    );

    assert_eq!(
        Value::from("no-proxy.com,internal.net"),
        option(&spy, "no_proxy")
    );
}

#[test]
fn testAllowRedirectsFalseSetsMaxRedirectsZero() {
    let (handler, spy) = make_handler(None);

    send(&handler, &php_array!["allow_redirects" => false]);

    assert_eq!(Value::Int(0), option(&spy, "max_redirects"));
}

#[test]
fn testAllowRedirectsArrayMapsMaxField() {
    let (handler, spy) = make_handler(None);

    send(
        &handler,
        &php_array!["allow_redirects" => Value::Array(php_array!["max" => 3])],
    );

    assert_eq!(Value::Int(3), option(&spy, "max_redirects"));
}

#[test]
fn testAllowRedirectsTrueLeavesSymfonyDefault() {
    let (handler, spy) = make_handler(None);

    send(&handler, &php_array!["allow_redirects" => true]);

    // We must not pass max_redirects when allow_redirects=true so Symfony keeps its own default.
    assert!(!has_option(&spy, "max_redirects"));
}

#[test]
fn testBufferIsAlwaysFalse() {
    // The handler always drives I/O via stream(), so buffer is always false
    // regardless of the Guzzle 'stream' option.
    let (handler, spy) = make_handler(None);

    send(&handler, &PhpArray::new());

    assert_eq!(Value::Bool(false), option(&spy, "buffer"));
}

#[test]
fn testHttp10IsPreservedEvenWithAutoUpgrade() {
    let (handler, spy) = make_handler(None);
    let request = request_with("https://example.com/", &PhpArray::new(), None, b"1.0");
    wait(&handler.invoke(&request, &PhpArray::new()).unwrap());

    // 1.0 must never be silently upgraded — lock it regardless of autoUpgradeHttpVersion.
    assert_eq!(Value::from("1.0"), option(&spy, "http_version"));
}

#[test]
fn testHttp20NotForcedByDefault() {
    let (handler, spy) = make_handler(None);
    let request = request_with("https://example.com/", &PhpArray::new(), None, b"2.0");
    wait(&handler.invoke(&request, &PhpArray::new()).unwrap());

    // With autoUpgradeHttpVersion=true, Symfony picks the best version; don't override it.
    assert_eq!(Value::Null, option(&spy, "http_version"));
}

#[test]
fn testHttpVersionForwardedWhenAutoUpgradeIsDisabled() {
    let spy: SharedSpy = Arc::default();
    let recorder = Arc::clone(&spy);
    let client = MockHttpClient::with_factory(ResponseFactory::callback(move |_, _, options| {
        lock(&recorder).options = Some(options.clone());
        Ok(Returned::from(mock_response("", PhpArray::new())))
    }));
    let handler = GuzzleHttpHandler::new(Some(Arc::new(client)), false).unwrap();

    let request = request_with("https://example.com/", &PhpArray::new(), None, b"2.0");
    wait(&handler.invoke(&request, &PhpArray::new()).unwrap());

    assert_eq!(Value::from("2.0"), option(&spy, "http_version"));
}

#[test]
fn testDefaultHttpVersionNotOverridden() {
    let (handler, spy) = make_handler(None);

    send(&handler, &PhpArray::new());

    // Protocol 1.1 should not force a version; prepareRequest() normalises '' -> null.
    assert!(has_option(&spy, "http_version"));
    assert_eq!(Value::Null, option(&spy, "http_version"));
}

#[test]
fn testCryptoMethodIsForwarded() {
    let (handler, spy) = make_handler(None);

    send(
        &handler,
        &php_array!["crypto_method" => STREAM_CRYPTO_METHOD_TLSV1_3_CLIENT],
    );

    assert_eq!(
        Value::Int(STREAM_CRYPTO_METHOD_TLSV1_3_CLIENT),
        option(&spy, "crypto_method")
    );
}

#[test]
fn testCertOptionWithPassword() {
    let (handler, spy) = make_handler(None);

    send(
        &handler,
        &php_array!["cert" => Value::Array(php_array!["/path/to/cert.pem", "secret"])],
    );

    assert_eq!(Value::from("/path/to/cert.pem"), option(&spy, "local_cert"));
    assert_eq!(Value::from("secret"), option(&spy, "passphrase"));
}

#[test]
fn testSslKeyOptionWithPassword() {
    let (handler, spy) = make_handler(None);

    send(
        &handler,
        &php_array!["ssl_key" => Value::Array(php_array!["/path/to/key.pem", "keypass"])],
    );

    assert_eq!(Value::from("/path/to/key.pem"), option(&spy, "local_pk"));
    assert_eq!(Value::from("keypass"), option(&spy, "passphrase"));
}

#[test]
fn testProgressCallbackIsWrapped() {
    let (handler, spy) = make_handler(None);
    let captured_args: Arc<Mutex<Option<Vec<Value>>>> = Arc::default();
    let capture = Arc::clone(&captured_args);
    let progress = Callback::object(move |arguments| {
        *lock(&capture) = Some(arguments.to_vec());
        Ok(Value::Null)
    });

    send(&handler, &php_array!["progress" => progress]);

    let on_progress = option(&spy, "on_progress");
    assert!(http_callback::is_callable(&on_progress));
    // Invoke on_progress with known values and verify the argument mapping:
    // Symfony: (dlNow, dlTotal, info)  →  Guzzle: (dlTotal, dlNow, ulTotal, ulNow)
    http_callback::call(
        &on_progress,
        &[
            Value::Int(42),
            Value::Int(100),
            Value::Array(php_array!["upload_content_length" => 200.0, "size_upload" => 30.0]),
        ],
    )
    .unwrap();
    assert_eq!(
        Some(vec![
            Value::Int(100),
            Value::Int(42),
            Value::Int(200),
            Value::Int(30)
        ]),
        *lock(&captured_args)
    );
}

#[test]
fn testOnStatsIsCalledAfterSuccessfulResponse() {
    let (handler, _) = make_handler(Some(|| {
        mock_response("body", php_array!["http_code" => 201])
    }));

    let (on_stats, calls) = recorder();
    let response = send(&handler, &php_array!["on_stats" => on_stats]);

    let calls = lock(&calls);
    assert_eq!(1, calls.len());
    assert_eq!(201, response.get_status_code());
    let stats: &TransferStats = TransferStatsObject::of(&calls[0]).unwrap();
    assert_eq!(201, stats.get_response().unwrap().get_status_code());
    // Transfer time and handler stats are populated from Symfony's on_progress info.
    assert!(stats.get_transfer_time().is_some());
    assert!(
        stats
            .get_handler_stats()
            .contains_key(&Key::from("total_time"))
    );
}

fn failing_client() -> MockHttpClient {
    MockHttpClient::with_factory(ResponseFactory::callback(|_, _, _| {
        Ok(Returned::from(mock_response(
            "",
            php_array!["error" => "Connection refused"],
        )))
    }))
}

#[test]
fn testOnStatsIsCalledOnTransportError() {
    let handler = handler(failing_client());

    let (on_stats, calls) = recorder();
    let promise = handler
        .invoke(
            &request("GET", "https://example.com/"),
            &php_array!["on_stats" => on_stats],
        )
        .unwrap();

    let Err(e) = promise.wait(true) else {
        panic!("Expected ConnectException");
    };
    assert!(guzzle::exception::instance_of(&e, CONNECT_EXCEPTION));

    let calls = lock(&calls);
    assert_eq!(1, calls.len());
    let stats = TransferStatsObject::of(&calls[0]).unwrap();
    assert!(stats.get_response().is_none());
    assert!(stats.get_transfer_time().is_some());
}

#[test]
fn testTransportExceptionBecomesConnectException() {
    let handler = handler(failing_client());

    let Err(e) = handler
        .invoke(&request("GET", "https://example.com/"), &PhpArray::new())
        .unwrap()
        .wait(true)
    else {
        panic!("Expected ConnectException");
    };
    assert!(guzzle::exception::instance_of(&e, CONNECT_EXCEPTION));
}

#[test]
fn testWaitOnRejectedPromiseDoesNotBlockOtherResponses() {
    let handler = handler(mock(vec![
        mock_response("", php_array!["error" => "Connection refused"]),
        mock_response("ok", php_array!["http_code" => 200]),
    ]));

    let p1 = handler
        .invoke(
            &request("GET", "https://example.com/fail"),
            &PhpArray::new(),
        )
        .unwrap();
    let p2 = handler
        .invoke(&request("GET", "https://example.com/ok"), &PhpArray::new())
        .unwrap();

    let Err(e) = p1.wait(true) else {
        panic!("Expected ConnectException");
    };
    assert!(guzzle::exception::instance_of(&e, CONNECT_EXCEPTION));

    // p2 must still resolve successfully after p1 was rejected.
    let r2 = wait(&p2);
    assert_eq!(200, r2.get_status_code());
    assert_eq!("ok", body(&r2));
}

#[test]
fn testDelayOptionPausesResponse() {
    let (handler, _) = make_handler(None);

    let start = time::Instant::now();
    send(&handler, &php_array!["delay" => 200]);

    let elapsed = start.elapsed().as_secs_f64() * 1000.0;
    assert!(elapsed >= 160.0, "{elapsed}");
}

#[test]
fn testResponseBodyAndStatusAreReturned() {
    let (handler, _) = make_handler(Some(|| {
        mock_response(
            "{\"result\":\"ok\"}",
            php_array![
                "http_code" => 202,
                "response_headers" => Value::Array(php_array!["content-type: application/json"]),
            ],
        )
    }));

    let response = send(&handler, &PhpArray::new());

    assert_eq!(202, response.get_status_code());
    assert_eq!("{\"result\":\"ok\"}", body(&response));
    assert_eq!(
        "application/json",
        text(&Value::String(response.get_header_line(b"content-type")))
    );
}

fn x_foo_response() -> Arc<MockResponse> {
    mock_response(
        "body",
        php_array![
            "http_code" => 200,
            "response_headers" => Value::Array(php_array!["x-foo: bar"]),
        ],
    )
}

#[test]
fn testOnHeadersCallbackIsInvoked() {
    let (handler, _) = make_handler(Some(x_foo_response));

    let (on_headers, calls) = recorder();
    send(&handler, &php_array!["on_headers" => on_headers]);

    let calls = lock(&calls);
    assert_eq!(1, calls.len());
    assert_eq!(200, as_response(&calls[0]).unwrap().get_status_code());
}

#[test]
fn testOnHeadersReceivesSameResponseInstanceAsResolvedPromise() {
    let (handler, _) = make_handler(Some(x_foo_response));

    let (on_headers, calls) = recorder();
    let resolved = handler
        .invoke(
            &request("GET", "https://example.com/"),
            &php_array!["on_headers" => on_headers],
        )
        .unwrap()
        .wait(true)
        .unwrap();

    assert!(same_value(&lock(&calls)[0], &resolved));
    assert_eq!("body", body(as_response(&resolved).unwrap()));
}

#[test]
fn testOnHeadersExceptionRejectsWithRequestException() {
    let (handler, _) = make_handler(Some(|| {
        mock_response("body", php_array!["http_code" => 200])
    }));
    let stats_error: Arc<Mutex<Value>> = Arc::default();
    let record = Arc::clone(&stats_error);

    let promise = handler
        .invoke(
            &request("GET", "https://example.com/"),
            &php_array![
                "on_headers" => Callback::object(|_| Err(Exception::other("RuntimeException", "Abort!"))),
                "on_stats" => Callback::object(move |arguments| {
                    let stats = arguments.first().and_then(TransferStatsObject::of).unwrap();
                    *lock(&record) = stats.get_handler_error_data().clone();
                    Ok(Value::Null)
                }),
            ],
        )
        .unwrap();

    let Err(e) = promise.wait(true) else {
        panic!("Expected RequestException");
    };
    let exception = as_transfer_exception(&e).unwrap();
    assert!(guzzle::exception::instance_of(&e, REQUEST_EXCEPTION));
    assert_eq!(
        "An error was encountered during the on_headers event",
        text(&Value::String(exception.get_message().clone()))
    );
    assert_eq!(
        "Abort!",
        text(&call_method(
            exception.get_previous().unwrap(),
            "getMessage"
        ))
    );
    assert_eq!(200, exception.get_response().unwrap().get_status_code());
    assert!(same_value(&e, &lock(&stats_error)));
}

#[test]
fn testMidStreamTransportErrorRejectsWithRequestException() {
    let client = MockHttpClient::with_factory(ResponseFactory::callback(|_, _, _| {
        Ok(Returned::from(MockResponse::new(
            MockBody::iter(
                [
                    Ok(b"partial body".to_vec()),
                    Err(Exception::other(
                        "RuntimeException",
                        "Connection reset by peer",
                    )),
                ]
                .into_iter(),
            ),
            php_array!["http_code" => 200],
        )))
    }));
    let handler = handler(client);

    let promise = handler
        .invoke(&request("GET", "https://example.com/"), &PhpArray::new())
        .unwrap();

    let Err(e) = promise.wait(true) else {
        panic!("Expected RequestException");
    };
    let exception = as_transfer_exception(&e).unwrap();
    assert!(guzzle::exception::instance_of(&e, REQUEST_EXCEPTION));
    assert_eq!(
        "Connection reset by peer",
        text(&Value::String(exception.get_message().clone()))
    );
    assert_eq!(200, exception.get_response().unwrap().get_status_code());
}

/// A mock response with this body and these trailers.
fn with_trailers(body: &str, code: i64, trailers: PhpArray) -> Arc<MockResponse> {
    mock_response(
        body,
        php_array!["http_code" => code, "trailers" => trailers],
    )
}

/// `$handler($request, ['on_trailers' => ...])->wait()`, and the trailers.
fn received_trailers(handler: &GuzzleHttpHandler) -> (GuzzleResponse, Value) {
    let (on_trailers, calls) = recorder();
    let response = send(handler, &php_array!["on_trailers" => on_trailers]);
    let calls = lock(&calls);
    assert_eq!(1, calls.len());

    (response, calls[0].clone())
}

#[test]
fn testOnTrailersIsCalledWithTheTrailersTheResponseAndTheRequest() {
    let trailers =
        || php_array!["grpc-status" => php_array!["0"], "x-repeat" => php_array!["a", "b"]];
    let (handler, _) = make_handler(Some(|| {
        with_trailers(
            "body",
            200,
            php_array!["grpc-status" => php_array!["0"], "x-repeat" => php_array!["a", "b"]],
        )
    }));
    let calls: Arc<Mutex<Vec<Vec<Value>>>> = Arc::default();
    let record = Arc::clone(&calls);
    let on_trailers = Callback::object(move |arguments| {
        lock(&record).push(arguments.to_vec());
        Ok(Value::Null)
    });

    let response = handler
        .invoke(
            &request("POST", "https://example.com/"),
            &php_array!["on_trailers" => on_trailers],
        )
        .unwrap()
        .wait(true)
        .unwrap();

    let calls = lock(&calls);
    assert_eq!(1, calls.len());
    assert_eq!(3, calls[0].len());
    assert!(Value::Array(trailers()).identical(&calls[0][0]));
    assert!(same_value(&response, &calls[0][1]));
    // The handler has its own copy of the request.
    let request = as_request(&calls[0][2]).unwrap();
    assert_eq!("POST", request.get_method().to_string_lossy());
    assert_eq!(
        "https://example.com/",
        request.get_uri().to_php_string().to_string_lossy()
    );
}

#[test]
fn testOnTrailersReceivesAnEmptyArrayWhenThereAreNone() {
    let (handler, _) = make_handler(None);

    let (_, trailers) = received_trailers(&handler);

    assert!(Value::Array(PhpArray::new()).identical(&trailers));
}

#[test]
fn testOnTrailersIsCalledForErrorResponses() {
    let (handler, _) = make_handler(Some(|| {
        with_trailers("oops", 500, php_array!["grpc-status" => php_array!["13"]])
    }));

    let (response, trailers) = received_trailers(&handler);

    assert_eq!(500, response.get_status_code());
    let expected = php_array!["grpc-status" => php_array!["13"]];
    assert!(Value::Array(expected).identical(&trailers));
}

#[test]
fn testOnTrailersRunsBeforeOnStats() {
    let (handler, _) = make_handler(None);
    let events: Arc<Mutex<Vec<&str>>> = Arc::default();
    let event = |name| {
        let events = Arc::clone(&events);
        Callback::object(move |_| {
            lock(&events).push(name);
            Ok(Value::Null)
        })
    };

    send(
        &handler,
        &php_array![
            "on_trailers" => event("on_trailers"),
            "on_stats" => event("on_stats"),
        ],
    );

    assert_eq!(vec!["on_trailers", "on_stats"], *lock(&events));
}

#[test]
fn testOnTrailersIsNotCalledWhenTheTransferFails() {
    let client = MockHttpClient::with_factory(ResponseFactory::callback(|_, _, _| {
        Ok(Returned::from(MockResponse::new(
            MockBody::iter(
                [
                    Ok(b"partial body".to_vec()),
                    Err(Exception::other(
                        "RuntimeException",
                        "Connection reset by peer",
                    )),
                ]
                .into_iter(),
            ),
            php_array!["trailers" => php_array!["grpc-status" => php_array!["0"]]],
        )))
    }));
    let (on_trailers, calls) = recorder();

    let promise = handler(client)
        .invoke(
            &request("GET", "https://example.com/"),
            &php_array!["on_trailers" => on_trailers],
        )
        .unwrap();

    let Err(e) = promise.wait(true) else {
        panic!("Expected RequestException");
    };
    assert!(guzzle::exception::instance_of(&e, REQUEST_EXCEPTION));
    assert!(lock(&calls).is_empty());
}

#[test]
fn testOnTrailersExceptionRejectsWithRequestException() {
    let (handler, _) = make_handler(Some(|| {
        with_trailers("body", 200, php_array!["grpc-status" => php_array!["0"]])
    }));
    let stats_error: Arc<Mutex<Value>> = Arc::default();
    let record = Arc::clone(&stats_error);

    let promise = handler
        .invoke(
            &request("GET", "https://example.com/"),
            &php_array![
                "on_trailers" => Callback::object(|_| Err(Exception::other("RuntimeException", "Abort!"))),
                "on_stats" => Callback::object(move |arguments| {
                    let stats = arguments.first().and_then(TransferStatsObject::of).unwrap();
                    *lock(&record) = stats.get_handler_error_data().clone();
                    Ok(Value::Null)
                }),
            ],
        )
        .unwrap();

    let Err(e) = promise.wait(true) else {
        panic!("Expected RequestException");
    };
    assert!(guzzle::exception::instance_of(&e, REQUEST_EXCEPTION));
    let exception = as_transfer_exception(&e).unwrap();
    assert_eq!(
        "An error was encountered during the on_trailers event",
        text(&Value::String(exception.get_message().clone()))
    );
    let previous = exception.get_previous().unwrap();
    assert_eq!("Abort!", text(&call_method(previous, "getMessage")));
    assert_eq!(200, exception.get_response().unwrap().get_status_code());
    assert!(same_value(&e, &lock(&stats_error)));
}

/// The anonymous client of the test below, and its response.
#[derive(Debug)]
struct WithoutTrailers;

impl ResponseInterface for WithoutTrailers {
    fn get_status_code(&self) -> Result<i64, Exception> {
        Ok(200)
    }

    fn get_headers(&self, _throw: bool) -> Result<PhpArray, Exception> {
        Ok(PhpArray::new())
    }

    fn get_content(&self, _throw: bool) -> Result<PhpString, Exception> {
        Ok(PhpString::default())
    }

    fn to_array(&self, _throw: bool) -> Result<PhpArray, Exception> {
        Ok(PhpArray::new())
    }

    fn cancel(&self) {}

    fn get_info(&self, name: Option<&str>) -> Value {
        name.map_or_else(|| Value::Array(PhpArray::new()), |_| Value::Null)
    }

    fn into_any(self: Arc<Self>) -> Arc<dyn Any + Send + Sync> {
        self
    }
}

impl HttpClientInterface for WithoutTrailers {
    fn request(
        &self,
        _method: &str,
        _url: &[u8],
        _options: PhpArray,
    ) -> Result<Response, Exception> {
        Ok(Arc::new(Self))
    }

    fn stream(&self, responses: Vec<Response>, _timeout: Option<f64>) -> ResponseStream {
        Box::new(responses.into_iter().flat_map(|response| {
            let chunks: [Chunk; 2] = [Arc::new(DataChunk::first(0)), Arc::new(DataChunk::last(0))];
            chunks.map(|chunk| Ok((Arc::clone(&response), chunk)))
        }))
    }

    fn with_options(&self, _options: PhpArray) -> Result<Self, Exception> {
        Ok(Self)
    }
}

#[test]
fn testOnTrailersRejectsWhenTheClientDoesNotExposeTrailers() {
    let (on_trailers, calls) = recorder();

    let promise = handler(WithoutTrailers)
        .invoke(
            &request("GET", "https://example.com/"),
            &php_array!["on_trailers" => on_trailers],
        )
        .unwrap();

    let Err(e) = promise.wait(true) else {
        panic!("Expected RequestException");
    };
    assert!(guzzle::exception::instance_of(&e, REQUEST_EXCEPTION));
    let exception = as_transfer_exception(&e).unwrap();
    assert_eq!(
        "Cannot honor the \"on_trailers\" request option: \"Symfony\\Contracts\\HttpClient\\HttpClientInterface@anonymous\" does not expose response trailers.",
        text(&Value::String(exception.get_message().clone()))
    );
    assert!(exception.get_previous().is_none());
    assert!(lock(&calls).is_empty());
}

// -- Async / concurrency --------------------------------------------------

#[test]
fn testInvokeReturnsPendingPromise() {
    let (handler, _) = make_handler(None);

    let promise = handler
        .invoke(&request("GET", "https://example.com/"), &PhpArray::new())
        .unwrap();

    // Before wait() is called the promise must be PENDING, not already resolved.
    assert_eq!(State::Pending, promise.get_state());
}

#[test]
fn testConcurrentRequestsAreAllResolved() {
    let handler = handler(mock(vec![
        mock_response("one", php_array!["http_code" => 200]),
        mock_response("two", php_array!["http_code" => 201]),
        mock_response("three", php_array!["http_code" => 202]),
    ]));

    let invoke = |uri| {
        handler
            .invoke(&request("GET", uri), &PhpArray::new())
            .unwrap()
    };
    let p1 = invoke("https://example.com/1");
    let p2 = invoke("https://example.com/2");
    let p3 = invoke("https://example.com/3");

    // All three are pending before any wait().
    assert_eq!(State::Pending, p1.get_state());
    assert_eq!(State::Pending, p2.get_state());
    assert_eq!(State::Pending, p3.get_state());

    // Waiting on p1 should drive the shared event loop and resolve all queued promises.
    let r1 = wait(&p1);

    assert_eq!(State::Fulfilled, p1.get_state());
    // p2 and p3 may be resolved as a side-effect of driving the loop for p1.
    // At minimum they must resolve when individually waited on.
    let r2 = wait(&p2);
    let r3 = wait(&p3);

    assert_eq!(200, r1.get_status_code());
    assert_eq!("one", body(&r1));
    assert_eq!(201, r2.get_status_code());
    assert_eq!("two", body(&r2));
    assert_eq!(202, r3.get_status_code());
    assert_eq!("three", body(&r3));
}

#[test]
fn testPromiseThenChainIsExecutedAsynchronously() {
    let (handler, _) = make_handler(Some(|| {
        mock_response("hello", php_array!["http_code" => 200])
    }));

    let captured_body: Arc<Mutex<Option<String>>> = Arc::default();
    let capture = Arc::clone(&captured_body);

    let promise = handler
        .invoke(&request("GET", "https://example.com/"), &PhpArray::new())
        .unwrap()
        .then(
            Some(callback(move |response| {
                *lock(&capture) = Some(body(as_response(&response).unwrap()));
                Ok(response)
            })),
            None,
        );

    // The ->then() callback hasn't run yet.
    assert!(lock(&captured_body).is_none());

    promise.wait(true).unwrap();

    assert_eq!(Some("hello".to_owned()), *lock(&captured_body));
}

#[test]
fn testCancelRemovesPendingRequest() {
    let handler = handler(mock(vec![
        mock_response("first", php_array!["http_code" => 200]),
        mock_response("second", php_array!["http_code" => 200]),
    ]));

    let p1 = handler
        .invoke(&request("GET", "https://example.com/1"), &PhpArray::new())
        .unwrap();
    let p2 = handler
        .invoke(&request("GET", "https://example.com/2"), &PhpArray::new())
        .unwrap();

    p1.cancel().unwrap();

    assert_eq!(State::Rejected, p1.get_state());

    // p2 must still be resolvable after p1 is cancelled.
    let r2 = wait(&p2);
    assert_eq!(State::Fulfilled, p2.get_state());
    assert_eq!(200, r2.get_status_code());
    assert_eq!("second", body(&r2));
}

// -- extra.curl pass-through ---

#[test]
fn testUnmappedCurlOptIsForwardedToExtraCurl() {
    let (handler, spy) = make_handler(None);

    send(
        &handler,
        &curl_options(&[(CURLOPT_BUFFERSIZE, Value::Int(65536))]),
    );

    assert_eq!(
        Some(&Value::Int(65536)),
        extra_curl(&spy).get(&Key::Int(CURLOPT_BUFFERSIZE))
    );
}

#[test]
fn testKnownCurlOptIsNotDuplicatedInExtraCurl() {
    let (handler, spy) = make_handler(None);

    send(
        &handler,
        &curl_options(&[
            (CURLOPT_CAINFO, Value::from("/path/to/ca.pem")), // mapped -> cafile
            (CURLOPT_BUFFERSIZE, Value::Int(65536)),          // unmapped -> extra.curl
        ]),
    );

    // Known opt: translated to the named Symfony option.
    assert_eq!(Value::from("/path/to/ca.pem"), option(&spy, "cafile"));
    // Known opt: must NOT appear in extra.curl (would be redundant / contradictory).
    assert!(!extra_curl(&spy).contains_key(&Key::Int(CURLOPT_CAINFO)));
    // Unknown opt: forwarded.
    assert_eq!(
        Some(&Value::Int(65536)),
        extra_curl(&spy).get(&Key::Int(CURLOPT_BUFFERSIZE))
    );
}

#[test]
fn testKnownCurlOptWithFalsyValueIsNotForwardedToExtraCurl() {
    // CURLOPT_SSL_VERIFYPEER => false maps to verify_peer=false.
    // The mapping return value is (bool)false - must NOT be mistaken for
    // "unmapped" and end up in extra.curl as well.
    let (handler, spy) = make_handler(None);

    send(
        &handler,
        &curl_options(&[(CURLOPT_SSL_VERIFYPEER, Value::Bool(false))]),
    );

    assert_eq!(Value::Bool(false), option(&spy, "verify_peer"));
    assert!(!extra_curl(&spy).contains_key(&Key::Int(CURLOPT_SSL_VERIFYPEER)));
}

#[test]
fn testExtraCurlIsMergedWithExistingExtras() {
    // Multiple unmapped opts all end up in the same sub-array.
    let (handler, spy) = make_handler(None);

    send(
        &handler,
        &curl_options(&[
            (CURLOPT_LOW_SPEED_LIMIT, Value::Int(1024)),
            (CURLOPT_BUFFERSIZE, Value::Int(32768)),
        ]),
    );

    assert_eq!(
        Some(&Value::Int(1024)),
        extra_curl(&spy).get(&Key::Int(CURLOPT_LOW_SPEED_LIMIT))
    );
    assert_eq!(
        Some(&Value::Int(32768)),
        extra_curl(&spy).get(&Key::Int(CURLOPT_BUFFERSIZE))
    );
}

#[test]
fn testBlockedCurlOptIsDroppedSilently() {
    // Options that CurlHttpClient rejects in extra.curl must be silently
    // dropped rather than forwarded, to avoid a runtime exception.
    let (handler, spy) = make_handler(None);

    send(
        &handler,
        &curl_options(&[
            (CURLOPT_VERBOSE, Value::Bool(true)), // in $curloptsToCheck -> blocked
            (CURLOPT_BUFFERSIZE, Value::Int(65536)), // safe unmapped -> forwarded
        ]),
    );

    assert!(!extra_curl(&spy).contains_key(&Key::Int(CURLOPT_VERBOSE)));
    assert_eq!(
        Some(&Value::Int(65536)),
        extra_curl(&spy).get(&Key::Int(CURLOPT_BUFFERSIZE))
    );
}

#[test]
fn testCurlOptMaxDirsIsMapped() {
    let (handler, spy) = make_handler(None);

    send(
        &handler,
        &curl_options(&[(CURLOPT_MAXREDIRS, Value::Int(3))]),
    );

    assert_eq!(Value::Int(3), option(&spy, "max_redirects"));
}

#[test]
fn testCurlOptSslCipherListIsMapped() {
    let (handler, spy) = make_handler(None);

    send(
        &handler,
        &curl_options(&[(
            CURLOPT_SSL_CIPHER_LIST,
            Value::from("ECDHE-RSA-AES256-GCM-SHA384"),
        )]),
    );

    assert_eq!(
        Value::from("ECDHE-RSA-AES256-GCM-SHA384"),
        option(&spy, "ciphers")
    );
}

#[test]
fn testCurlOptRefererIsMapped() {
    let (handler, spy) = make_handler(None);

    send(
        &handler,
        &curl_options(&[(
            CURLOPT_REFERER,
            Value::from("https://referrer.example.com/"),
        )]),
    );

    assert!(
        normalized(&spy, "referer").contains(&"Referer: https://referrer.example.com/".to_owned())
    );
}

#[test]
fn testCurlOptCertInfoIsMapped() {
    let (handler, spy) = make_handler(None);

    send(
        &handler,
        &curl_options(&[(CURLOPT_CERTINFO, Value::Int(1))]),
    );

    assert_eq!(Value::Bool(true), option(&spy, "capture_peer_cert_chain"));
}

// --- sink ---

#[test]
fn testSinkAsFilePathWritesBodyToFile() {
    let path = temp_path("guzzle_sink_");
    fs::write(&path, "").unwrap();
    let handler = handler(mock(vec![mock_response("hello sink", PhpArray::new())]));

    send(
        &handler,
        &php_array!["sink" => path.to_string_lossy().as_ref()],
    );

    assert_eq!("hello sink", fs::read_to_string(&path).unwrap());
    let _ = fs::remove_file(&path);
}

#[test]
fn testSinkAsResourceWritesBodyToResource() {
    let resource = php2rs_compatibility_tools::value::stream::fopen(b"php://temp", b"rw+")
        .unwrap()
        .unwrap();
    let handler = handler(mock(vec![mock_response("hello resource", PhpArray::new())]));

    let response = send(
        &handler,
        &php_array!["sink" => Value::Resource(resource.clone())],
    );

    php2rs_compatibility_tools::value::stream::rewind(&resource).unwrap();
    let contents =
        php2rs_compatibility_tools::value::stream::stream_get_contents(&resource, None, -1)
            .unwrap();
    assert_eq!(
        "hello resource",
        text(&contents.map_or(Value::Null, Value::String))
    );
    assert_eq!("hello resource", body(&response));
}

#[test]
fn testSinkAsStreamInterfaceWritesBody() {
    let resource = php2rs_compatibility_tools::value::stream::fopen(b"php://temp", b"rw+")
        .unwrap()
        .unwrap();
    let stream = utils::stream_for(StreamSource::from(resource), &PhpArray::new()).unwrap();
    let handler = handler(mock(vec![mock_response("hello stream", PhpArray::new())]));

    send(
        &handler,
        &php_array!["sink" => Value::new_object(StreamObject(Arc::clone(&stream)))],
    );

    stream.rewind().unwrap();
    assert_eq!(
        "hello stream",
        text(&Value::String(stream.to_php_string().unwrap()))
    );
}

// --- read_timeout ---

#[test]
fn testReadTimeoutIsMappedToTimeout() {
    let (handler, spy) = make_handler(None);

    send(&handler, &php_array!["read_timeout" => 4.5]);

    assert_eq!(Value::Float(4.5), option(&spy, "timeout"));
}

// --- decode_content ---

fn with_accept_encoding(encoding: &str) -> Request {
    request_with(
        "https://example.com/",
        &php_array!["Accept-Encoding" => encoding],
        None,
        b"1.1",
    )
}

#[test]
fn testDecodeContentFalsePreservesExplicitAcceptEncoding() {
    // Caller already chose an encoding: we must not override it.
    let (handler, spy) = make_handler(None);

    wait(
        &handler
            .invoke(
                &with_accept_encoding("br"),
                &php_array!["decode_content" => false],
            )
            .unwrap(),
    );

    assert!(normalized(&spy, "accept-encoding").contains(&"Accept-Encoding: br".to_owned()));
}

#[test]
fn testDecodeContentFalseInjectsIdentityEncoding() {
    // Without an explicit Accept-Encoding, Symfony would auto-decompress.
    // Injecting 'identity' tells the server not to compress, which in turn
    // prevents Symfony from decoding the body.
    let (handler, spy) = make_handler(None);

    send(&handler, &php_array!["decode_content" => false]);

    assert!(normalized(&spy, "accept-encoding").contains(&"Accept-Encoding: identity".to_owned()));
}

#[test]
fn testDecodeContentTrueRemovesExplicitAcceptEncoding() {
    let (handler, spy) = make_handler(None);

    // Caller explicitly set Accept-Encoding; decode_content=true means Symfony
    // should manage it, so we strip the caller's value.
    wait(
        &handler
            .invoke(
                &with_accept_encoding("gzip"),
                &php_array!["decode_content" => true],
            )
            .unwrap(),
    );

    assert!(!has_normalized(&spy, "accept-encoding"));
}

#[test]
fn testDecodeContentStringRemovesExplicitAcceptEncoding() {
    // A string value (e.g. 'gzip') means "request this encoding and decode".
    // We let Symfony manage Accept-Encoding by stripping any explicit value.
    let (handler, spy) = make_handler(None);

    wait(
        &handler
            .invoke(
                &with_accept_encoding("br"),
                &php_array!["decode_content" => "gzip"],
            )
            .unwrap(),
    );

    assert!(!has_normalized(&spy, "accept-encoding"));
}

// --- tick() ---

#[test]
fn testTickProgressesResponsesWithoutBlocking() {
    let handler = handler(mock(vec![mock_response("tick body", PhpArray::new())]));

    let promise = handler
        .invoke(&request("GET", "https://example.com/"), &PhpArray::new())
        .unwrap();

    // tick() should make non-blocking progress and eventually resolve the response.
    handler.tick(1.0).unwrap();

    let response = wait(&promise);
    assert_eq!(200, response.get_status_code());
    assert_eq!("tick body", body(&response));
}

#[test]
fn testTickProcessesMultipleConcurrentRequests() {
    let handler = handler(mock(vec![
        mock_response("first", PhpArray::new()),
        mock_response("second", PhpArray::new()),
    ]));

    let p1 = handler
        .invoke(&request("GET", "https://example.com/1"), &PhpArray::new())
        .unwrap();
    let p2 = handler
        .invoke(&request("GET", "https://example.com/2"), &PhpArray::new())
        .unwrap();

    // Drive all pending requests via tick + execute.
    handler.execute().unwrap();

    assert_eq!("first", body(&wait(&p1)));
    assert_eq!("second", body(&wait(&p2)));
}

#[test]
fn testTickBreaksAfterProcessingAvailableChunks() {
    let handler = handler(mock(vec![
        mock_response("one", PhpArray::new()),
        mock_response("two", PhpArray::new()),
    ]));

    let p1 = handler
        .invoke(&request("GET", "https://example.com/1"), &PhpArray::new())
        .unwrap();
    let p2 = handler
        .invoke(&request("GET", "https://example.com/2"), &PhpArray::new())
        .unwrap();
    let fulfilled = || {
        i64::from(p1.get_state() == State::Fulfilled)
            + i64::from(p2.get_state() == State::Fulfilled)
    };

    handler.tick(1.0).unwrap();
    assert_eq!(0, fulfilled());

    handler.tick(1.0).unwrap();
    handler.tick(1.0).unwrap();
    assert_eq!(1, fulfilled());

    handler.tick(1.0).unwrap();
    handler.tick(1.0).unwrap();
    handler.tick(1.0).unwrap();
    assert_eq!(2, fulfilled());
    assert_eq!("one", body(&wait(&p1)));
    assert_eq!("two", body(&wait(&p2)));
}

#[test]
fn testNonStandardStatusCodeAbove599IsPreserved() {
    // GuzzleResponse rejects status codes >= 600 in its constructor, so the
    // handler must smuggle the real code through reflection.
    let (handler, _) = make_handler(Some(|| {
        mock_response("proprietary", php_array!["http_code" => 999])
    }));

    let response = send(&handler, &PhpArray::new());

    assert_eq!(999, response.get_status_code());
    assert_eq!("proprietary", body(&response));
}

/// The anonymous `DecoratorTrait` client of
/// `testWaitingFromACallbackDoesNotConsumeASecondStream`: it counts the
/// `stream()` iterators alive at once.
struct CountingClient {
    client: MockHttpClient,
    live: Arc<AtomicI64>,
    max_live: Arc<AtomicI64>,
}

/// The generator of `CountingClient::stream()`.
struct CountingStream {
    stream: ResponseStream,
    live: Arc<AtomicI64>,
    max_live: Arc<AtomicI64>,
    started: bool,
}

impl Iterator for CountingStream {
    type Item = php2rs_rustfony_http_client::Result<(Response, php2rs_rustfony_http_client::Chunk)>;

    fn next(&mut self) -> Option<Self::Item> {
        if !self.started {
            self.started = true;
            let live = self.live.fetch_add(1, Ordering::SeqCst) + 1;
            self.max_live.fetch_max(live, Ordering::SeqCst);
        }
        self.stream.next()
    }
}

impl Drop for CountingStream {
    fn drop(&mut self) {
        if self.started {
            self.live.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

impl HttpClientInterface for CountingClient {
    fn request(
        &self,
        method: &str,
        url: &[u8],
        options: PhpArray,
    ) -> php2rs_rustfony_http_client::Result<Response> {
        self.client.request(method, url, options)
    }

    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        Box::new(CountingStream {
            stream: self.client.stream(responses, timeout),
            live: Arc::clone(&self.live),
            max_live: Arc::clone(&self.max_live),
            started: false,
        })
    }

    fn with_options(&self, options: PhpArray) -> php2rs_rustfony_http_client::Result<Self> {
        Ok(Self {
            client: self.client.with_options(options)?,
            live: Arc::clone(&self.live),
            max_live: Arc::clone(&self.max_live),
        })
    }
}

/// A `.then()` callback may wait on another promise, which drives the
/// handler again. Two `stream()` iterators alive at once would consume the
/// same responses out of band, so the handler must never start a second
/// one, while still letting such a callback make progress.
#[test]
fn testWaitingFromACallbackDoesNotConsumeASecondStream() {
    let max_live = Arc::new(AtomicI64::new(0));
    let client = CountingClient {
        client: mock(vec![
            mock_response("one", PhpArray::new()),
            mock_response("two", PhpArray::new()),
        ]),
        live: Arc::new(AtomicI64::new(0)),
        max_live: Arc::clone(&max_live),
    };

    let handler = handler(client);

    let p1 = handler
        .invoke(&request("GET", "https://example.com/one"), &PhpArray::new())
        .unwrap();
    let p2 = handler
        .invoke(&request("GET", "https://example.com/two"), &PhpArray::new())
        .unwrap();

    let waited = Arc::clone(&p2);
    p1.then(
        Some(callback(move |_| {
            waited.wait(true)?;
            Ok(Value::Null)
        })),
        None,
    );

    assert_eq!("one", body(&wait(&p1)));
    assert_eq!("two", body(&wait(&p2)));
    assert_eq!(1, max_live.load(Ordering::SeqCst));
}

/// `on_headers` and `on_stats` run inline from the loop, as Guzzle's contract
/// requires, so a promise waited on from there cannot make progress. The
/// handler must say so and stay usable: the response whose promise got
/// rejected is still tracked, and settling it again would throw.
#[test]
fn testWaitingFromAnInlineCallbackFailsWithoutStrandingTheHandler() {
    let handler = handler(mock(vec![
        mock_response("one", PhpArray::new()),
        mock_response("two", PhpArray::new()),
    ]));

    let p2_slot: Arc<Mutex<Option<PromiseRef>>> = Arc::default();
    let error: Arc<Mutex<Option<Value>>> = Arc::default();
    let (slot, record) = (Arc::clone(&p2_slot), Arc::clone(&error));
    let p1 = handler
        .invoke(
            &request("GET", "https://example.com/one"),
            &php_array!["on_headers" => Callback::object(move |_| {
                let p2 = lock(&slot).clone();
                if let Some(p2) = p2
                    && let Err(e) = p2.wait(true)
                {
                    *lock(&record) = Some(e);
                }
                Ok(Value::Null)
            })],
        )
        .unwrap();
    let p2 = handler
        .invoke(&request("GET", "https://example.com/two"), &PhpArray::new())
        .unwrap();
    *lock(&p2_slot) = Some(Arc::clone(&p2));

    assert_eq!("one", body(&wait(&p1)));
    let error = lock(&error).clone().unwrap();
    assert!(guzzle::exception::instance_of(&error, REQUEST_EXCEPTION));
    assert_eq!(
        "Cannot wait for a response from inside a callback of the same handler; the callback must return before the transfer can progress.",
        text(&call_method(&error, "getMessage"))
    );

    handler.execute().unwrap();

    assert_eq!(State::Rejected, p2.get_state());
}

#[test]
fn testRunningTheEventLoopFromAnInlineCallbackIsRejected() {
    let handler = handler(mock(vec![mock_response("one", PhpArray::new())]));

    let error: Arc<Mutex<Option<Value>>> = Arc::default();
    let record = Arc::clone(&error);
    let inner = handler.clone();
    let promise = handler
        .invoke(
            &request("GET", "https://example.com/one"),
            &php_array!["on_headers" => Callback::object(move |_| {
                if let Err(e) = inner.execute() {
                    *lock(&record) = Some(e);
                }
                Ok(Value::Null)
            })],
        )
        .unwrap();

    assert_eq!("one", body(&wait(&promise)));
    let error = lock(&error).clone().unwrap();
    assert!(instance_of(&error, "LogicException"));
    assert_eq!(
        "Cannot run the event loop from inside a callback of the same handler; the callback must return before transfers can progress.",
        text(&call_method(&error, "getMessage"))
    );
}

#[test]
fn testAPromiseGuzzleRejectedFromAnInlineCallbackIsNotResolvedAfterwards() {
    let handler = handler(mock(vec![mock_response("one", PhpArray::new())]));

    let slot: Arc<Mutex<Option<PromiseRef>>> = Arc::default();
    let inner = Arc::clone(&slot);
    let promise = handler
        .invoke(
            &request("GET", "https://example.com/one"),
            &php_array!["on_stats" => Callback::object(move |_| {
                // The wait callback has been consumed already, so Guzzle rejects the promise here
                let promise = lock(&inner).clone();
                if let Some(promise) = promise
                    && let Err(e) = promise.wait(true)
                {
                    assert!(instance_of(&e, REJECTION_EXCEPTION));
                }
                Ok(Value::Null)
            })],
        )
        .unwrap();
    *lock(&slot) = Some(Arc::clone(&promise));

    let Err(e) = promise.wait(true) else {
        panic!("Expected RejectionException");
    };
    assert!(instance_of(&e, REJECTION_EXCEPTION));
}

#[test]
fn testUrisAreNotUriTemplates() {
    let urls = Log::default();
    let log = Arc::clone(&urls);
    let expander: Expander = Arc::new(move |url: &[u8], _: &PhpArray| {
        lock(&log).push(String::from_utf8_lossy(url).into_owned());
        Ok(b"https://example.com/".to_vec())
    });
    let handler = handler(UriTemplateHttpClient::new(
        MockHttpClient::with_factory(ResponseFactory::None),
        Some(expander),
        php_array!["secret" => "secret-token"],
    ));

    let request = request("GET", "https://{secret}.example.com/");
    wait(&handler.invoke(&request, &PhpArray::new()).unwrap());

    assert_eq!(vec!["https://%7Bsecret%7D.example.com/"], *lock(&urls));
}

/// The message of the exception of `class` that `$promise->wait()` throws.
fn assert_thrown(reason: &Value, class: &str) -> String {
    assert!(instance_of(reason, class), "{reason:?}");
    text(&call_method(reason, "getMessage"))
}

#[rstest]
#[case((1 << 21) + 2, "Uploaded stream is longer than expected.")]
#[case(1 << 21, "Uploaded stream is shorter than expected.")]
fn testBodyNotMatchingItsSize(#[case] length: usize, #[case] expected_message: &str) {
    let (handler, _) = make_handler(None);
    let body = UnknownSizeStream::truncated((1 << 21) + 1, length);
    let request = post(
        "https://example.com/",
        &PhpArray::new(),
        StreamSource::Stream(body),
    );

    let e = handler
        .invoke(&request, &PhpArray::new())
        .and_then(|promise| promise.wait(true))
        .unwrap_err();
    assert_eq!(expected_message, assert_thrown(&e, TRANSPORT_EXCEPTION));
}

/// The spied request of a streamed body with one header.
fn streamed_with(name: &str, value: &str) -> SharedSpy {
    let (handler, spy) = make_handler(None);
    let mut content = Some("streamed content");
    let body = PumpStream::new(
        Box::new(move |_| Ok(content.take().map(PhpString::from))),
        &PhpArray::new(),
    )
    .unwrap();
    let request = post(
        "https://example.com/",
        &php_array![name => value],
        StreamSource::Stream(body),
    );
    wait(&handler.invoke(&request, &PhpArray::new()).unwrap());

    assert!(http_callback::is_callable(&option(&spy, "body")));
    spy
}

#[test]
fn testNegativeContentLengthIsNotForwarded() {
    let spy = streamed_with("Content-Length", "-1");
    assert!(!has_normalized(&spy, "content-length"));
}

#[test]
fn testTransferEncodingChunkedIsNotForwarded() {
    let spy = streamed_with("Transfer-Encoding", "chunked");
    assert!(!has_normalized(&spy, "transfer-encoding"));
}

#[rstest]
#[case::digest(php_array!["user", "pass", "digest"])]
#[case::negotiate(php_array!["user", "pass", "negotiate"])]
#[case::disabled(false)]
#[case::empty(PhpArray::new())]
#[case::oauth("oauth")]
fn testAuthThatCannotBeMappedSendsNoCredentials(#[case] auth: impl Into<Value>) {
    let auth: Value = auth.into();
    let (handler, spy) = make_handler(None);

    send(&handler, &php_array!["auth" => auth]);

    assert!(!has_normalized(&spy, "authorization"));
}

/// `new MockResponse('', ['http_code' => 302, 'response_headers' =>
/// ['Location: '.$url]])`.
fn location(url: &str) -> Arc<MockResponse> {
    let headers = php_array![format!("Location: {url}")];
    MockResponse::new(
        "",
        php_array!["http_code" => 302, "response_headers" => headers],
    )
}

/// The guzzle port has no `Client` and no `RedirectMiddleware`: like the
/// middleware, the test sends the next request with the number of redirects
/// while it holds the redirect response.
#[test]
fn testDefaultCredentialsAreSentOnlyToTheOriginOfTheFirstRequestOfRedirects() {
    let (sent, client) = crate::recorder::recorder(
        |url, options| (url.to_owned(), sent_header(options, "authorization")),
        |_, url, _| match url {
            "https://example.com/" => location("https://evil.example.org/"),
            "https://evil.example.org/" => location("/next"),
            "https://evil.example.org/next" => location("https://example.com/back"),
            _ => mock_response("ok", PhpArray::new()),
        },
    );
    let client = client
        .with_options(php_array!["auth_bearer" => "s3cr3t"])
        .unwrap();
    let handler = handler(client);

    let mut responses = Vec::new();
    let mut options = PhpArray::new();
    for (count, url) in (1_i64..).zip([
        "https://example.com/",
        "https://evil.example.org/",
        "https://evil.example.org/next",
        "https://example.com/back",
    ]) {
        responses.push(
            handler
                .invoke(&request("GET", url), &options)
                .unwrap()
                .wait(true)
                .unwrap(),
        );
        options.insert("__redirect_count", Value::Int(count));
    }

    let last = as_response(responses.last().unwrap()).unwrap();
    assert_eq!("ok", body(last));
    let bearer = || Some("Authorization: Bearer s3cr3t".to_owned());
    assert_eq!(
        vec![
            ("https://example.com/".to_owned(), bearer()),
            ("https://evil.example.org/".to_owned(), None),
            ("https://evil.example.org/next".to_owned(), None),
            ("https://example.com/back".to_owned(), bearer()),
        ],
        *lock(&sent)
    );
}

#[test]
fn testAuthOptionIsNotAppliedToRedirectsToOtherOrigins() {
    let (sent, client) = crate::recorder::recorder(
        |_, options| sent_header(options, "authorization"),
        |_, url, _| match url {
            "https://example.com/" => location("https://evil.example.org/"),
            "https://example.com/same" => location("/next"),
            _ => mock_response("ok", PhpArray::new()),
        },
    );
    let handler = handler(client);
    let options = php_array!["auth" => php_array!["user", "pass"]];
    let mut redirected = options.clone();
    redirected.insert("__redirect_count", Value::Int(1));
    let follow = |url, options| {
        let promise = handler.invoke(&request("GET", url), options).unwrap();
        promise.wait(true).unwrap();
        (promise, lock(&sent).last().cloned().flatten())
    };
    let basic = Some("Authorization: Basic dXNlcjpwYXNz".to_owned());

    // Guzzle 7 keeps the "auth" option when its RedirectMiddleware follows a redirect to another origin
    // Like the middleware, the test holds the redirect response while the next request is sent
    let (_redirect, authorization) = follow("https://example.com/", &options);
    assert_eq!(basic, authorization);

    assert_eq!(None, follow("https://evil.example.org/", &redirected).1);

    let (_redirect, _) = follow("https://example.com/same", &options);
    assert_eq!(basic, follow("https://example.com/next", &redirected).1);

    // A redirect that the handler did not see cannot be traced back to its origin
    assert_eq!(None, follow("https://example.com/other", &redirected).1);
}

#[test]
fn testNegativeCurlOptMaxRedirsIsIgnored() {
    let (handler, spy) = make_handler(None);

    let mut options = curl_options(&[(CURLOPT_MAXREDIRS, Value::Int(-1))]);
    options.insert("allow_redirects", Value::Array(php_array!["max" => 3]));
    send(&handler, &options);

    assert_eq!(Value::Int(3), option(&spy, "max_redirects"));
}

#[rstest]
#[case::one_key(&["YhKJKSzoTt2b5FP18fvpHo7fJYqQCjAa3HWY3tvRMwE="])]
#[case::several_keys(&[
    "YhKJKSzoTt2b5FP18fvpHo7fJYqQCjAa3HWY3tvRMwE=",
    "t62CeU2tQiqkexU74Gxa2eg7fRbEgoChTociMee9wno=",
])]
fn testCurlOptPinnedPublicKeyIsMappedToPeerFingerprint(#[case] expected_pins: &[&str]) {
    let (handler, spy) = make_handler(None);
    let keys: Vec<String> = expected_pins
        .iter()
        .map(|pin| format!("sha256//{pin}"))
        .collect();

    send(
        &handler,
        &curl_options(&[(CURLOPT_PINNEDPUBLICKEY, Value::from(keys.join(";")))]),
    );

    let expected_pins = PhpArray::list(expected_pins.iter().map(|&pin| Value::from(pin)));
    assert_eq!(
        Value::Array(php_array!["pin-sha256" => expected_pins]),
        option(&spy, "peer_fingerprint")
    );
    assert!(!extra_curl(&spy).contains_key(&Key::Int(CURLOPT_PINNEDPUBLICKEY)));
}

#[test]
fn testCurlOptPinnedPublicKeyFileIsRejected() {
    let (handler, _) = make_handler(None);
    let key = Value::from("/path/to/public-key.pem");
    let options = curl_options(&[(CURLOPT_PINNEDPUBLICKEY, key)]);

    let e = handler
        .invoke(&request("GET", "https://example.com/"), &options)
        .err()
        .unwrap();
    let message = assert_thrown(
        &e,
        "Symfony\\Component\\HttpClient\\Exception\\InvalidArgumentException",
    );
    assert!(
        message.contains("supports only \"sha256//\" hashes for CURLOPT_PINNEDPUBLICKEY"),
        "{message}"
    );
}

#[test]
fn testDefaultAllowRedirectsLetTheClientFollowRedirects() {
    let (handler, spy) = make_handler(None);

    send(
        &handler,
        &php_array![
            "allow_redirects" => php_array![
                "max" => 5,
                "protocols" => php_array!["http", "https"],
                "strict" => false,
                "referer" => false,
                "track_redirects" => false,
            ],
            "protocols" => php_array!["http", "https"],
        ],
    );

    assert_eq!(Value::Int(5), option(&spy, "max_redirects"));
}

/// `new MockResponse('', ['http_code' => 302, 'response_headers' =>
/// ['Location: '.$location]])`.
fn redirect(location: &str) -> Arc<MockResponse> {
    mock_response(
        "",
        php_array![
            "http_code" => 302,
            "response_headers" => php_array![format!("Location: {location}")],
        ],
    )
}

/// `new Client(['handler' => $withStack ? HandlerStack::create($handler) :
/// $handler])`.
fn guzzle(handler: &GuzzleHttpHandler, with_stack: bool) -> Client {
    let handler = handler.to_callable();
    let handler = if with_stack {
        Value::Object(HandlerStack::create(Some(handler)).unwrap())
    } else {
        handler
    };
    Client::new(php_array!["handler" => handler]).unwrap()
}

/// `provideHandlerStacks()`.
#[rstest]
#[case::handler(false)]
#[case::handler_stack(true)]
fn testAllowRedirectsSubOptionsAreHonored(#[case] with_stack: bool) {
    type Row = (String, String, Option<Value>, Option<String>);

    let requests: Log<Row> = Log::default();
    let log = Arc::clone(&requests);
    let handler = handler(MockHttpClient::with_factory(ResponseFactory::callback(
        move |method, url, options| {
            let url = String::from_utf8_lossy(url).into_owned();
            let max_redirects = options.get(&Key::from("max_redirects")).cloned();
            let referer = sent_header(options, "referer");
            lock(&log).push((method.to_owned(), url.clone(), max_redirects, referer));

            Ok(Returned::from(if url == "https://example.com/" {
                redirect("/next")
            } else {
                mock_response("ok", PhpArray::new())
            }))
        },
    )));
    let guzzle = guzzle(&handler, with_stack);

    let redirects = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&redirects);
    let on_redirect = guzzle::php::callable(move |arguments| {
        let uri = guzzle::php::as_uri(&arguments[2]).unwrap();
        lock(&seen).push(uri.to_php_string().to_string());
        Ok(Value::Null)
    });
    let options = php_array![
        "body" => "data",
        "allow_redirects" => php_array![
            "strict" => true,
            "referer" => true,
            "track_redirects" => true,
            "on_redirect" => on_redirect,
        ],
    ];
    let response = guzzle
        .post(&Value::from("https://example.com/"), options)
        .unwrap();
    let response = as_response(&response).unwrap();

    assert_eq!("ok", body(response));
    assert_eq!(vec!["https://example.com/next"], *lock(&redirects));
    let history: Vec<String> = response
        .get_header(b"X-Guzzle-Redirect-History")
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(vec!["https://example.com/next"], history);
    let row = |url: &str, referer: Option<&str>| {
        (
            "POST".to_owned(),
            url.to_owned(),
            Some(Value::Int(0)),
            referer.map(str::to_owned),
        )
    };
    assert_eq!(
        vec![
            row("https://example.com/", None),
            row(
                "https://example.com/next",
                Some("Referer: https://example.com/")
            ),
        ],
        *lock(&requests)
    );
}

/// The handler whose first URL redirects to `http`.
fn handler_that_redirects_to_http() -> (GuzzleHttpHandler, SharedSpy) {
    make_url_handler(|url| match url {
        "https://example.com/" => redirect("http://example.com/next"),
        "https://example.com/secure" => redirect("https://example.com/next"),
        _ => mock_response("ok", PhpArray::new()),
    })
}

/// The message of the `RequestException` of `$guzzle->get($url, $options)`.
#[track_caller]
fn rejected(guzzle: &Client, url: &str, options: &PhpArray) -> String {
    let e = guzzle
        .get(&Value::from(url), options.clone())
        .expect_err("the request should be rejected");
    assert!(
        guzzle::exception::instance_of(&e, REQUEST_EXCEPTION),
        "{e:?}"
    );
    as_transfer_exception(&e).unwrap().get_message().to_string()
}

const NOT_ALLOWED: &str =
    "The scheme \"http\" is not allowed by the \"protocols\" or \"curl\" request options.";

#[rstest]
#[case::handler(false)]
#[case::handler_stack(true)]
fn testRedirectToAProtocolThatIsNotAllowedIsRejected(#[case] with_stack: bool) {
    let (handler, spy) = handler_that_redirects_to_http();
    let guzzle = guzzle(&handler, with_stack);

    let options = php_array!["allow_redirects" => php_array!["protocols" => php_array!["https"]]];
    let message = rejected(&guzzle, "https://example.com/", &options);
    assert!(
        message.contains("does not use one of the allowed redirect protocols"),
        "{message}"
    );

    assert_eq!(Some("https://example.com/"), lock(&spy).url.as_deref());
    assert_eq!(Value::Int(0), option(&spy, "max_redirects"));
}

/// A request to `http`, and a redirect to it, are rejected with these
/// options.
#[track_caller]
fn assert_http_is_rejected(options: &PhpArray) {
    let (handler, spy) = handler_that_redirects_to_http();
    let guzzle = guzzle(&handler, false);

    assert_eq!(
        NOT_ALLOWED,
        rejected(&guzzle, "http://example.com/", options)
    );
    assert_eq!(None, lock(&spy).url);

    assert_eq!(
        NOT_ALLOWED,
        rejected(&guzzle, "https://example.com/", options)
    );
    assert_eq!(Some("https://example.com/"), lock(&spy).url.as_deref());
    assert_eq!(Value::Int(0), option(&spy, "max_redirects"));
    assert!(extra_curl(&spy).is_empty());
}

#[test]
fn testProtocolsOptionIsHonored() {
    assert_http_is_rejected(&php_array!["protocols" => php_array!["https"]]);
}

/// `$options` after `'allow_redirects' => ['max' => 5]`.
fn five_redirects(curl: &[(i64, Value)]) -> PhpArray {
    let mut options = curl_options(curl);
    options.insert("allow_redirects", Value::Array(php_array!["max" => 5]));
    options
}

const HTTP_AND_HTTPS: i64 = CURLPROTO_HTTP | CURLPROTO_HTTPS;

#[test]
fn testCurlOptProtocolsAreHonored() {
    assert_http_is_rejected(&curl_options(&[(
        CURLOPT_PROTOCOLS,
        Value::Int(CURLPROTO_HTTPS),
    )]));
    assert_http_is_rejected(&curl_options(&[(
        CURLOPT_PROTOCOLS_STR,
        Value::from("HTTPS"),
    )]));

    let (handler, spy) = make_handler(None);
    let both = Value::Int(HTTP_AND_HTTPS);
    send(&handler, &five_redirects(&[(CURLOPT_PROTOCOLS, both)]));
    assert_eq!(Value::Int(5), option(&spy, "max_redirects"));
}

#[test]
fn testCurlOptRedirProtocolsAreHonored() {
    for curl in [
        (CURLOPT_REDIR_PROTOCOLS, Value::Int(CURLPROTO_HTTPS)),
        (CURLOPT_REDIR_PROTOCOLS_STR, Value::from("HTTPS")),
    ] {
        let options = curl_options(&[curl]);
        let (handler, spy) = handler_that_redirects_to_http();
        let guzzle = guzzle(&handler, false);

        assert_eq!(
            NOT_ALLOWED,
            rejected(&guzzle, "https://example.com/", &options)
        );
        assert_eq!(Some("https://example.com/"), lock(&spy).url.as_deref());
        assert_eq!(Value::Int(0), option(&spy, "max_redirects"));
        assert!(extra_curl(&spy).is_empty());

        for (url, last) in [
            ("https://example.com/secure", "https://example.com/next"),
            ("http://example.com/", "http://example.com/"),
        ] {
            let response = guzzle.get(&Value::from(url), options.clone()).unwrap();
            assert_eq!("ok", body(as_response(&response).unwrap()));
            assert_eq!(Some(last), lock(&spy).url.as_deref());
        }
    }

    let (handler, spy) = make_handler(None);
    let both = Value::Int(HTTP_AND_HTTPS);
    send(
        &handler,
        &five_redirects(&[(CURLOPT_REDIR_PROTOCOLS, both)]),
    );
    assert_eq!(Value::Int(5), option(&spy, "max_redirects"));
}

#[rstest]
#[case::protocols(php_array!["protocols" => php_array!["https"]])]
#[case::curl_protocols(curl_options(&[(CURLOPT_PROTOCOLS, Value::Int(CURLPROTO_HTTPS))]))]
#[case::curl_redirect_protocols(
    curl_options(&[(CURLOPT_REDIR_PROTOCOLS, Value::Int(CURLPROTO_HTTPS))])
)]
fn testRestrictedProtocolsWithoutAllowRedirectsDisableRedirects(#[case] options: PhpArray) {
    let (handler, spy) = make_handler(None);

    send(&handler, &options);

    assert_eq!(Value::Int(0), option(&spy, "max_redirects"));
}

#[test]
fn testCurlOptMaxRedirsDoesNotTakeRedirectsAwayFromGuzzle() {
    let (handler, spy) = make_handler(None);

    let mut options = curl_options(&[(CURLOPT_MAXREDIRS, Value::Int(3))]);
    options.insert(
        "allow_redirects",
        Value::Array(php_array!["referer" => true]),
    );
    send(&handler, &options);

    assert_eq!(Value::Int(0), option(&spy, "max_redirects"));
}
