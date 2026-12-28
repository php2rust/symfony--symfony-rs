//! Port of Symfony\Component\HttpClient\Tests\RecorderHttpClientTest.php.
//!
//! The anonymous configurations of the class are one struct,
//! [`Configuration`]; the clients that must not reach the network, or that
//! capture their options, are [`Inner`].
//!
//! Upstream: symfony/http-client Tests/RecorderHttpClientTest.php

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, base64, php_array};
use php2rs_rustfony_http_client::recorder::{
    RecorderConfiguration, RecorderConfigurationInterface, RecorderMode,
};
use php2rs_rustfony_http_client::{
    Exception, FactoryItem, HttpClientInterface, MockHttpClient, MockResponse, RecorderHttpClient,
    Response, ResponseFactory, ResponseStream, Returned,
};
use symfony_clock::{Clock, MockClock, NativeClock};

use crate::har_file_test::global_clock;
use crate::http_client_test_case::{expect_exception, text};
use crate::php::{at, strings};

const NOT_FOUND: &str = "Symfony\\Component\\HttpClient\\Exception\\HarEntryNotFoundException";

/// `$this->harFile`, removed at the end of the test.
struct HarPath(PathBuf);

impl HarPath {
    fn new() -> Self {
        static NUMBER: AtomicUsize = AtomicUsize::new(0);
        let name = format!(
            "recorder_http_client_test_{}_{}.har",
            std::process::id(),
            NUMBER.fetch_add(1, Ordering::Relaxed)
        );
        Self(std::env::temp_dir().join(name))
    }

    /// `new RecorderConfiguration($mode, $this->harFile)`.
    fn configuration(&self, mode: RecorderMode) -> Arc<dyn RecorderConfigurationInterface> {
        Arc::new(RecorderConfiguration::new(
            mode,
            php2rs_compatibility_tools::value::path::from_path(&self.0),
        ))
    }

    /// `new RecorderHttpClient($inner, new RecorderConfiguration($mode,
    /// $this->harFile))`.
    fn client<C: HttpClientInterface + 'static>(
        &self,
        inner: C,
        mode: RecorderMode,
    ) -> RecorderHttpClient<C> {
        client(inner, self.configuration(mode), PhpArray::new())
    }

    /// A client in record mode over these responses.
    fn record<const N: usize>(
        &self,
        responses: [Arc<MockResponse>; N],
    ) -> RecorderHttpClient<MockHttpClient> {
        self.client(mock(responses), RecorderMode::Record)
    }

    /// A client in replay mode over `new MockHttpClient()`.
    fn replay(&self) -> RecorderHttpClient<MockHttpClient> {
        self.client(
            MockHttpClient::with_factory(ResponseFactory::None),
            RecorderMode::Replay,
        )
    }

    fn contents(&self) -> String {
        fs::read_to_string(&self.0).unwrap()
    }

    /// `json_decode(file_get_contents($this->harFile), true)`.
    fn har(&self) -> PhpArray {
        match php2rs_compatibility_tools::value::json::decode_assoc(
            self.contents().as_bytes(),
            512,
            false,
        ) {
            Ok(Value::Array(har)) => har,
            other => panic!("not a JSON object: {other:?}"),
        }
    }

    /// `$har['log']['entries']`.
    fn entries(&self) -> Vec<PhpArray> {
        array(at(&array(at(&self.har(), "log")), "entries"))
            .values()
            .map(array)
            .collect()
    }
}

impl Drop for HarPath {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn client<C: HttpClientInterface + 'static>(
    inner: C,
    configuration: Arc<dyn RecorderConfigurationInterface>,
    default_options: PhpArray,
) -> RecorderHttpClient<C> {
    RecorderHttpClient::new(inner, Some(configuration), None, default_options).unwrap()
}

/// `new MockHttpClient($responses)`.
fn mock<const N: usize>(responses: [Arc<MockResponse>; N]) -> MockHttpClient {
    MockHttpClient::with_factory(ResponseFactory::sequence(responses.map(FactoryItem::from)))
}

/// `new MockResponse($body, ['http_code' => $code])`.
fn response(body: &str, code: i64) -> Arc<MockResponse> {
    MockResponse::new(body, php_array!["http_code" => code])
}

fn with_header(body: &[u8], name: &str, value: &str) -> Arc<MockResponse> {
    MockResponse::new(
        body,
        php_array!["http_code" => 200, "response_headers" => php_array![name => value]],
    )
}

fn array(value: &Value) -> PhpArray {
    value.as_array().cloned().expect("an array")
}

/// `$entry[$part][$name]`.
fn of(entry: &PhpArray, part: &str, name: &str) -> Value {
    at(&array(at(entry, part)), name).clone()
}

/// `$entry['request']['postData'][$name]`.
fn post_data(entry: &PhpArray, name: &str) -> String {
    text(at(&array(&of(entry, "request", "postData")), name))
}

/// `$entry['response']['content'][$name]`.
fn content(entry: &PhpArray, name: &str) -> String {
    text(at(&array(&of(entry, "response", "content")), name))
}

/// The value of a request header of the entry.
fn header(entry: &PhpArray, name: &str) -> Option<String> {
    array(&of(entry, "request", "headers"))
        .values()
        .map(array)
        .find(|header| text(at(header, "name")).eq_ignore_ascii_case(name))
        .map(|header| text(at(&header, "value")))
}

fn request<C: HttpClientInterface>(
    client: &C,
    method: &str,
    url: &str,
    options: PhpArray,
) -> Response {
    client.request(method, url.as_bytes(), options).unwrap()
}

fn get<C: HttpClientInterface>(client: &C, url: &str) -> Response {
    request(client, "GET", url, PhpArray::new())
}

/// `$response->getContent($throw)`.
fn body(response: &Response, throw: bool) -> String {
    response.get_content(throw).unwrap().to_string()
}

/// An inner client that keeps the options it is given; without a client it
/// must not be reached.
struct Inner {
    client: Option<MockHttpClient>,
    captured_options: Arc<Mutex<PhpArray>>,
}

impl HttpClientInterface for Inner {
    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response, Exception> {
        let Some(client) = &self.client else {
            return Err(Exception::other(
                "LogicException",
                "The network must never be reached in replay mode.",
            ));
        };
        *self.captured_options.lock().unwrap() = options.clone();
        client.request(method, url, options)
    }

    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        match &self.client {
            Some(client) => client.stream(responses, timeout),
            None => unreachable!("not implemented"),
        }
    }

    fn with_options(&self, _options: PhpArray) -> Result<Self, Exception> {
        unreachable!("not used")
    }
}

fn unreachable_network() -> Inner {
    Inner {
        client: None,
        captured_options: Arc::default(),
    }
}

/// The anonymous configurations: they consume nothing, `$mode` can change
/// and the misses are kept.
struct Configuration {
    mode: Mutex<RecorderMode>,
    har_file_path: Vec<u8>,
    misses: Mutex<Vec<String>>,
}

impl Configuration {
    fn new(mode: RecorderMode, har: &HarPath) -> Arc<Self> {
        Arc::new(Self {
            mode: Mutex::new(mode),
            har_file_path: php2rs_compatibility_tools::value::path::from_path(&har.0),
            misses: Mutex::default(),
        })
    }
}

impl RecorderConfigurationInterface for Configuration {
    fn get_mode(&self) -> RecorderMode {
        *self.mode.lock().unwrap()
    }

    fn get_har_file_path(&self) -> Vec<u8> {
        self.har_file_path.clone()
    }

    fn get_consumed_entries(&self) -> Vec<usize> {
        Vec::new()
    }

    fn consume_entry(&self, _index: usize) {}

    fn report_miss(&self, method: &str, url: &[u8]) {
        let miss = format!("{method} {}", String::from_utf8_lossy(url));
        self.misses.lock().unwrap().push(miss);
    }
}

#[test]
fn testReplayMissingFileThrowsWithoutTouchingTheNetwork() {
    let har = HarPath::new();
    let recorder = har.client(unreachable_network(), RecorderMode::Replay);

    expect_exception(
        recorder.request("GET", b"https://example.com/missing", PhpArray::new()),
        NOT_FOUND,
    );
}

#[test]
fn testRecordThenReplayRoundTrip() {
    let har = HarPath::new();
    let recorder = har.record([with_header(
        b"{\"ok\":true}",
        "content-type",
        "application/json",
    )]);

    let response = get(&recorder, "https://example.com/ok");
    assert_eq!(200, response.get_status_code().unwrap());
    assert_eq!("{\"ok\":true}", body(&response, true));

    assert!(har.0.is_file());

    let creator = array(at(&array(at(&har.har(), "log")), "creator"));
    assert_eq!("symfony/http-client", text(at(&creator, "name")));
    assert_ne!("", text(at(&creator, "version")));

    let replayed = get(&har.replay(), "https://example.com/ok");
    assert_eq!(200, replayed.get_status_code().unwrap());
    assert_eq!("{\"ok\":true}", body(&replayed, true));
}

#[test]
fn testMissingModeRecordsOnMiss() {
    let har = HarPath::new();
    let recorder = har.client(mock([response("recorded", 200)]), RecorderMode::Missing);

    let response = get(&recorder, "https://example.com/first-run");

    assert_eq!("recorded", body(&response, true));
    assert!(har.0.is_file());
}

#[test]
fn testRedactsSensitiveHeadersAndQueryAndBodyOnRecordButStaysReplayable() {
    let har = HarPath::new();
    let recorder = har.record([response("secret-response", 200)]);

    let options = php_array![
        "headers" => php_array!["Authorization" => "Bearer super-secret-token"],
        "body" => r#"{"username":"bob","password":"hunter2"}"#,
    ];
    let url = "https://example.com/login?token=abc123&foo=bar";

    body(&request(&recorder, "POST", url, options.clone()), true);

    let entry = &har.entries()[0];
    let recorded_url = text(&of(entry, "request", "url"));
    assert!(!recorded_url.contains("abc123"));
    assert!(recorded_url.contains("foo=bar"));

    let authorization = header(entry, "authorization").unwrap();
    assert!(!authorization.contains("super-secret-token"));

    let stored = post_data(entry, "text");
    assert!(stored.contains("\"username\":\"bob\""));
    assert!(!stored.contains("hunter2"));

    let replayed = request(&har.replay(), "POST", url, options);
    assert_eq!("secret-response", body(&replayed, true));
}

#[test]
fn testStreamDoesNotThrow() {
    let har = HarPath::new();
    let recorder = har.client(mock([response("streamed", 200)]), RecorderMode::Passthrough);

    let response = get(&recorder, "https://example.com/stream");

    let mut chunks = String::new();
    for item in recorder.stream(vec![response], None) {
        chunks += &item.unwrap().1.get_content().unwrap().to_string();
    }

    assert_eq!("streamed", chunks);
}

#[test]
fn testReplayMissingEntryThrowsDedicatedException() {
    let har = HarPath::new();
    let recorder = har.record([response("recorded", 200)]);

    body(&get(&recorder, "https://example.com/a"), true);

    expect_exception(
        har.replay()
            .request("GET", b"https://example.com/other", PhpArray::new()),
        NOT_FOUND,
    );
}

/// The contents of the responses for `/a` and `/b`, streamed together.
fn stream_both<C: HttpClientInterface>(client: &C) -> Vec<(String, String)> {
    let responses = ["https://example.com/a", "https://example.com/b"]
        .map(|url| get(client, url))
        .to_vec();
    let mut result: Vec<(String, String)> = Vec::new();
    for item in client.stream(responses, None) {
        let (response, chunk) = item.unwrap();
        let url = text(&response.get_info(Some("url")));
        let content = chunk.get_content().unwrap().to_string();
        match result.iter_mut().find(|(known, _)| *known == url) {
            Some((_, body)) => body.push_str(&content),
            None => result.push((url, content)),
        }
    }
    result
}

fn both() -> Vec<(String, String)> {
    [
        ("https://example.com/a", "a"),
        ("https://example.com/b", "b"),
    ]
    .map(|(url, body)| (url.to_owned(), body.to_owned()))
    .to_vec()
}

#[test]
fn testReplayStreamsSeveralResponsesTogether() {
    let har = HarPath::new();
    let recorder = har.record([response("a", 200), response("b", 200)]);

    body(&get(&recorder, "https://example.com/a"), true);
    body(&get(&recorder, "https://example.com/b"), true);

    assert_eq!(both(), stream_both(&har.replay()));
}

#[test]
fn testRecordStreamsSeveralResponsesTogether() {
    let har = HarPath::new();
    let recorder = har.record([response("a", 200), response("b", 200)]);

    assert_eq!(both(), stream_both(&recorder));
    assert_eq!(2, har.entries().len());
}

#[test]
fn testRecordsBinaryBodiesAsBase64() {
    let har = HarPath::new();
    let binary_body = b"\xFF\xFE\x00bin".as_slice();
    let recorder = har.record([with_header(
        binary_body,
        "content-type",
        "application/octet-stream",
    )]);
    let response = get(&recorder, "https://example.com/bin");

    assert_eq!(binary_body, response.get_content(true).unwrap().as_bytes());

    let entry = &har.entries()[0];
    assert_eq!("base64", content(entry, "encoding"));
    assert_eq!(
        binary_body,
        base64::decode(content(entry, "text").as_bytes())
    );

    let replayed = get(&har.replay(), "https://example.com/bin");
    assert_eq!(binary_body, replayed.get_content(true).unwrap().as_bytes());
}

#[test]
fn testJsonOptionIsRecordedAsRequestBody() {
    let har = HarPath::new();
    let recorder = har.record(
        ["one", "two"].map(|body| with_header(body.as_bytes(), "content-type", "application/json")),
    );

    let json = |a: i64| php_array!["json" => php_array!["a" => a]];
    let url = "https://example.com/items";
    body(&request(&recorder, "POST", url, json(1)), true);
    body(&request(&recorder, "POST", url, json(2)), true);

    let entries = har.entries();
    assert_eq!(2, entries.len());
    assert_eq!("{\"a\":1}", post_data(&entries[0], "text"));
    assert_eq!("application/json", post_data(&entries[0], "mimeType"));
    assert_eq!("{\"a\":2}", post_data(&entries[1], "text"));
    assert_eq!("application/json", post_data(&entries[1], "mimeType"));

    let replayed = request(&har.replay(), "POST", url, json(2));
    assert_eq!("two", body(&replayed, true));
}

#[test]
fn testArrayBodyIsRecordedAsFormEncoded() {
    let har = HarPath::new();
    let recorder = har.record([with_header(b"form-response", "content-type", "text/html")]);
    let options = php_array!["body" => php_array!["x" => "y"]];
    body(
        &request(&recorder, "POST", "https://example.com/form", options),
        true,
    );

    let entry = &har.entries()[0];
    assert_eq!("x=y", post_data(entry, "text"));
    assert_eq!(
        "application/x-www-form-urlencoded",
        post_data(entry, "mimeType")
    );
}

#[test]
fn testRelativeUrlIsResolvedWithDefaultOptions() {
    let har = HarPath::new();
    let default_options = php_array!["base_uri" => "https://example.com"];
    let recorder = client(
        mock([response("relative-response", 200)]),
        har.configuration(RecorderMode::Record),
        default_options.clone(),
    );

    body(&get(&recorder, "/rel"), true);

    assert_eq!(
        "https://example.com/rel",
        text(&of(&har.entries()[0], "request", "url"))
    );

    let replay = client(
        MockHttpClient::with_factory(ResponseFactory::None),
        har.configuration(RecorderMode::Replay),
        default_options,
    );

    assert_eq!("relative-response", body(&get(&replay, "/rel"), true));
}

#[test]
fn testAuthBearerIsRecordedAsRedactedAuthorizationHeader() {
    let har = HarPath::new();
    let recorder = har.record([response("auth-response", 200)]);
    let options = php_array!["auth_bearer" => "tok"];
    body(
        &request(&recorder, "GET", "https://example.com/auth", options),
        true,
    );

    let authorization = header(&har.entries()[0], "authorization").unwrap();
    assert!(authorization.contains("[REDACTED]"));
    assert!(!authorization.contains("tok"));
}

#[test]
fn testRedactsTokenEndpointResponseBodyOnRecordAndReplaysIt() {
    let har = HarPath::new();
    let given = r#"{"access_token":"a-long-secret-access-token-value","token_type":"Bearer"}"#;
    let recorder = har.record([MockResponse::new(
        given,
        php_array![
            "http_code" => 200,
            "response_headers" => php_array![
                "content-type" => "application/json",
                "content-length" => given.len().to_string(),
            ],
        ],
    )]);

    let url = "https://example.com/token";
    body(&request(&recorder, "POST", url, PhpArray::new()), true);

    let entry = &har.entries()[0];
    let stored = content(entry, "text");
    assert_eq!(
        r#"{"access_token":"[REDACTED]","token_type":"Bearer"}"#,
        stored
    );
    let length =
        Value::Array(php_array!["name" => "content-length", "value" => stored.len().to_string()]);
    assert!(
        array(&of(entry, "response", "headers"))
            .values()
            .any(|header| header.identical(&length))
    );

    assert_eq!(
        php_array!["access_token" => "[REDACTED]", "token_type" => "Bearer"],
        request(&har.replay(), "POST", url, PhpArray::new())
            .to_array(true)
            .unwrap()
    );
}

#[test]
fn testReplayKeepsTheContentLengthOfAHeadResponse() {
    let har = HarPath::new();
    let recorder = har.record([with_header(b"", "content-length", "1234")]);
    let url = "https://example.com/file.zip";
    body(&request(&recorder, "HEAD", url, PhpArray::new()), true);

    let headers = request(&har.replay(), "HEAD", url, PhpArray::new())
        .get_headers(true)
        .unwrap();
    assert_eq!(["1234"], *strings(at(&headers, "content-length")));
}

#[test]
fn testReplayModeDoesNotRecordOnMiss() {
    let har = HarPath::new();
    let recorder = har.record([response("recorded", 200)]);

    body(&get(&recorder, "https://example.com/a"), true);

    let replay = har.client(unreachable_network(), RecorderMode::Replay);

    expect_exception(
        replay.request("GET", b"https://example.com/b", PhpArray::new()),
        NOT_FOUND,
    );
}

#[test]
fn testConfigurationIsReadOnEveryRequest() {
    let har = HarPath::new();
    let configuration = Configuration::new(RecorderMode::Passthrough, &har);
    let recorder = client(
        mock([response("live", 200), response("recorded", 200)]),
        Arc::clone(&configuration) as Arc<dyn RecorderConfigurationInterface>,
        PhpArray::new(),
    );

    assert_eq!(
        "live",
        body(&get(&recorder, "https://example.com/test"), true)
    );
    assert!(!har.0.exists());

    *configuration.mode.lock().unwrap() = RecorderMode::Record;

    body(&get(&recorder, "https://example.com/test2"), true);
    assert!(har.0.is_file());
}

/// The options the inner client gets for a request in this mode.
fn captured_options(mode: RecorderMode, options: PhpArray) -> PhpArray {
    let har = HarPath::new();
    let captured_options = Arc::<Mutex<PhpArray>>::default();
    let inner = Inner {
        client: Some(mock([response("body", 200)])),
        captured_options: Arc::clone(&captured_options),
    };
    let recorder = har.client(inner, mode);
    body(
        &request(&recorder, "GET", "https://example.com/x", options),
        true,
    );
    captured_options.lock().unwrap().clone()
}

#[test]
fn testPassthroughDoesNotNormalizeOptions() {
    let captured = captured_options(
        RecorderMode::Passthrough,
        php_array!["headers" => php_array!["X-Foo" => "bar"]],
    );

    assert!(!captured.contains_key(&Key::from("normalized_headers")));
}

#[test]
fn testRecordDoesNotInventTimeoutAndMaxRedirectsForTheInnerClient() {
    let captured = captured_options(RecorderMode::Record, PhpArray::new());

    assert!(!captured.contains_key(&Key::from("timeout")));
    assert!(!captured.contains_key(&Key::from("max_redirects")));
}

#[test]
fn testReplayedJsonBodyIsByteIdenticalWhenNothingWasRedacted() {
    let har = HarPath::new();
    let given = r#"{"url":"https://x/y","name":"caf\u00e9"}"#;
    let recorder = har.record([with_header(
        given.as_bytes(),
        "content-type",
        "application/json",
    )]);
    body(&get(&recorder, "https://example.com/test"), true);

    let replayed = get(&har.replay(), "https://example.com/test");

    assert_eq!(given, body(&replayed, true));
}

#[test]
fn testReplayMatchesWhenTheQueryOptionIsUsed() {
    let har = HarPath::new();
    let recorder = har.record([response("payload", 200)]);
    let options = php_array!["query" => php_array!["token" => "secret", "foo" => "bar"]];
    let url = "https://example.com/x";
    body(&request(&recorder, "GET", url, options.clone()), true);

    let replayed = request(&har.replay(), "GET", url, options);

    assert_eq!("payload", body(&replayed, true));
}

/// A mock client that counts its calls; `$status` gives the status of a
/// call, which is also the body.
fn counting(status: fn(usize) -> i64) -> (Arc<AtomicUsize>, MockHttpClient) {
    let calls = Arc::new(AtomicUsize::new(0));
    let network_calls = Arc::clone(&calls);
    let client = MockHttpClient::with_factory(ResponseFactory::callback(move |_, _, _| {
        let status = status(calls.fetch_add(1, Ordering::Relaxed) + 1);
        Ok(Returned::from(response(&status.to_string(), status)))
    }));
    (network_calls, client)
}

#[test]
fn testMissingModeDoesNotHitTheNetworkWhenTheFixtureHasTheResponse() {
    let har = HarPath::new();
    let recorder = har.record([response("payload", 200)]);
    let options = php_array!["query" => php_array!["token" => "secret"]];
    let url = "https://example.com/x";
    body(&request(&recorder, "GET", url, options.clone()), true);

    let (network_calls, inner) = counting(|_| 200);
    let replay = har.client(inner, RecorderMode::Missing);
    body(&request(&replay, "GET", url, options), true);

    assert_eq!(0, network_calls.load(Ordering::Relaxed));
}

/// Records a 500 and a 200 response for the same request.
fn record_flaky(har: &HarPath) {
    let recorder = har.record([response("server error", 500), response("recovered", 200)]);

    body(&get(&recorder, "https://example.com/flaky"), false);
    body(&get(&recorder, "https://example.com/flaky"), false);
}

#[test]
fn testSequentialResponsesToTheSameRequestAreAllRecorded() {
    let har = HarPath::new();
    record_flaky(&har);

    let statuses: Vec<Value> = har
        .entries()
        .iter()
        .map(|entry| of(entry, "response", "status"))
        .collect();
    assert_eq!(vec![Value::Int(500), Value::Int(200)], statuses);
}

#[test]
fn testSequentialResponsesAreReplayedInOrder() {
    let har = HarPath::new();
    record_flaky(&har);

    let replay = har.replay();
    for status in [500, 200, 200] {
        let response = get(&replay, "https://example.com/flaky");
        assert_eq!(status, response.get_status_code().unwrap());
    }
}

#[test]
fn testUnconsumedResponseIsNotRecorded() {
    let har = HarPath::new();
    let recorder = har.record([response("body", 200)]);

    drop(get(&recorder, "https://example.com/test"));

    assert!(!har.0.exists());
}

#[test]
fn testStatusOnlyConsumptionIsNotRecordedWithAnEmptyBody() {
    let har = HarPath::new();
    let recorder = har.record([response("body", 200)]);

    let response = get(&recorder, "https://example.com/test");
    response.get_status_code().unwrap();
    drop(response);

    assert!(!har.0.exists());
}

#[test]
fn testWithOptionsMergesTheRecorderDefaultOptions() {
    let har = HarPath::new();
    let recorder = har
        .record([response("body", 200)])
        .with_options(php_array!["base_uri" => "https://example.com"])
        .unwrap();
    body(&get(&recorder, "/rel"), true);

    assert_eq!(
        "https://example.com/rel",
        text(&of(&har.entries()[0], "request", "url"))
    );
}

#[test]
fn testWithOptionsKeepsTheQueryOfPreviousCalls() {
    let har = HarPath::new();
    let recorder = har
        .record([response("body", 200)])
        .with_options(php_array![
            "base_uri" => "https://example.com",
            "query" => php_array!["a" => "a"],
        ])
        .unwrap()
        .with_options(php_array!["timeout" => 5])
        .unwrap();
    body(&get(&recorder, "/rel"), true);

    assert_eq!(
        "https://example.com/rel?a=a",
        text(&of(&har.entries()[0], "request", "url"))
    );
}

#[test]
fn testWithOptionsHeadersAreRecorded() {
    let har = HarPath::new();
    let recorder = har
        .record([response("body", 200)])
        .with_options(php_array!["headers" => php_array!["X-Foo" => "bar"]])
        .unwrap();
    body(&get(&recorder, "https://example.com/test"), true);

    assert_eq!(Some("bar".to_owned()), header(&har.entries()[0], "x-foo"));
}

/// `$entry['request']['url']` of each entry.
fn urls(har: &HarPath) -> Vec<String> {
    har.entries()
        .iter()
        .map(|entry| text(&of(entry, "request", "url")))
        .collect()
}

#[test]
fn testRecordModeAppendsAcrossInstancesOfOneSession() {
    let har = HarPath::new();
    let configuration = har.configuration(RecorderMode::Record);

    for name in ["first", "second"] {
        let recorder = client(
            mock([response(name, 200)]),
            Arc::clone(&configuration),
            PhpArray::new(),
        );
        body(
            &get(&recorder, &format!("https://example.com/{name}")),
            true,
        );
    }

    assert_eq!(
        vec!["https://example.com/first", "https://example.com/second"],
        urls(&har)
    );
}

#[test]
fn testMissingModeAppendsToTheExistingFixture() {
    let har = HarPath::new();
    let recorder = har.record([response("first", 200)]);
    body(&get(&recorder, "https://example.com/a"), true);

    let replay = har.client(mock([response("second", 200)]), RecorderMode::Missing);
    body(&get(&replay, "https://example.com/b"), true);

    assert_eq!(2, har.entries().len());
}

#[test]
fn testReplayCursorSurvivesTheClientBeingRecreated() {
    let har = HarPath::new();
    let url = "https://example.com/job";
    let recorder = har.record([response("", 202), response("", 200)]);
    body(&get(&recorder, url), true);
    body(&get(&recorder, url), true);

    let configuration = har.configuration(RecorderMode::Replay);

    for status in [202, 200] {
        let replay = client(
            MockHttpClient::with_factory(ResponseFactory::None),
            Arc::clone(&configuration),
            PhpArray::new(),
        );
        assert_eq!(status, get(&replay, url).get_status_code().unwrap());
    }
}

#[test]
fn testMissingModeRecordsEveryStepOfAPolling() {
    let har = HarPath::new();
    let url = "https://example.com/job";
    let (network_calls, inner) = counting(|call| if 2 == call { 200 } else { 202 });
    let recorder = har.client(inner, RecorderMode::Missing);

    assert_eq!("202", body(&get(&recorder, url), true));
    assert_eq!("200", body(&get(&recorder, url), true));
    assert_eq!(2, network_calls.load(Ordering::Relaxed));

    let replay = har.replay();

    assert_eq!(202, get(&replay, url).get_status_code().unwrap());
    assert_eq!(200, get(&replay, url).get_status_code().unwrap());
}

#[test]
fn testMissingModeDoesNotServeAnEntryRecordedDuringTheSession() {
    let har = HarPath::new();
    let url = "https://example.com/items";
    let inner = mock([response("[]", 200), response("", 201), response("[1]", 200)]);
    let recorder = har.client(inner, RecorderMode::Missing);

    assert_eq!("[]", body(&get(&recorder, url), true));
    let created = request(&recorder, "POST", url, PhpArray::new());
    assert_eq!(201, created.get_status_code().unwrap());
    assert_eq!("[1]", body(&get(&recorder, url), true));
}

#[test]
fn testAMissIsReportedWithTheRedactedUrl() {
    let har = HarPath::new();
    let recorder = har.record([response("recorded", 200)]);
    body(&get(&recorder, "https://example.com/a"), true);

    let configuration = Configuration::new(RecorderMode::Replay, &har);
    let replay = client(
        MockHttpClient::with_factory(ResponseFactory::None),
        Arc::clone(&configuration) as Arc<dyn RecorderConfigurationInterface>,
        PhpArray::new(),
    );
    let e = expect_exception(
        replay.request(
            "GET",
            b"https://example.com/b?access_token=s3cr3t",
            PhpArray::new(),
        ),
        NOT_FOUND,
    );
    assert!(!e.message().to_string().contains("s3cr3t"));

    assert_eq!(
        vec!["GET https://example.com/b?access_token=%5BREDACTED%5D"],
        *configuration.misses.lock().unwrap()
    );
}

#[test]
fn testTheBoundaryOfAMultipartBodyIsFixed() {
    let har = HarPath::new();
    let multipart = |boundary: &str| {
        php_array![
            "headers" => php_array![
                "Content-Type" => format!("multipart/form-data; boundary={boundary}"),
            ],
            "body" => format!("--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.txt\"\r\n\r\nAAA\r\n--{boundary}--\r\n"),
        ]
    };
    let url = "https://example.com/upload";

    let recorder = har.record([response("stored", 201)]);
    body(&request(&recorder, "POST", url, multipart("Rand0m1")), true);

    let entry = &har.entries()[0];
    assert!(!har.contents().contains("Rand0m1"));
    assert!(post_data(entry, "text").contains("--symfony-http-recorder--"));
    assert_eq!(
        "multipart/form-data; boundary=symfony-http-recorder",
        post_data(entry, "mimeType")
    );

    let replayed = request(&har.replay(), "POST", url, multipart("Rand0m2"));
    assert_eq!("stored", body(&replayed, true));
}

#[test]
fn testRecordModeKeepsTheFileUntilItsFirstExchangeIsRecorded() {
    let har = HarPath::new();
    let recorder = har.record([response("a", 200), response("b", 200)]);
    body(&get(&recorder, "https://example.com/a"), true);
    body(&get(&recorder, "https://example.com/b"), true);
    let previous = har.contents();

    let recorder = har.record([response("c", 200)]);
    assert_eq!(previous, har.contents());

    body(&get(&recorder, "https://example.com/c"), true);
    assert_eq!(vec!["https://example.com/c"], urls(&har));
}

#[test]
fn testRecordingAnUnchangedApiAgainLeavesTheFileUnchanged() {
    let _clock = global_clock();
    let har = HarPath::new();
    let record = |time: &str, second: &str| {
        Clock::set(Arc::new(MockClock::new(time, None).unwrap()));
        let recorder =
            har.record(["first", second].map(|body| with_header(body.as_bytes(), "date", time)));
        body(&get(&recorder, "https://example.com/a"), true);
        body(&get(&recorder, "https://example.com/b"), true);
        Clock::set(Arc::new(NativeClock::new(None).unwrap()));

        har.contents()
    };

    let first = record("2026-01-01 00:00:00", "second");
    assert_eq!(first, record("2026-02-02 00:00:00", "second"));

    record("2026-03-03 00:00:00", "changed");
    let entries = har.entries();
    assert_eq!(
        "2026-01-01T00:00:00.000Z",
        text(at(&entries[0], "startedDateTime"))
    );
    assert_eq!(
        "2026-03-03T00:00:00.000Z",
        text(at(&entries[1], "startedDateTime"))
    );
    assert_eq!("changed", content(&entries[1], "text"));
}
