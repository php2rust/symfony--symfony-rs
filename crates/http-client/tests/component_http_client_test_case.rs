//! Port of Symfony\Component\HttpClient\Tests\HttpClientTestCase.php: the
//! tests symfony/http-client adds to the contracts' reference tests (see
//! [`crate::http_client_test_case`]) for its own clients.
//!
//! The functions are generic over the same [`Harness`]; a client's test
//! file calls them from `#[test]` functions with upstream's names.
//! Upstream's tests that need `toStream()`, `StreamWrapper`,
//! `NoPrivateNetworkHttpClient` or `RetryableHttpClient` are not ported
//! yet; the HTTP/2 push tests need vulcain and an HTTP/2 client.
//!
//! Upstream: symfony/http-client Tests/HttpClientTestCase.php

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use php_value::{PhpArray, Value};
use symfony_http_client::HttpClientInterface;
use symfony_http_client::callback::call;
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
