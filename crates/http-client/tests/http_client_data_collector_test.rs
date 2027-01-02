//! Port of Symfony\Component\HttpClient\Tests\DataCollector\HttpClientDataCollectorTest.php.
//!
//! The data provider is a table, run case by case. Upstream's
//! `fopen('data://text/plain,', 'r')` is an empty `php://temp` stream:
//! php-value has no `data://` wrapper.
//!
//! Upstream: symfony/http-client Tests/DataCollector/HttpClientDataCollectorTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Value, php_array};
use php2rs_rustfony_http_client::data_collector::http_client_data_collector::{
    HttpClientDataCollector, TracedClient,
};
use php2rs_rustfony_http_client::{
    CurlHttpClient, Exception, FactoryItem, HttpClientInterface, MockHttpClient, MockResponse,
    NativeHttpClient, Response, ResponseFactory, ResponseStream, TraceableHttpClient,
};
use rstest::rstest;
use symfony_http_kernel::data_collector::{DataCollectorInterface, LateDataCollectorInterface};

use crate::http_client_test_case::{closure, set_up};
use crate::php::{assoc, list, s};

/// A request of `httpClientThatHasTracedRequests()`.
struct TracedRequest {
    method: &'static str,
    url: &'static str,
    options: PhpArray,
}

fn req(method: &'static str, url: &'static str) -> TracedRequest {
    TracedRequest {
        method,
        url,
        options: PhpArray::new(),
    }
}

fn req_with(method: &'static str, url: &'static str, options: PhpArray) -> TracedRequest {
    TracedRequest {
        method,
        url,
        options,
    }
}

/// `httpClientThatHasTracedRequests()`.
fn http_client_that_has_traced_requests(
    traced_requests: Vec<TracedRequest>,
) -> Arc<TraceableHttpClient<NativeHttpClient>> {
    let http_client = Arc::new(TraceableHttpClient::new(
        NativeHttpClient::new(PhpArray::new(), 6).expect("the client"),
        None,
        None,
    ));

    for request in traced_requests {
        let response = http_client
            .request(request.method, request.url.as_bytes(), request.options)
            .unwrap();
        response.get_content(false).unwrap(); // disables exceptions from destructors
    }

    http_client
}

fn at(value: &Value, key: &str) -> Value {
    match value {
        Value::Array(array) => array.get(&Key::from(key)).cloned().unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

fn count(value: &Value) -> usize {
    match value {
        Value::Array(array) => array.len(),
        other => panic!("{other:?} is not an array"),
    }
}

fn clients(sut: &HttpClientDataCollector) -> Value {
    Value::Array(sut.get_clients())
}

/// The three clients of the count tests; the second asks for /404 with a
/// base URI when `base_uri` is set.
fn three_clients(sut: &mut HttpClientDataCollector, base_uri: bool) {
    let http_client1 = http_client_that_has_traced_requests(vec![
        req("GET", "http://localhost:8057/"),
        req("GET", "http://localhost:8057/301"),
    ]);
    let http_client2 = http_client_that_has_traced_requests(vec![if base_uri {
        req_with(
            "GET",
            "/404",
            assoc([("base_uri", s("http://localhost:8057/"))]),
        )
    } else {
        req("GET", "http://localhost:8057/404")
    }]);
    let http_client3 = http_client_that_has_traced_requests(vec![]);
    sut.register_client("http_client1", http_client1);
    sut.register_client("http_client2", http_client2);
    sut.register_client("http_client3", http_client3);
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testItCollectsRequestCount() {
    let _guard = set_up();
    let mut sut = HttpClientDataCollector::new();
    three_clients(&mut sut, false);
    assert_eq!(0, sut.get_request_count());
    sut.late_collect();
    assert_eq!(3, sut.get_request_count());
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testItCollectsErrorCount() {
    let _guard = set_up();
    let mut sut = HttpClientDataCollector::new();
    three_clients(&mut sut, true);
    assert_eq!(0, sut.get_error_count());
    sut.late_collect();
    assert_eq!(1, sut.get_error_count());
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testItCollectsErrorCountByClient() {
    let _guard = set_up();
    let mut sut = HttpClientDataCollector::new();
    three_clients(&mut sut, true);
    assert_eq!(PhpArray::new(), sut.get_clients());
    sut.late_collect();
    let collected_data = clients(&sut);
    assert_eq!(
        Value::Int(0),
        at(&at(&collected_data, "http_client1"), "error_count")
    );
    assert_eq!(
        Value::Int(1),
        at(&at(&collected_data, "http_client2"), "error_count")
    );
    assert_eq!(
        Value::Int(0),
        at(&at(&collected_data, "http_client3"), "error_count")
    );
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testItCollectsTracesByClient() {
    let _guard = set_up();
    let mut sut = HttpClientDataCollector::new();
    three_clients(&mut sut, true);
    assert_eq!(PhpArray::new(), sut.get_clients());
    sut.late_collect();
    let collected_data = clients(&sut);
    assert_eq!(
        2,
        count(&at(&at(&collected_data, "http_client1"), "traces"))
    );
    assert_eq!(
        1,
        count(&at(&at(&collected_data, "http_client2"), "traces"))
    );
    assert_eq!(
        0,
        count(&at(&at(&collected_data, "http_client3"), "traces"))
    );
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testItIsEmptyAfterReset() {
    let _guard = set_up();
    let http_client1 =
        http_client_that_has_traced_requests(vec![req("GET", "http://localhost:8057/")]);
    let mut sut = HttpClientDataCollector::new();
    sut.register_client("http_client1", http_client1);
    sut.late_collect();
    let collected_data = clients(&sut);
    assert_eq!(
        1,
        count(&at(&at(&collected_data, "http_client1"), "traces"))
    );
    sut.reset();
    assert_eq!(PhpArray::new(), sut.get_clients());
    assert_eq!(0, sut.get_error_count());
    assert_eq!(0, sut.get_request_count());
    assert!(Value::Float(0.0).identical(&Value::Float(sut.get_total_time())));
}

/// `$sut->getClients()['http_client']['traces']` after `lateCollect()`.
fn traces_of(http_client: Arc<dyn TracedClient>) -> Vec<Value> {
    let mut sut = HttpClientDataCollector::new();
    sut.register_client("http_client", http_client);
    sut.late_collect();
    let Value::Array(traces) = at(&at(&clients(&sut), "http_client"), "traces") else {
        panic!("traces is an array");
    };
    traces.values().cloned().collect()
}

#[test]
fn testItCollectsTimingAndSizeOfEachRequest() {
    let _guard = set_up();
    let traces = traces_of(http_client_that_has_traced_requests(vec![
        req("GET", "http://localhost:8057/"),
        req_with(
            "POST",
            "http://localhost:8057/post",
            assoc([("body", s("foo=0123456789"))]),
        ),
    ]));
    assert_eq!(2, traces.len());

    let positive = |value: Value| match value {
        Value::Float(value) => 0.0 < value,
        Value::Int(value) => 0 < value,
        _ => false,
    };
    assert!(matches!(at(&traces[0], "total_time"), Value::Float(_)));
    assert!(positive(at(&traces[0], "total_time")));
    assert!(matches!(at(&traces[0], "size_download"), Value::Int(_)));
    assert!(positive(at(&traces[0], "size_download")));
    assert_eq!(Value::Null, at(&traces[0], "size_upload"));

    assert!(matches!(at(&traces[1], "total_time"), Value::Float(_)));
    assert!(positive(at(&traces[1], "total_time")));
    assert!(positive(at(&traces[1], "size_download")));
    assert_eq!(Value::Int(14), at(&traces[1], "size_upload"));
}

/// `new TraceableHttpClient(new MockHttpClient($responses))` after a
/// request for each response.
fn traced_mock(responses: Vec<Arc<MockResponse>>) -> Arc<TraceableHttpClient<MockHttpClient>> {
    let count = responses.len();
    let factory = ResponseFactory::sequence(responses.into_iter().map(FactoryItem::from));
    let client = TraceableHttpClient::new(MockHttpClient::with_factory(factory), None, None);
    for _ in 0..count {
        client
            .request("GET", b"http://example.com/", PhpArray::new())
            .unwrap()
            .get_content(false)
            .unwrap();
    }
    Arc::new(client)
}

#[test]
fn testItSkipsEmptyTimingAndSize() {
    let traces = traces_of(traced_mock(vec![
        MockResponse::new(
            "",
            assoc([
                ("total_time", Value::Float(0.0)),
                ("size_download", Value::Int(0)),
                ("size_upload", Value::Int(0)),
            ]),
        ),
        MockResponse::new("hello", PhpArray::new()),
    ]));

    // an empty response body is a meaningful value, an empty request body is the default
    assert_eq!(Value::Null, at(&traces[0], "total_time"));
    assert_eq!(Value::Int(0), at(&traces[0], "size_download"));
    assert_eq!(Value::Null, at(&traces[0], "size_upload"));

    // transports that report no size at all are not reported either
    assert_eq!(Value::Null, at(&traces[1], "size_download"));
    assert_eq!(Value::Null, at(&traces[1], "size_upload"));
}

#[test]
fn testItCollectsTotalTime() {
    let client = |total_time: f64| {
        traced_mock(vec![MockResponse::new(
            "",
            assoc([("total_time", Value::Float(total_time))]),
        )])
    };
    let mut sut = HttpClientDataCollector::new();
    sut.register_client("http_client1", client(0.5));
    sut.register_client("http_client2", client(0.25));
    assert_eq!(Value::Float(0.0), Value::Float(sut.get_total_time()));
    sut.late_collect();

    assert_eq!(Value::Float(0.75), Value::Float(sut.get_total_time()));
}

/// The curl command of the only trace of a collector with one client.
fn curl_command(request: TracedRequest) -> Value {
    let mut sut = HttpClientDataCollector::new();
    sut.register_client(
        "http_client",
        http_client_that_has_traced_requests(vec![request]),
    );
    sut.late_collect();
    let collected_data = clients(&sut);
    let traces = at(&at(&collected_data, "http_client"), "traces");
    assert_eq!(1, count(&traces));
    let Value::Array(traces) = traces else {
        unreachable!()
    };
    at(
        traces.get(&Key::Int(0)).expect("the first trace"),
        "curlCommand",
    )
}

/// `str_replace(['"', "'"], '', $text)`.
fn unquoted(text: &[u8]) -> String {
    String::from_utf8_lossy(text)
        .chars()
        .filter(|&c| c != '"' && c != '\'')
        .collect()
}

/// `new class { public function __toString(): string { return 'tostringval'; } }`.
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
        Some(PhpString::from("tostringval"))
    }

    fn is_stringable(&self) -> bool {
        true
    }
}

/// `provideCurlRequests()`.
#[expect(clippy::too_many_lines, reason = "one data provider, as upstream's")]
fn provide_curl_requests() -> Vec<(&'static str, TracedRequest, &'static str)> {
    vec![
        (
            "GET",
            req("GET", "http://localhost:8057/json"),
            "curl \\
  --compressed \\
  --request GET \\
  --url http://localhost:8057/json \\
  --header Accept: */* \\
  --header Accept-Encoding: gzip \\
  --header User-Agent: Symfony HttpClient (Native)",
        ),
        (
            "GET with base uri",
            req_with(
                "GET",
                "1",
                assoc([("base_uri", s("http://localhost:8057/json/"))]),
            ),
            "curl \\
  --compressed \\
  --request GET \\
  --url http://localhost:8057/json/1 \\
  --header Accept: */* \\
  --header Accept-Encoding: gzip \\
  --header User-Agent: Symfony HttpClient (Native)",
        ),
        (
            "GET with resolve",
            req_with(
                "GET",
                "http://localhost:8057/json",
                assoc([(
                    "resolve",
                    Value::Array(assoc([
                        ("localhost", s("127.0.0.1")),
                        ("example.com", Value::Null),
                    ])),
                )]),
            ),
            "curl \\
  --compressed \\
  --resolve localhost:8057:127.0.0.1 \\
  --request GET \\
  --url http://localhost:8057/json \\
  --header Accept: */* \\
  --header Accept-Encoding: gzip \\
  --header User-Agent: Symfony HttpClient (Native)",
        ),
        (
            "POST with string body",
            req_with(
                "POST",
                "http://localhost:8057/json",
                assoc([("body", s("foo bar baz"))]),
            ),
            "curl \\
  --compressed \\
  --request POST \\
  --url http://localhost:8057/json \\
  --header Accept: */* \\
  --header Content-Length: 11 \\
  --header Content-Type: application/x-www-form-urlencoded \\
  --header Accept-Encoding: gzip \\
  --header User-Agent: Symfony HttpClient (Native) \\
  --data-raw foo bar baz",
        ),
        (
            "POST with array body",
            req_with(
                "POST",
                "http://localhost:8057/json",
                assoc([(
                    "body",
                    Value::Array(assoc([
                        ("foo", s("fooval")),
                        ("bar", s("barval")),
                        ("baz", s("bazval")),
                        (
                            "foobar",
                            Value::Array(assoc([("baz", s("bazval")), ("qux", s("quxval"))])),
                        ),
                        (
                            "bazqux",
                            Value::Array(list([s("bazquxval1"), s("bazquxval2")])),
                        ),
                        (
                            "object",
                            StdClass::object(assoc([
                                ("fooprop", s("foopropval")),
                                ("barprop", s("barpropval")),
                            ])),
                        ),
                        ("tostring", Value::new_object(Stringable)),
                    ])),
                )]),
            ),
            "curl \\
  --compressed \\
  --request POST \\
  --url http://localhost:8057/json \\
  --header Accept: */* \\
  --header Content-Type: application/x-www-form-urlencoded \\
  --header Content-Length: 211 \\
  --header Accept-Encoding: gzip \\
  --header User-Agent: Symfony HttpClient (Native) \\
  --data-raw foo=fooval --data-raw bar=barval --data-raw baz=bazval --data-raw foobar%5Bbaz%5D=bazval --data-raw foobar%5Bqux%5D=quxval --data-raw bazqux%5B0%5D=bazquxval1 --data-raw bazqux%5B1%5D=bazquxval2 --data-raw object%5Bfooprop%5D=foopropval --data-raw object%5Bbarprop%5D=barpropval --data-raw tostring=tostringval",
        ),
        // escapeshellarg on Windows replaces double quotes & percent signs with spaces
        (
            "GET with query",
            req_with(
                "GET",
                "http://localhost:8057/?foo=fooval&bar=barval",
                assoc([(
                    "query",
                    Value::Array(assoc([
                        ("bar", s("newbarval")),
                        (
                            "foobar",
                            Value::Array(assoc([("baz", s("bazval")), ("qux", s("quxval"))])),
                        ),
                        (
                            "bazqux",
                            Value::Array(list([s("bazquxval1"), s("bazquxval2")])),
                        ),
                    ])),
                )]),
            ),
            "curl \\
  --compressed \\
  --request GET \\
  --url http://localhost:8057/?foo=fooval&bar=newbarval&foobar[baz]=bazval&foobar[qux]=quxval&bazqux[0]=bazquxval1&bazqux[1]=bazquxval2 \\
  --header Accept: */* \\
  --header Accept-Encoding: gzip \\
  --header User-Agent: Symfony HttpClient (Native)",
        ),
        (
            "POST with json",
            req_with(
                "POST",
                "http://localhost:8057/json",
                assoc([(
                    "json",
                    Value::Array(assoc([(
                        "foo",
                        Value::Array(assoc([
                            ("bar", s("baz")),
                            (
                                "qux",
                                Value::Array(list([Value::Float(1.10), Value::Float(1.0)])),
                            ),
                            (
                                "fred",
                                Value::Array(list([
                                    s("<foo>"),
                                    s("'bar'"),
                                    s("\"baz\""),
                                    s("&belong&"),
                                ])),
                            ),
                        ])),
                    )])),
                )]),
            ),
            "curl \\
  --compressed \\
  --request POST \\
  --url http://localhost:8057/json \\
  --header Content-Type: application/json \\
  --header Accept: */* \\
  --header Content-Length: 121 \\
  --header Accept-Encoding: gzip \\
  --header User-Agent: Symfony HttpClient (Native) \\
  --data-raw {\"foo\":{\"bar\":\"baz\",\"qux\":[1.1,1.0],\"fred\":[\"\\u003Cfoo\\u003E\",\"\\u0027bar\\u0027\",\"\\u0022baz\\u0022\",\"\\u0026belong\\u0026\"]}}",
        ),
    ]
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testItGeneratesCurlCommandsAsExpected() {
    let _guard = set_up();
    for (name, request, expected_curl_command) in provide_curl_requests() {
        let curl_command = curl_command(request);
        let Value::String(curl_command) = curl_command else {
            panic!("{name}: {curl_command:?}");
        };

        assert_eq!(
            unquoted(expected_curl_command.as_bytes()),
            unquoted(curl_command.as_bytes()),
            "{name}"
        );
    }
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testItEscapesCurlCommandArgumentsForAPosixShell() {
    let _guard = set_up();
    let curl_command = curl_command(req_with(
        "POST",
        "http://localhost:8057/json",
        assoc([
            (
                "headers",
                Value::Array(assoc([
                    ("X-Shell", s("a`id`b $(id) & echo")),
                    ("X-Binary", s(b"a\xffb")),
                ])),
            ),
            ("body", s("it's `id` $(id)")),
        ]),
    ));
    let curl_command = curl_command.to_php_string().expect("a command");
    let contains = |needle: &[u8]| {
        curl_command
            .as_bytes()
            .windows(needle.len())
            .any(|window| window == needle)
    };

    assert!(contains(b"--header 'X-Shell: a`id`b $(id) & echo'"));
    assert!(contains(b"--header 'X-Binary: a\xffb'"));
    assert!(contains(b"--data-raw 'it'\\''s `id` $(id)'"));
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testItGeneratesCurlCommandsForPendingResponses() {
    let _guard = set_up();
    let http_client = Arc::new(TraceableHttpClient::new(
        CurlHttpClient::default_client(),
        None,
        None,
    ));
    let response = http_client
        .request(
            "POST",
            b"http://localhost:8057/timeout-body",
            assoc([("json", Value::Array(assoc([("foo", s("bar"))])))]),
        )
        .unwrap();
    response.get_status_code().unwrap();

    let mut sut = HttpClientDataCollector::new();
    sut.register_client("http_client", http_client);
    sut.late_collect();
    let traces = at(&at(&clients(&sut), "http_client"), "traces");
    let Value::Array(traces) = traces else {
        panic!("the traces");
    };
    let curl_command = at(traces.values().next().unwrap(), "curlCommand");
    let curl_command = curl_command.to_php_string().expect("a command");

    let curl_command = String::from_utf8_lossy(curl_command.as_bytes());
    assert!(curl_command.contains("--data-raw '{\"foo\":\"bar\"}'"));
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testItDoesNotFollowRedirectionsWhenGeneratingCurlCommands() {
    let _guard = set_up();
    let curl_command = curl_command(req_with(
        "GET",
        "http://localhost:8057/301",
        assoc([("auth_basic", s("foo:bar"))]),
    ));
    let curl_command = curl_command.to_php_string().expect("a command");
    assert_eq!(
        "curl \\
  --compressed \\
  --request GET \\
  --url http://localhost:8057/301 \\
  --header Accept: */* \\
  --header Authorization: Basic Zm9vOmJhcg== \\
  --header Accept-Encoding: gzip \\
  --header User-Agent: Symfony HttpClient (Native)",
        unquoted(curl_command.as_bytes())
    );
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testItDoesNotGeneratesCurlCommandsForUnsupportedBodyType() {
    let _guard = set_up();
    let curl_command = curl_command(req_with(
        "GET",
        "http://localhost:8057/json",
        assoc([("body", closure(|_| Ok(s(""))))]),
    ));
    assert_eq!(Value::Null, curl_command);
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testItDoesGenerateCurlCommandsForBigData() {
    let _guard = set_up();
    let curl_command = curl_command(req_with(
        "POST",
        "http://localhost:8057/json",
        assoc([("body", s("1".repeat(257_000)))]),
    ));
    assert_ne!(Value::Null, curl_command);
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testItDoesNotGeneratesCurlCommandsForUploadedFiles() {
    let _guard = set_up();
    let file = php2rs_compatibility_tools::value::stream::fopen(b"php://temp", b"r")
        .unwrap()
        .expect("the stream");
    let curl_command = curl_command(req_with(
        "POST",
        "http://localhost:8057/json",
        assoc([(
            "body",
            Value::Array(assoc([("file", Value::Resource(file))])),
        )]),
    ));
    assert_eq!(Value::Null, curl_command);
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testGeneratingCurlCommandForArraysWithResourcesAndUnreachableHost() {
    let _guard = set_up();
    let http_client = Arc::new(TraceableHttpClient::new(
        CurlHttpClient::default_client(),
        None,
        None,
    ));
    let file = php2rs_compatibility_tools::value::stream::fopen(b"php://temp", b"r")
        .unwrap()
        .expect("the stream");
    match http_client.request(
        "POST",
        b"http://localhast:8057/",
        assoc([(
            "body",
            Value::Array(assoc([("file", Value::Resource(file))])),
        )]),
    ) {
        Ok(response) => drop(response),
        Err(e) => assert!(e.is_a("Symfony\\Component\\HttpClient\\Exception\\TransportException")),
    }

    let mut sut = HttpClientDataCollector::new();
    sut.register_client("http_client", http_client);
    sut.late_collect();
    let collected_data = clients(&sut);
    let traces = at(&at(&collected_data, "http_client"), "traces");
    assert_eq!(1, count(&traces));
    let Value::Array(traces) = traces else {
        unreachable!()
    };
    let curl_command = at(
        traces.get(&Key::Int(0)).expect("the first trace"),
        "curlCommand",
    );
    assert_eq!(Value::Null, curl_command);
}

/// `new class extends MockHttpClient` with `$wasReset`.
struct ResetTrackingClient {
    client: MockHttpClient,
    was_reset: Arc<AtomicBool>,
}

impl HttpClientInterface for ResetTrackingClient {
    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response, Exception> {
        self.client.request(method, url, options)
    }

    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        self.client.stream(responses, timeout)
    }

    fn with_options(&self, _options: PhpArray) -> Result<Self, Exception> {
        unreachable!("withOptions() is not called")
    }

    fn reset(&self) {
        self.client.reset();

        self.was_reset.store(true, Ordering::SeqCst);
    }
}

type ResetCase = fn(&TraceableHttpClient<ResetTrackingClient>);

/// `provideClientIsResetWhenExpectedCases()`.
const CLIENT_IS_RESET_WHEN_EXPECTED_CASES: [(ResetCase, bool); 2] = [
    (
        |traceable_http_client| {
            let response = traceable_http_client
                .request("GET", b"http://localhost/", PhpArray::new())
                .unwrap();
            response.get_content(true).unwrap();
        },
        true,
    ),
    (|_| {}, false),
];

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testClientIsResetWhenExpected() {
    for (request, was_reset) in CLIENT_IS_RESET_WHEN_EXPECTED_CASES {
        let was_reset_flag = Arc::new(AtomicBool::new(false));
        let mock_http_client = ResetTrackingClient {
            client: MockHttpClient::with_factory(ResponseFactory::None),
            was_reset: Arc::clone(&was_reset_flag),
        };

        let mut sut = HttpClientDataCollector::new();
        let traceable_http_client =
            Arc::new(TraceableHttpClient::new(mock_http_client, None, None));
        sut.register_client("http_client", Arc::clone(&traceable_http_client) as _);
        request(&traceable_http_client);
        sut.late_collect();

        assert_eq!(was_reset, was_reset_flag.load(Ordering::SeqCst));
    }
}

/// `generateCurlCommandFromDebugInfo($debug, $url, $options)`.
fn curl_command_from_debug_info(debug: &str, url: &str, options: PhpArray) -> Option<String> {
    let response = MockResponse::new("", php_array!["debug" => debug]);
    let http_client = TraceableHttpClient::new(
        MockHttpClient::with_factory(ResponseFactory::response(response)),
        None,
        None,
    );
    http_client
        .request("GET", url.as_bytes(), options)
        .unwrap()
        .get_content(true)
        .unwrap();

    let traces = traces_of(Arc::new(http_client));
    at(&traces[0], "curlCommand")
        .as_string()
        .map(ToString::to_string)
}

const EXAMPLE: &str = "http://example.com/";

#[test]
fn testItGeneratesCurlCommandsWithEncodedFormData() {
    let body = php_array!["email" => "user@example.com", "text" => "a+b & c=d"];
    let curl_command = curl_command_from_debug_info(
        "> POST / HTTP/1.1\r\nHost: example.com\r\nContent-Length: 51\r\n\r\n",
        EXAMPLE,
        php_array!["body" => body],
    )
    .unwrap();

    assert!(
        curl_command
            .ends_with("--data-raw 'email=user%40example.com' --data-raw 'text=a%2Bb+%26+c%3Dd'"),
        "{curl_command}"
    );
}

#[rstest]
#[case::http(EXAMPLE, 80)]
#[case::https("https://example.com/", 443)]
fn testItUsesTheDefaultPortOfTheSchemeInResolve(#[case] url: &str, #[case] expected_port: i64) {
    let curl_command = curl_command_from_debug_info(
        "> GET / HTTP/1.1\r\nHost: example.com\r\n\r\n< HTTP/1.1 200 OK\r\n< \r\n",
        url,
        php_array!["resolve" => php_array!["example.com" => "127.0.0.1"]],
    )
    .unwrap();

    assert!(
        curl_command.contains(&format!(
            "--resolve 'example.com:{expected_port}:127.0.0.1'"
        )),
        "{curl_command}"
    );
}

#[test]
fn testItGeneratesCurlCommandsForTheFirstRequestOnly() {
    let request = "> GET / HTTP/1.1\r\nHost: example.com\r\nAccept: */*\r\n\r\n";
    let debug = format!(
        "{request}* Connection died, retrying a fresh connect (retry count: 1)\n{request}< HTTP/1.1 200 OK\r\n< \r\n"
    );

    assert_eq!(
        Some(
            "curl \\\n  --compressed \\\n  --request GET \\\n  --url 'http://example.com/' \\\n  --header 'Accept: */*'"
        ),
        curl_command_from_debug_info(&debug, EXAMPLE, PhpArray::new()).as_deref()
    );
}

#[test]
fn testItGeneratesCurlCommandsForTheRequestSentThroughAProxyTunnel() {
    let tunnel = "* Establishing HTTP proxy tunnel to example.com:443\n> CONNECT example.com:443 HTTP/1.1\r\nHost: example.com:443\r\nProxy-Authorization: Basic dXNlcjpwYXNz\r\nProxy-Connection: Keep-Alive\r\n\r\n< HTTP/1.1 200 Connection established\r\n< \r\n* CONNECT tunnel established, response 200\n";
    let request = "> GET / HTTP/1.1\r\nHost: example.com\r\nAccept: */*\r\n\r\n";
    let debug = format!("{tunnel}{request}< HTTP/1.1 200 OK\r\n< \r\n");

    assert_eq!(
        Some(
            "curl \\\n  --compressed \\\n  --request GET \\\n  --url 'https://example.com/' \\\n  --header 'Accept: */*'"
        ),
        curl_command_from_debug_info(&debug, "https://example.com/", PhpArray::new()).as_deref()
    );
}

#[test]
fn testItDoesNotGenerateCurlCommandsWhenTheProxyTunnelFails() {
    let tunnel = "> CONNECT example.com:443 HTTP/1.1\r\nHost: example.com:443\r\nProxy-Connection: Keep-Alive\r\n\r\n< HTTP/1.1 407 Proxy Authentication Required\r\n< \r\n";

    assert_eq!(
        None,
        curl_command_from_debug_info(tunnel, "https://example.com/", PhpArray::new())
    );
}

#[test]
fn testItDoesNotGenerateCurlCommandsWhenTheDebugInfoIsDisabled() {
    let debug = "Due to a bug in curl 7.64.0, the debug log is disabled; use another version to work around the issue.";

    assert_eq!(
        None,
        curl_command_from_debug_info(debug, EXAMPLE, PhpArray::new())
    );
}
