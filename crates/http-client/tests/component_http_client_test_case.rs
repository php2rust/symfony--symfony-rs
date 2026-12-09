//! Port of Symfony\Component\HttpClient\Tests\HttpClientTestCase.php: the
//! tests symfony/http-client adds to the contracts' reference tests (see
//! [`crate::http_client_test_case`]) for its own clients.
//!
//! The functions are generic over the same [`Harness`]; a client's test
//! file calls them from `#[test]` functions with upstream's names.
//! `toStream()` gives a [`ResponseResource`], php-value having no user
//! stream wrappers; its methods are PHP's stream functions. The HTTP/2
//! push tests need vulcain and an HTTP/2 client.
//!
//! Upstream: symfony/http-client Tests/HttpClientTestCase.php

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use php_value::{PhpArray, Value};
use symfony_http_client::callback::call;
use symfony_http_client::native_http_client::with_mocked_hosts;
use symfony_http_client::response::{AsyncResponse, ResponseResource, StreamWrapper};
use symfony_http_client::{HttpClientInterface, NoPrivateNetworkHttpClient, RetryableHttpClient};
use symfony_http_client_contracts::test::test_http_server::TestHttpServer;

use crate::http_client_test_case::{
    Harness, REDIRECTION, closure, expect_exception, options, request, text,
};
use crate::php::{assoc, at, list, s};

const INVALID_ARGUMENT: &str =
    "Symfony\\Component\\HttpClient\\Exception\\InvalidArgumentException";
const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\HttpClient\\Exception\\TransportException";

fn has(array: &PhpArray, name: &str) -> bool {
    array.get(&php_value::Key::from(name)).is_some()
}

fn contains_ignoring_case(haystack: &str, needle: &str) -> bool {
    haystack
        .to_ascii_lowercase()
        .contains(&needle.to_ascii_lowercase())
}

pub fn testRedirectToADifferentSchemeDropsCredentials<H: Harness>() {
    if !crate::test_redirect_server::start() {
        return;
    }
    let client = H::get_http_client("testRedirectToADifferentSchemeDropsCredentials");

    let response = request(
        &client,
        "GET",
        "https://127.0.0.1:8059/",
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

    assert_eq!(
        "http://127.0.0.1:8059/",
        text(&response.get_info(Some("url")))
    );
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

fn to_stream(response: &symfony_http_client::Response, throw: bool) -> ResponseResource {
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
        php_value::json::decode_assoc(body.as_bytes(), 512, true)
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
    let h = php_value::stream::fopen(b"php://temp", b"w+")
        .unwrap()
        .unwrap();
    to_stream(&response, true)
        .stream_copy_to_stream(&h)
        .unwrap();

    assert!(php_value::stream::rewind(&h).unwrap());
    let read = |n| {
        let data = php_value::stream::fread(&h, n).unwrap().unwrap();
        String::from_utf8_lossy(data.as_bytes()).into_owned()
    };
    assert_eq!(&"{\n    \"SERVER_PROTOCOL"[..10], read(10));
    assert_eq!("VER_PROTOCOL", read(12));
    assert!(!php_value::stream::feof(&h).unwrap());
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

fn pause(response: &symfony_http_client::Response, duration: f64) {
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
    pause(&response, 2.0);

    for item in client.stream(vec![Arc::clone(&response)], Some(0.5)) {
        let (_, chunk) = item.unwrap();
        assert!(chunk.is_timeout().unwrap());
        response.cancel();
    }
    drop(response);
    let elapsed = time.elapsed().as_secs_f64();
    assert!(2.0 > elapsed, "{elapsed}");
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
        .get(&php_value::Key::from("content-type"))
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

    let e = expect_exception(
        client.request("GET", b"http://localhost:8888", PhpArray::new()),
        TRANSPORT_EXCEPTION,
    );
    assert!(
        e.message()
            .to_string()
            .contains("Host \"localhost\" is blocked")
    );
}

pub fn testNoPrivateNetworkWithResolve<H: Harness<Client: 'static>>() {
    let client = H::get_http_client("testNoPrivateNetworkWithResolve");
    let client = NoPrivateNetworkHttpClient::new(client, None, &[]);

    let e = expect_exception(
        client.request(
            "GET",
            b"http://symfony.com",
            options([(
                "resolve",
                Value::Array(assoc([("symfony.com", s("127.0.0.1"))])),
            )]),
        ),
        TRANSPORT_EXCEPTION,
    );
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
    response: symfony_http_client::Response,
) -> Result<(), symfony_http_client::Exception> {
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

    let streamed: Result<(), symfony_http_client::Exception> = client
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
    let vars = php_value::json::decode_assoc(text(&first).as_bytes(), 512, true).unwrap();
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
