//! Port of Symfony\Component\HttpClient\Tests\CachingHttpClientTest.php.
//!
//! The class is in the `time-sensitive` group, and `setUp()` registers
//! `TagAwareAdapter` with phpunit-bridge's `ClockMock`: here every test
//! runs under php-value's mocked clock ([`set_up`]), which the client,
//! the cache and the mock responses read. `$this->cacheAdapter` is a
//! `TagAwareAdapter` over an `ArrayAdapter`.
//!
//! Upstream: symfony/http-client Tests/CachingHttpClientTest.php

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use php2rs_compatibility_tools::value::clock::{MockClock, mock, sleep, time};
use php2rs_compatibility_tools::value::datetime::{self, gmdate};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_http_client::callback::Callback;
use php2rs_rustfony_http_client::response::{AsyncContext, AsyncResponse, ChunkIter, Passthru};
use php2rs_rustfony_http_client::retry::GenericRetryStrategy;
use php2rs_rustfony_http_client::{
    CachePolicy, CachingHttpClient, Chunk, FactoryItem, HttpClientInterface, MockBody,
    MockHttpClient, MockResponse, NativeHttpClient, Response, ResponseFactory, ResponseStream,
    Result, RetryableHttpClient, Returned, TraceableHttpClient,
};
use psr_cache::{CacheItemInterface as _, CacheItemPoolInterface as _};
use psr_log::{Context, LogLevel, LoggerInterface};
use rstest::rstest;
use symfony_cache::array_adapter::StoredValue;
use symfony_cache::{ArrayAdapter, TagAwareAdapter, TagAwareAdapterInterface as _};

use crate::http_client_test_case::{closure, expect_exception};
use crate::php::{assoc, s};
use crate::recorder::{Log, recorder, sent_header};
use crate::shutdown_clients::client_forwards_the_shutdown_flag;

type Client = CachingHttpClient<MockHttpClient, TagAwareAdapter>;

/// `setUp()`: the cache adapter, under the mocked clock.
struct Test {
    cache_adapter: Arc<TagAwareAdapter>,
    _clock: MockClock,
}

fn set_up() -> Test {
    Test {
        _clock: mock(1_700_000_000),
        cache_adapter: Arc::new(TagAwareAdapter::new(
            Arc::new(ArrayAdapter::new()),
            None,
            None,
        )),
    }
}

/// `new MockResponse($body, $info)`.
fn response(body: &str, info: PhpArray) -> FactoryItem {
    FactoryItem::from(MockResponse::new(body, info))
}

/// `['http_code' => $code, 'response_headers' => $headers]`.
fn info(code: i64, headers: PhpArray) -> PhpArray {
    assoc([
        ("http_code", Value::Int(code)),
        ("response_headers", Value::Array(headers)),
    ])
}

/// `['http_code' => $code]`.
fn code(code: i64) -> PhpArray {
    assoc([("http_code", Value::Int(code))])
}

/// Headers as `'Name' => 'value'` pairs.
fn headers<const N: usize>(pairs: [(&str, &str); N]) -> PhpArray {
    let mut array = PhpArray::new();
    for (name, value) in pairs {
        array.insert(name, s(value));
    }
    array
}

/// Headers as `'Name: value'` lines.
fn header_lines<const N: usize>(lines: [&str; N]) -> PhpArray {
    PhpArray::list(lines.map(s))
}

/// Headers with several values: `'Name' => ['a', 'b']`.
fn header_values(name: &str, values: &[&str]) -> PhpArray {
    let mut array = PhpArray::new();
    array.insert(
        name,
        Value::Array(PhpArray::list(values.iter().copied().map(s))),
    );
    array
}

/// `['headers' => ['Authorization' => 'foo']]`.
fn authorization() -> PhpArray {
    with_headers(headers([("Authorization", "foo")]))
}

/// `$response instanceof $class`.
fn instance_of<T: std::any::Any + Send + Sync>(response: &Response) -> bool {
    Arc::clone(response).into_any().downcast::<T>().is_ok()
}

/// `foreach ($client->stream($responses) as $chunk) { $collected .=
/// $chunk->getContent(); }`.
fn collect<C: HttpClientInterface>(client: &C, responses: Vec<Response>) -> String {
    let mut collected = Vec::new();
    for item in client.stream(responses, None) {
        let (_, chunk) = item.unwrap();
        collected.extend_from_slice(chunk.get_content().unwrap().as_bytes());
    }
    String::from_utf8_lossy(&collected).into_owned()
}

/// Two requests to `url` through a client over `first` then `second`
/// (`new MockResponse($second)`): the bodies they give.
fn twice(client: &impl HttpClientInterface, url: &str) -> (String, String) {
    let first = content(&get(client, url));
    let second = content(&get(client, url));
    (first, second)
}

/// `new MockHttpClient($responses)`.
fn mock_client(responses: Vec<FactoryItem>) -> MockHttpClient {
    MockHttpClient::with_factory(ResponseFactory::sequence(responses))
}

/// A `MockHttpClient` the test keeps a handle on, as PHP keeps
/// `$mockClient` after giving it to the `CachingHttpClient`.
struct Shared(Arc<MockHttpClient>);

impl HttpClientInterface for Shared {
    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response> {
        self.0.request(method, url, options)
    }

    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        self.0.stream(responses, timeout)
    }

    fn with_options(&self, options: PhpArray) -> Result<Self> {
        Ok(Self(Arc::new(self.0.with_options(options)?)))
    }

    fn reset(&self) {
        self.0.reset();
    }
}

/// `$mockClient`, and the client a `CachingHttpClient` decorates.
fn shared(mock_client: MockHttpClient) -> (Arc<MockHttpClient>, Shared) {
    let mock_client = Arc::new(mock_client);
    (Arc::clone(&mock_client), Shared(mock_client))
}

impl Test {
    /// `$this->buildClient($responses, $defaultOptions, $sharedCache,
    /// $maxTtl)`.
    fn build_client_with(
        &self,
        responses: Vec<FactoryItem>,
        default_options: PhpArray,
        shared_cache: bool,
        max_ttl: i64,
    ) -> Client {
        CachingHttpClient::new(
            mock_client(responses),
            Arc::clone(&self.cache_adapter),
            default_options,
            shared_cache,
            Some(max_ttl),
        )
        .unwrap()
    }

    /// `new CachingHttpClient($mockClient, $this->cacheAdapter,
    /// $defaultOptions, sharedCache: $sharedCache)`.
    fn build_with(
        &self,
        mock_client: MockHttpClient,
        default_options: PhpArray,
        shared_cache: bool,
    ) -> Client {
        CachingHttpClient::new(
            mock_client,
            Arc::clone(&self.cache_adapter),
            default_options,
            shared_cache,
            Some(86400),
        )
        .unwrap()
    }

    /// `$this->buildClient($responses)`.
    fn build_client(&self, responses: Vec<FactoryItem>) -> Client {
        self.build_client_with(responses, PhpArray::new(), true, 86400)
    }

    /// `$this->buildClient($responses, sharedCache: false)`.
    fn build_private_client(&self, responses: Vec<FactoryItem>) -> Client {
        self.build_client_with(responses, PhpArray::new(), false, 86400)
    }

    /// `new CachingHttpClient($mockClient, $this->cacheAdapter)`.
    fn client<C: HttpClientInterface + 'static>(
        &self,
        mock_client: C,
    ) -> CachingHttpClient<C, TagAwareAdapter> {
        CachingHttpClient::new(
            mock_client,
            Arc::clone(&self.cache_adapter),
            PhpArray::new(),
            true,
            Some(86400),
        )
        .unwrap()
    }

    /// `new CachingHttpClient($mockClient, $this->cacheAdapter,
    /// sharedCache: false)`.
    fn private_client(&self, mock_client: MockHttpClient) -> Client {
        CachingHttpClient::new(
            mock_client,
            Arc::clone(&self.cache_adapter),
            PhpArray::new(),
            false,
            Some(86400),
        )
        .unwrap()
    }
}

/// `$client->request($method, $url, $options)`.
fn request<C: HttpClientInterface>(
    client: &C,
    method: &str,
    url: &str,
    options: PhpArray,
) -> Response {
    client.request(method, url.as_bytes(), options).unwrap()
}

/// `$client->request('GET', $url)`.
fn get<C: HttpClientInterface>(client: &C, url: &str) -> Response {
    request(client, "GET", url, PhpArray::new())
}

/// `['headers' => $headers]`.
fn with_headers(headers: PhpArray) -> PhpArray {
    assoc([("headers", Value::Array(headers))])
}

/// `$response->getContent()`.
fn content(response: &Response) -> String {
    String::from_utf8_lossy(response.get_content(true).unwrap().as_bytes()).into_owned()
}

/// `$response->getContent(false)`.
fn content_unchecked(response: &Response) -> String {
    String::from_utf8_lossy(response.get_content(false).unwrap().as_bytes()).into_owned()
}

/// `$response->getStatusCode()`.
fn status(response: &Response) -> i64 {
    response.get_status_code().unwrap()
}

/// `$response->getHeaders(false)`.
fn response_headers(response: &Response) -> PhpArray {
    response.get_headers(false).unwrap()
}

/// `$response->getHeaders()[$name][0]`.
fn header(response: &Response, name: &str) -> String {
    match response_headers(response).get(&Key::from(name)) {
        Some(Value::Array(values)) => values
            .values()
            .next()
            .and_then(Value::as_string)
            .map_or_else(String::new, ToString::to_string),
        _ => panic!("no header {name}"),
    }
}

/// `isset($response->getHeaders()[$name])`.
fn has_header(response: &Response, name: &str) -> bool {
    response_headers(response).get(&Key::from(name)).is_some()
}

/// `gmdate('D, d M Y H:i:s', $timestamp).' GMT'`.
fn http_date(timestamp: i64) -> String {
    format!(
        "{} GMT",
        php2rs_compatibility_tools::value::datetime::gmdate("D, d M Y H:i:s", timestamp)
    )
}

#[test]
fn testBypassCacheWhenBodyPresent() {
    let t = set_up();
    // If a request has a non-empty body, caching should be bypassed.
    let client = t.build_client(vec![
        response("cached response", code(200)),
        response("non-cached response", code(200)),
    ]);

    // First request with a body; should always call underlying client.
    let options = assoc([("body", s("non-empty"))]);
    request(&client, "GET", "http://example.com/foo-bar", options);
    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(
        "non-cached response",
        content(&response),
        "Request with body should bypass cache."
    );
}

/// A response with this body and `Cache-Control: max-age=300`.
fn cacheable(body: &str) -> FactoryItem {
    response(body, info(200, headers([("Cache-Control", "max-age=300")])))
}

/// `['body' => $body, 'headers' => ['Content-Type' => $contentType]]`.
fn query(body: &str, content_type: &str) -> PhpArray {
    php_array!["body" => body, "headers" => php_array!["Content-Type" => content_type]]
}

const FORM: &str = "application/x-www-form-urlencoded";

/// `$client->request('QUERY', 'http://example.com/search',
/// $options)->getContent()`.
fn search(client: &Client, options: PhpArray) -> String {
    let url = "http://example.com/search";
    content(&request(client, "QUERY", url, options))
}

#[test]
fn testItCachesQueryResponses() {
    let t = set_up();
    let client = t.build_client(vec![
        cacheable("foo"),
        response("should not be served", PhpArray::new()),
    ]);

    for _ in 0..2 {
        let response = request(
            &client,
            "QUERY",
            "http://example.com/search",
            query("query=foo", FORM),
        );
        assert_eq!(200, status(&response));
        assert_eq!("foo", content(&response));
    }
}

#[test]
fn testDifferentQueryBodiesDoNotCollideInCache() {
    let t = set_up();
    let client = t.build_client(["foo", "bar", "baz"].map(cacheable).into());

    assert_eq!("foo", search(&client, query("foo", FORM)));
    assert_eq!("foo", search(&client, query("foo", FORM)));
    assert_eq!("bar", search(&client, query("bar", FORM)));

    let url = "http://example.com/searchfoo";
    let response = request(&client, "QUERY", url, query("", FORM));
    assert_eq!("baz", content(&response));

    assert_eq!("foo", search(&client, query("foo", FORM)));
}

#[test]
fn testQueryBodiesWithEmbeddedNullByteDoNotCollideInCache() {
    let t = set_up();
    let client = t.build_client(["foo", "bar"].map(cacheable).into());

    // bodies containing raw null bytes must still map to distinct cache entries
    for _ in 0..2 {
        assert_eq!("foo", search(&client, query("\0foo", FORM)));
        assert_eq!("bar", search(&client, query("foo\0", FORM)));
    }
}

#[test]
fn testQueryRequestsWithDifferentContentTypeDoNotCollideInCache() {
    let t = set_up();
    let client = t.build_client(["foo", "bar"].map(cacheable).into());

    for (expected, content_type) in [("foo", FORM), ("bar", "application/json")] {
        for _ in 0..2 {
            let options = query("query=foo", content_type);
            assert_eq!(expected, search(&client, options));
        }
    }
}

#[test]
fn testBypassCacheForQueryWithStreamedBody() {
    let t = set_up();
    let responses = [
        "first stream response",
        "second stream response",
        "string body response",
    ];
    let client = t.build_client(responses.map(cacheable).into());

    // PHP's closure is a generator that yields the body.
    let streamed_options = || {
        let pieces = Mutex::new(vec!["query=foo"]);
        let body = Callback::object(move |_| {
            Ok(Value::from(
                pieces.lock().unwrap().pop().unwrap_or_default(),
            ))
        });
        php_array!["body" => body]
    };
    assert_eq!("first stream response", search(&client, streamed_options()));
    assert_eq!(
        "second stream response",
        search(&client, streamed_options()),
        "Streamed body should bypass cache."
    );

    for _ in 0..2 {
        assert_eq!(
            "string body response",
            search(&client, query("query=foo", FORM)),
            "String body should be served from cache."
        );
    }
}

#[test]
fn testItDoesNotCacheQueryWithoutContentType() {
    let t = set_up();
    // A QUERY request without a Content-Type header is malformed per RFC 10008 §2 and must bypass caching.
    let client = t.build_client(["first response", "second response"].map(cacheable).into());

    let options = php_array!["body" => "query=foo"];
    search(&client, options.clone());
    assert_eq!(
        "second response",
        search(&client, options),
        "Missing Content-Type must bypass caching."
    );
}

#[test]
fn testBypassCacheWhenRangeHeaderPresent() {
    let t = set_up();
    // If a "range" header is present, caching is bypassed.
    let client = t.build_client(vec![
        response("first response", code(200)),
        response("second response", code(200)),
    ]);

    let options = with_headers(headers([("Range", "bytes=0-100")]));
    request(&client, "GET", "http://example.com/foo-bar", options);
    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(
        "second response",
        content(&response),
        "Presence of range header must bypass caching."
    );
}

#[test]
fn testBypassCacheForNonCacheableMethod() {
    let t = set_up();
    // Methods not in CACHEABLE_METHODS (e.g. POST) bypass caching.
    let client = t.build_client(vec![
        response("first response", code(200)),
        response("second response", code(200)),
    ]);

    request(
        &client,
        "POST",
        "http://example.com/foo-bar",
        PhpArray::new(),
    );
    let response = request(
        &client,
        "POST",
        "http://example.com/foo-bar",
        PhpArray::new(),
    );
    assert_eq!(
        "second response",
        content(&response),
        "Non-cacheable method must bypass caching."
    );
}

#[test]
fn testItServesResponseFromCache() {
    let t = set_up();
    let client = t.build_client(vec![
        response(
            "foo",
            info(200, headers([("Cache-Control", "max-age=300")])),
        ),
        response("should not be served", PhpArray::new()),
    ]);

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));

    sleep(2);

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));
    assert_eq!("2", header(&response, "age"));
}

#[test]
fn testItComputesAgeFromOldDateHeaderWhenNoAgeHeader() {
    let t = set_up();
    let date = http_date(time() - 60);

    let mock_client = mock_client(vec![response(
        "foo",
        info(
            200,
            headers([("Cache-Control", "max-age=300"), ("Date", &date)]),
        ),
    )]);

    let client = t.client(mock_client);
    content(&get(&client, "http://example.com/foo-bar"));

    let response = get(&client, "http://example.com/foo-bar");
    let age: i64 = header(&response, "age").parse().unwrap();

    assert!(age >= 60);
    assert!(age < 70);
}

#[test]
fn testItIncludesIncomingAgeHeaderWhenServingFromCache() {
    let t = set_up();
    let mock_client = mock_client(vec![response(
        "foo",
        info(
            200,
            headers([("Cache-Control", "max-age=300"), ("Age", "10")]),
        ),
    )]);

    let client = t.client(mock_client);
    content(&get(&client, "http://example.com/foo-bar"));

    sleep(2);

    let response = get(&client, "http://example.com/foo-bar");
    let age: i64 = header(&response, "age").parse().unwrap();

    assert!(age >= 12);
    assert!(age < 20);
}

#[test]
fn testItSupportsVaryHeader() {
    let t = set_up();
    let client = t.build_client(vec![
        response(
            "foo",
            info(
                200,
                headers([("Cache-Control", "max-age=300"), ("Vary", "Foo, Bar")]),
            ),
        ),
        response("bar", PhpArray::new()),
    ]);

    // Request with one set of headers.
    let options = || with_headers(headers([("Foo", "foo"), ("Bar", "bar")]));
    let response = request(&client, "GET", "http://example.com/foo-bar", options());
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));

    // Same headers: should return cached "foo".
    let response = request(&client, "GET", "http://example.com/foo-bar", options());
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));

    // Different header values: returns a new response.
    let response = request(
        &client,
        "GET",
        "http://example.com/foo-bar",
        with_headers(headers([("Foo", "bar"), ("Bar", "foo")])),
    );
    assert_eq!(200, status(&response));
    assert_eq!("bar", content(&response));
}

#[test]
fn testItDoesNotStoreConnectionNominatedHopByHopHeaders() {
    let t = set_up();
    let mock_client = mock_client(vec![
        response(
            "foo",
            info(
                200,
                header_lines([
                    "Cache-Control: max-age=300",
                    "Connection: X-Hop-By-Hop",
                    "Keep-Alive: timeout=5",
                    "TE: trailers",
                    "Trailer: X-Trailer",
                    "Transfer-Encoding: chunked",
                    "Upgrade: websocket",
                    "X-Hop-By-Hop: secret",
                    "X-Keep: persisted",
                ]),
            ),
        ),
        response("should not be served", PhpArray::new()),
    ]);

    let client = t.client(mock_client);

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!("secret", header(&response, "x-hop-by-hop"));
    assert_eq!("foo", content(&response));

    let response = get(&client, "http://example.com/foo-bar");

    assert!(!has_header(&response, "x-hop-by-hop"));
    assert!(!has_header(&response, "keep-alive"));
    assert!(!has_header(&response, "te"));
    assert!(!has_header(&response, "trailer"));
    assert!(!has_header(&response, "transfer-encoding"));
    assert!(!has_header(&response, "upgrade"));
    assert_eq!("persisted", header(&response, "x-keep"));
}

#[test]
fn testItDoesNotKeepConnectionNominatedHeadersAfter304Revalidation() {
    let t = set_up();
    let mock_client = mock_client(vec![
        response(
            "foo",
            info(
                200,
                header_lines(["ETag: \"abc\"", "Cache-Control: max-age=0", "X-Hop: old"]),
            ),
        ),
        response(
            "",
            info(
                304,
                header_lines([
                    "ETag: \"abc\"",
                    "Connection: X-Hop",
                    "X-Hop: new",
                    "Cache-Control: max-age=300",
                ]),
            ),
        ),
    ]);

    let client = t.private_client(mock_client);

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!("old", header(&response, "x-hop"));
    assert_eq!("foo", content(&response));

    let response = get(&client, "http://example.com/foo-bar");
    assert!(!has_header(&response, "x-hop"));
    assert_eq!("foo", content(&response));

    let response = get(&client, "http://example.com/foo-bar");
    assert!(!has_header(&response, "x-hop"));
    assert_eq!("foo", content(&response));
}

#[test]
fn testItDoesntServeAStaleResponse() {
    let t = set_up();
    let client = t.build_client(vec![
        response("foo", info(200, headers([("Cache-Control", "max-age=5")]))),
        response("bar", PhpArray::new()),
    ]);

    // The first request returns "foo".
    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));

    sleep(4);

    // After 4 seconds, the cached response is still considered valid.
    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));

    sleep(1);

    // After an extra second the cache expires, so a new response is served.
    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("bar", content(&response));
}

#[test]
fn testAResponseWithoutExpirationAsStale() {
    let t = set_up();
    let client = t.build_client(vec![
        response("foo", info(200, headers([("Cache-Control", "public")]))),
        response("bar", PhpArray::new()),
    ]);

    // The first request returns "foo".
    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));

    // After an extra second the cache expires, so a new response is served.
    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("bar", content(&response));
}

#[test]
fn testItRevalidatesAResponseWithNoCacheDirective() {
    let t = set_up();
    // Use a private cache (sharedCache = false) so that revalidation is performed.
    let client = t.build_private_client(vec![
        response(
            "foo",
            info(200, headers([("Cache-Control", "no-cache, max-age=5")])),
        ),
        response("bar", PhpArray::new()),
    ]);

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));

    // The next request revalidates the response and should fetch "bar".
    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("bar", content(&response));
}

#[test]
fn testItServesAStaleResponseIfError() {
    let t = set_up();
    let client = t.build_private_client(vec![
        response(
            "foo",
            info(
                404,
                headers([("Cache-Control", "max-age=1, stale-if-error=5")]),
            ),
        ),
        response("Internal Server Error", code(500)),
    ]);

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(404, status(&response));
    assert_eq!("foo", content_unchecked(&response));

    sleep(5);

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(404, status(&response));
    assert_eq!("foo", content_unchecked(&response));
}

#[test]
fn testSharedCacheDoesNotServeStaleResponseOnErrorWhenExpiredByMixedCaseSMaxAge() {
    let t = set_up();
    let mock_client = mock_client(vec![
        response(
            "foo",
            info(
                404,
                headers([("Cache-Control", "S-MaxAge=1, max-age=100, stale-if-error=5")]),
            ),
        ),
        response("Internal Server Error", code(500)),
    ]);

    let client = t.client(mock_client);

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(404, status(&response));
    assert_eq!("foo", content_unchecked(&response));

    sleep(2);

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(504, status(&response));
}

#[test]
fn testSharedCacheServesStaleResponseOnErrorWithMalformedSMaxAgeAndStaleIfError() {
    let t = set_up();
    let mock_client = mock_client(vec![
        response(
            "foo",
            info(
                404,
                headers([("Cache-Control", "s-maxage=abc, stale-if-error=9999999999")]),
            ),
        ),
        response("Internal Server Error", code(500)),
    ]);

    let client = t.client(mock_client);

    let url = "http://example.com/foo-bar-malformed-s-maxage-stale-if-error";
    let response = get(&client, url);
    assert_eq!(404, status(&response));
    assert_eq!("foo", content_unchecked(&response));

    let response = get(&client, url);
    assert_eq!(404, status(&response));
    assert_eq!("foo", content_unchecked(&response));
}

#[test]
fn testSharedCacheServesStaleResponseOnErrorWithDuplicateSMaxAgeAndStaleIfError() {
    let t = set_up();
    let mock_client = mock_client(vec![
        response(
            "foo",
            info(
                404,
                headers([(
                    "Cache-Control",
                    "s-maxage=1, s-maxage=2, stale-if-error=9999999999",
                )]),
            ),
        ),
        response("Internal Server Error", code(500)),
    ]);

    let client = t.client(mock_client);

    let url = "http://example.com/foo-bar-duplicate-s-maxage-stale-if-error";
    let response = get(&client, url);
    assert_eq!(404, status(&response));
    assert_eq!("foo", content_unchecked(&response));

    let response = get(&client, url);
    assert_eq!(404, status(&response));
    assert_eq!("foo", content_unchecked(&response));
}

#[test]
fn testPrivateCacheWithSharedCacheFalse() {
    let t = set_up();
    let client = t.build_private_client(vec![
        response(
            "foo",
            info(200, headers([("Cache-Control", "private, max-age=5")])),
        ),
        response("should not be served", PhpArray::new()),
    ]);

    let response = get(&client, "http://example.com/test-private");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));

    let response = get(&client, "http://example.com/test-private");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));
}

#[test]
fn testItDoesntStoreAResponseWithNoStoreDirective() {
    let t = set_up();
    let client = t.build_client(vec![
        response("foo", info(200, headers([("Cache-Control", "NO-STORE")]))),
        response("bar", PhpArray::new()),
    ]);

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("bar", content(&response));
}

#[test]
fn testItDoesntStoreAResponseWithUppercaseNoStoreDirectiveEvenWithMaxAge() {
    let t = set_up();
    let mock_client = mock_client(vec![
        response(
            "foo",
            info(200, headers([("Cache-Control", "max-age=300, NO-STORE")])),
        ),
        response("bar", PhpArray::new()),
    ]);

    let client = t.client(mock_client);

    let response = get(&client, "http://example.com/foo-bar-uppercase-no-store");
    assert_eq!("foo", content(&response));

    let response = get(&client, "http://example.com/foo-bar-uppercase-no-store");
    assert_eq!("bar", content(&response));
}

/// `[new MockResponse('foo', max-age=300), ...$others]`.
fn fresh_then(others: Vec<FactoryItem>) -> MockHttpClient {
    let mut responses = vec![response(
        "foo",
        info(200, headers([("Cache-Control", "max-age=300")])),
    )];
    responses.extend(others);
    mock_client(responses)
}

/// `['headers' => ['Cache-Control' => $value]]`.
fn cache_control(value: &str) -> PhpArray {
    with_headers(headers([("Cache-Control", value)]))
}

#[test]
fn testItRevalidatesFreshResponseWhenRequestNoCacheDirectiveIsPresent() {
    let t = set_up();
    let mock_client = fresh_then(vec![response("bar", code(200)), response("baz", code(200))]);

    let client = t.client(mock_client);

    assert_eq!("foo", content(&get(&client, "http://example.com/foo-bar")));
    assert_eq!(
        "bar",
        content(&request(
            &client,
            "GET",
            "http://example.com/foo-bar",
            cache_control("no-cache")
        ))
    );
}

#[test]
fn testItRevalidatesFreshResponseWhenRequestMaxAgeZeroDirectiveIsPresent() {
    let t = set_up();
    let mock_client = fresh_then(vec![response("bar", code(200))]);

    let client = t.client(mock_client);

    assert_eq!("foo", content(&get(&client, "http://example.com/foo-bar")));
    assert_eq!(
        "bar",
        content(&request(
            &client,
            "GET",
            "http://example.com/foo-bar",
            cache_control("max-age=0")
        ))
    );
}

#[test]
fn testRequestNoStoreBypassesLookupAndStorage() {
    let t = set_up();
    let mock_client = fresh_then(vec![response(
        "bar",
        info(200, headers([("Cache-Control", "max-age=300")])),
    )]);

    let client = t.client(mock_client);

    assert_eq!("foo", content(&get(&client, "http://example.com/foo-bar")));
    assert_eq!(
        "bar",
        content(&request(
            &client,
            "GET",
            "http://example.com/foo-bar",
            cache_control("no-store")
        ))
    );
    assert_eq!("foo", content(&get(&client, "http://example.com/foo-bar")));
}

#[test]
fn testOnlyIfCachedReturnsGatewayTimeoutOnCacheMiss() {
    let t = set_up();
    let mock_client = mock_client(vec![response("foo", code(200))]);

    let client = t.client(mock_client);

    let response = request(
        &client,
        "GET",
        "http://example.com/foo-bar",
        cache_control("only-if-cached"),
    );
    assert_eq!(504, status(&response));
}

#[test]
fn testOnlyIfCachedReturnsGatewayTimeoutWhenCacheIsBypassed() {
    let t = set_up();
    let (mock_client, shared_client) = shared(mock_client(vec![response("foo", code(200))]));

    let client = t.client(shared_client);

    let response = request(
        &client,
        "GET",
        "http://example.com/foo-bar",
        with_headers(headers([
            ("Cache-Control", "only-if-cached"),
            ("Range", "bytes=0-100"),
        ])),
    );

    assert_eq!(504, status(&response));
    assert_eq!(0, mock_client.get_requests_count());
}

#[test]
fn testOnlyIfCachedReturnsFreshCachedResponse() {
    let t = set_up();
    let mock_client = fresh_then(vec![response("should not be served", code(200))]);

    let client = t.client(mock_client);

    assert_eq!("foo", content(&get(&client, "http://example.com/foo-bar")));
    let response = request(
        &client,
        "GET",
        "http://example.com/foo-bar",
        cache_control("only-if-cached"),
    );

    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));
}

#[test]
fn testOnlyIfCachedReturnsGatewayTimeoutOnStaleCachedResponse() {
    let t = set_up();
    let mock_client = mock_client(vec![
        response("foo", info(200, headers([("Cache-Control", "max-age=1")]))),
        response("should not be served", code(200)),
    ]);

    let client = t.client(mock_client);

    assert_eq!("foo", content(&get(&client, "http://example.com/foo-bar")));
    sleep(2);

    let response = request(
        &client,
        "GET",
        "http://example.com/foo-bar",
        cache_control("only-if-cached"),
    );
    assert_eq!(504, status(&response));
}

#[test]
fn testOnlyIfCachedWithNoCacheReturnsGatewayTimeout() {
    let t = set_up();
    let mock_client = fresh_then(vec![response("should not be served", code(200))]);

    let client = t.client(mock_client);

    assert_eq!("foo", content(&get(&client, "http://example.com/foo-bar")));
    let response = request(
        &client,
        "GET",
        "http://example.com/foo-bar",
        cache_control("only-if-cached, no-cache"),
    );

    assert_eq!(504, status(&response));
}

#[test]
fn testRequestMaxAgeRejectsTooOldCachedResponse() {
    let t = set_up();
    let mock_client = fresh_then(vec![response("bar", code(200))]);

    let client = t.client(mock_client);

    assert_eq!("foo", content(&get(&client, "http://example.com/foo-bar")));
    sleep(2);

    assert_eq!(
        "bar",
        content(&request(
            &client,
            "GET",
            "http://example.com/foo-bar",
            cache_control("max-age=1")
        ))
    );
}

#[test]
fn testRequestNoCachePreventsStaleIfErrorFallback() {
    let t = set_up();
    let mock_client = mock_client(vec![
        response(
            "foo",
            info(
                200,
                headers([("Cache-Control", "max-age=1, stale-if-error=60")]),
            ),
        ),
        response("error", code(500)),
    ]);

    let client = t.client(mock_client);

    assert_eq!("foo", content(&get(&client, "http://example.com/foo-bar")));
    sleep(2);

    let response = request(
        &client,
        "GET",
        "http://example.com/foo-bar",
        cache_control("no-cache"),
    );
    assert_eq!(500, status(&response));
    assert_eq!("error", content_unchecked(&response));
}

#[test]
fn testRequestMaxAgePreventsStaleIfErrorFallbackWhenCachedResponseIsTooOld() {
    let t = set_up();
    let mock_client = mock_client(vec![
        response(
            "foo",
            info(
                200,
                headers([("Cache-Control", "max-age=300, stale-if-error=60")]),
            ),
        ),
        response("error", code(500)),
    ]);

    let client = t.client(mock_client);

    assert_eq!("foo", content(&get(&client, "http://example.com/foo-bar")));
    sleep(2);

    let response = request(
        &client,
        "GET",
        "http://example.com/foo-bar",
        cache_control("max-age=1"),
    );
    assert_eq!(500, status(&response));
    assert_eq!("error", content_unchecked(&response));
}

#[test]
fn testMalformedRequestMaxAgeIsIgnored() {
    let t = set_up();
    let mock_client = fresh_then(vec![response("should not be served", code(200))]);

    let client = t.client(mock_client);

    assert_eq!("foo", content(&get(&client, "http://example.com/foo-bar")));
    assert_eq!(
        "foo",
        content(&request(
            &client,
            "GET",
            "http://example.com/foo-bar",
            cache_control("max-age=1x")
        ))
    );
}

#[test]
fn testRequestCacheControlParsesQuotedMixedCaseMaxAgeDirective() {
    let t = set_up();
    let mock_client = fresh_then(vec![response("bar", code(200))]);

    let client = t.client(mock_client);

    assert_eq!("foo", content(&get(&client, "http://example.com/foo-bar")));
    assert_eq!(
        "bar",
        content(&request(
            &client,
            "GET",
            "http://example.com/foo-bar",
            cache_control("MaX-aGe=\"0\"")
        ))
    );
}

#[test]
fn testRequestCacheControlParsesMixedCaseNoCacheDirective() {
    let t = set_up();
    let mock_client = fresh_then(vec![response("bar", code(200))]);

    let client = t.client(mock_client);

    assert_eq!("foo", content(&get(&client, "http://example.com/foo-bar")));
    assert_eq!(
        "bar",
        content(&request(
            &client,
            "GET",
            "http://example.com/foo-bar",
            cache_control("NO-CACHE")
        ))
    );
}

#[test]
fn testASharedCacheDoesntStoreAResponseFromRequestWithAuthorization() {
    let t = set_up();
    let client = t.build_client_with(
        vec![response("foo", code(200)), response("bar", PhpArray::new())],
        authorization(),
        true,
        86400,
    );

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("bar", content(&response));
}

#[test]
fn testASharedCacheStoresAResponseWithPublicDirectiveFromRequestWithAuthorization() {
    let t = set_up();
    let client = t.build_client_with(
        vec![
            response(
                "foo",
                info(200, headers([("Cache-Control", "public, max-age=300")])),
            ),
            response("should not be served", PhpArray::new()),
        ],
        authorization(),
        true,
        86400,
    );

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));
}

#[test]
fn testASharedCacheStoresAResponseWithSMaxAgeDirectiveFromRequestWithAuthorization() {
    let t = set_up();
    let client = t.build_client_with(
        vec![
            response("foo", info(200, headers([("Cache-Control", "s-maxage=5")]))),
            response("should not be served", PhpArray::new()),
        ],
        authorization(),
        true,
        86400,
    );

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));
}

/// `new MockHttpClient([new MockResponse('foo', ['http_code' => 200,
/// 'response_headers' => $headers]), new MockResponse($second)])`.
fn foo_then(headers: PhpArray, second: &str) -> MockHttpClient {
    mock_client(vec![
        response("foo", info(200, headers)),
        response(second, PhpArray::new()),
    ])
}

#[test]
fn testASharedCacheDoesntStoreAResponseWithMalformedSMaxAgeDirectiveFromRequestWithAuthorization() {
    let t = set_up();
    let mock_client = foo_then(headers([("Cache-Control", "s-maxage=abc")]), "bar");

    let client = t.build_with(mock_client, authorization(), true);

    let (first, second) = twice(&client, "http://example.com/foo-bar-malformed-s-maxage");
    assert_eq!("foo", first);
    assert_eq!("bar", second);
}

#[test]
fn testItStoresAResponseWithUppercaseMaxAgeDirective() {
    let t = set_up();
    let mock_client = foo_then(
        headers([("Cache-Control", "MAX-AGE=300")]),
        "should not be served",
    );

    let client = t.client(mock_client);

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));
}

#[test]
fn testItStoresAResponseWithQuotedUppercaseMaxAgeDirective() {
    let t = set_up();
    let mock_client = foo_then(
        headers([("Cache-Control", "MAX-AGE=\"300\"")]),
        "should not be served",
    );

    let client = t.client(mock_client);

    let (first, second) = twice(&client, "http://example.com/foo-bar-quoted-max-age");
    assert_eq!("foo", first);
    assert_eq!("foo", second);
}

#[test]
fn testItStoresAResponseWithEmptyCacheControlDirectives() {
    let t = set_up();
    let mock_client = foo_then(
        headers([("Cache-Control", ",,, max-age=300,,")]),
        "should not be served",
    );

    let client = t.client(mock_client);

    let (first, second) = twice(
        &client,
        "http://example.com/foo-bar-empty-cache-control-directives",
    );
    assert_eq!("foo", first);
    assert_eq!("foo", second);
}

#[test]
fn testItDoesntStoreAResponseWithMalformedMaxAgeDirective() {
    let t = set_up();
    let mock_client = foo_then(headers([("Cache-Control", "max-age=3x0")]), "bar");

    let client = t.client(mock_client);

    let (first, second) = twice(&client, "http://example.com/foo-bar-malformed-max-age");
    assert_eq!("foo", first);
    assert_eq!("bar", second);
}

#[test]
fn testItDoesntStoreAResponseWithQuotedCommaInMaxAgeDirective() {
    let t = set_up();
    let mock_client = foo_then(headers([("Cache-Control", "max-age=\"3,0\"")]), "bar");

    let client = t.client(mock_client);

    let (first, second) = twice(&client, "http://example.com/foo-bar-quoted-comma-max-age");
    assert_eq!("foo", first);
    assert_eq!("bar", second);
}

#[test]
fn testCacheControlDuplicateDirectiveInvalidatesFreshness() {
    let t = set_up();
    let mock_client = foo_then(
        headers([("Cache-Control", "max-age=0, MAX-AGE=300")]),
        "bar",
    );

    let client = t.client(mock_client);

    let (first, second) = twice(&client, "http://example.com/foo-bar-duplicate-max-age");
    assert_eq!("foo", first);
    assert_eq!("bar", second);
}

#[test]
fn testCacheControlDuplicateDirectiveAcrossHeaderLinesInvalidatesFreshness() {
    let t = set_up();
    let mock_client = foo_then(
        header_values("Cache-Control", &["max-age=0", "MAX-AGE=300"]),
        "bar",
    );

    let client = t.client(mock_client);

    let (first, second) = twice(
        &client,
        "http://example.com/foo-bar-duplicate-max-age-header-lines",
    );
    assert_eq!("foo", first);
    assert_eq!("bar", second);
}

#[test]
fn testASharedCacheStoresAResponseWithUppercasePublicDirectiveFromRequestWithAuthorization() {
    let t = set_up();
    let mock_client = foo_then(
        headers([("Cache-Control", "PUBLIC, max-age=300")]),
        "should not be served",
    );

    let client = t.build_with(mock_client, authorization(), true);

    let (first, second) = twice(&client, "http://example.com/foo-bar-uppercase-public");
    assert_eq!("foo", first);
    assert_eq!("foo", second);
}

#[test]
fn testASharedCacheStoresAResponseWithUppercaseSMaxAgeDirectiveFromRequestWithAuthorization() {
    let t = set_up();
    let mock_client = foo_then(
        headers([("Cache-Control", "S-MAXAGE=300")]),
        "should not be served",
    );

    let client = t.build_with(mock_client, authorization(), true);

    let (first, second) = twice(&client, "http://example.com/foo-bar-uppercase-s-maxage");
    assert_eq!("foo", first);
    assert_eq!("foo", second);
}

#[test]
fn testASharedCacheDoesntStoreAResponseWithUppercasePrivateDirective() {
    let t = set_up();
    let mock_client = foo_then(headers([("Cache-Control", "PRIVATE, max-age=300")]), "bar");

    let client = t.build_with(mock_client, PhpArray::new(), true);

    let (first, second) = twice(&client, "http://example.com/foo-bar-uppercase-private");
    assert_eq!("foo", first);
    assert_eq!("bar", second);
}

#[test]
fn testASharedCacheDoesntStoreAResponseWithUppercaseNoStoreDirective() {
    let t = set_up();
    let mock_client = foo_then(headers([("Cache-Control", "NO-STORE, max-age=300")]), "bar");

    let client = t.build_with(mock_client, PhpArray::new(), true);

    let (first, second) = twice(
        &client,
        "http://example.com/foo-bar-uppercase-no-store-shared",
    );
    assert_eq!("foo", first);
    assert_eq!("bar", second);
}

#[test]
fn testASharedCacheDoesntStoreAResponseWithPrivateDirective() {
    let t = set_up();
    let client = t.build_client(vec![
        response(
            "foo",
            info(200, headers([("Cache-Control", "private, max-age=5")])),
        ),
        response("bar", PhpArray::new()),
    ]);

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("bar", content(&response));
}

#[test]
fn testAPrivateCacheStoresAResponseWithPrivateDirective() {
    let t = set_up();
    let client = t.build_private_client(vec![
        response(
            "foo",
            info(200, headers([("Cache-Control", "private, max-age=5")])),
        ),
        response("should not be served", PhpArray::new()),
    ]);

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));
}

#[test]
fn testASharedCacheDoesntStoreAResponseWithAuthenticationHeader() {
    let t = set_up();
    let client = t.build_client(vec![
        response(
            "foo",
            info(
                200,
                headers([("Cache-Control", "max-age=300"), ("Set-Cookie", "foo=bar")]),
            ),
        ),
        response("bar", PhpArray::new()),
    ]);

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("bar", content(&response));
}

#[test]
fn testAPrivateCacheStoresAResponseWithAuthenticationHeader() {
    let t = set_up();
    let client = t.build_private_client(vec![
        response(
            "foo",
            info(
                200,
                headers([("Cache-Control", "max-age=300"), ("Set-Cookie", "foo=bar")]),
            ),
        ),
        response("should not be served", PhpArray::new()),
    ]);

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));
}

#[test]
fn testCacheMissAfterInvalidation() {
    let t = set_up();
    let client = t.build_client(vec![
        response(
            "foo",
            info(200, headers([("Cache-Control", "max-age=300")])),
        ),
        response("", code(204)),
        response("bar", PhpArray::new()),
    ]);

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));

    request(
        &client,
        "DELETE",
        "http://example.com/foo-bar",
        PhpArray::new(),
    );

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("bar", content(&response));
}

#[test]
fn testChunkErrorServesStaleResponse() {
    let t = set_up();
    let client = t.build_client(vec![
        response(
            "foo",
            info(
                200,
                headers([("Cache-Control", "max-age=1, stale-if-error=3")]),
            ),
        ),
        response("", assoc([("error", s("Simulated"))])),
    ]);

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));

    sleep(2);

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));
}

#[test]
fn testChunkErrorMustRevalidate() {
    let t = set_up();
    let client = t.build_client(vec![
        response(
            "foo",
            info(
                200,
                headers([("Cache-Control", "max-age=1, must-revalidate")]),
            ),
        ),
        response("", assoc([("error", s("Simulated"))])),
    ]);

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));

    sleep(2);

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(504, status(&response));
}

#[test]
fn testExceedingMaxAgeIsCappedByTtl() {
    let t = set_up();
    let client = t.build_client_with(
        vec![
            response(
                "foo",
                info(200, headers([("Cache-Control", "max-age=300")])),
            ),
            response("bar", code(200)),
        ],
        PhpArray::new(),
        true,
        10,
    );

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));

    sleep(11);

    let response = get(&client, "http://example.com/foo-bar");
    assert_eq!(200, status(&response));
    assert_eq!("bar", content(&response));
}

#[test]
fn testItCanStreamAsyncResponse() {
    let t = set_up();
    let client = t.build_client(vec![response("foo", code(200))]);

    let response = get(&client, "http://example.com/foo-bar");

    assert!(instance_of::<AsyncResponse>(&response));

    let collected = collect(&client, vec![response]);

    assert_eq!("foo", collected);
}

#[test]
fn testItCanStreamCachedResponse() {
    let t = set_up();
    let client = t.build_client(vec![response(
        "foo",
        info(200, headers([("Cache-Control", "max-age=300")])),
    )]);

    content(&get(&client, "http://example.com/foo-bar")); // warm the cache
    let response = get(&client, "http://example.com/foo-bar");

    assert!(instance_of::<MockResponse>(&response));

    let collected = collect(&client, vec![response]);

    assert_eq!("foo", collected);
}

#[test]
fn testItCanStreamBoth() {
    let t = set_up();
    let client = t.build_client(vec![
        response(
            "foo",
            info(200, headers([("Cache-Control", "max-age=300")])),
        ),
        response("bar", code(200)),
    ]);

    content(&get(&client, "http://example.com/foo")); // warm the cache
    let cached_response = get(&client, "http://example.com/foo");
    let async_response = get(&client, "http://example.com/bar");

    assert!(instance_of::<MockResponse>(&cached_response));
    assert!(instance_of::<AsyncResponse>(&async_response));

    let collected = collect(&client, vec![async_response, cached_response]);

    assert_eq!("foobar", collected);
}

#[test]
fn testMultipleChunksResponse() {
    let t = set_up();
    let client = t.build_client(vec![FactoryItem::from(MockResponse::new(
        MockBody::pieces(["chunk1", "chunk2", "chunk3"]),
        info(200, headers([("Cache-Control", "max-age=5")])),
    ))]);

    let response = get(&client, "http://example.com/multi-chunk");
    let content = collect(&client, vec![response]);
    assert_eq!("chunk1chunk2chunk3", content);

    let response = get(&client, "http://example.com/multi-chunk");
    let content = collect(&client, vec![response]);
    assert_eq!("chunk1chunk2chunk3", content);
}

/// `$response->getHeaders()[$name]`.
fn header_list(response: &Response, name: &str) -> Vec<String> {
    match response.get_headers(true).unwrap().get(&Key::from(name)) {
        Some(Value::Array(values)) => values
            .values()
            .filter_map(Value::as_string)
            .map(ToString::to_string)
            .collect(),
        _ => panic!("no header {name}"),
    }
}

/// `$options['normalized_headers'][$name] ?? []`.
fn normalized(options: &PhpArray, name: &str) -> Vec<String> {
    match options.get(&Key::from("normalized_headers")) {
        Some(Value::Array(headers)) => match headers.get(&Key::from(name)) {
            Some(Value::Array(lines)) => lines
                .values()
                .filter_map(Value::as_string)
                .map(ToString::to_string)
                .collect(),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// `isset($options['normalized_headers'][$name])`.
fn has_normalized(options: &PhpArray, name: &str) -> bool {
    match options.get(&Key::from("normalized_headers")) {
        Some(Value::Array(headers)) => headers.get(&Key::from(name)).is_some(),
        _ => false,
    }
}

/// `new MockResponse($body)`.
fn plain(body: &str) -> FactoryItem {
    response(body, PhpArray::new())
}

#[test]
fn testItCachesHeuristicallyCacheableStatuses() {
    let t = set_up();
    let last_modified = headers([("Last-Modified", "Wed, 21 Oct 2015 07:28:00 GMT")]);
    let mock_client = mock_client(vec![
        response("method not allowed", info(405, last_modified.clone())),
        response("uri too long", info(414, last_modified.clone())),
        response("not implemented", info(501, last_modified)),
        plain("should not be served"),
        plain("should not be served"),
        plain("should not be served"),
    ]);

    let client = t.client(mock_client);

    let get_content = |url| content_unchecked(&get(&client, url));
    assert_eq!("method not allowed", get_content("http://example.com/405"));
    assert_eq!("uri too long", get_content("http://example.com/414"));
    assert_eq!("not implemented", get_content("http://example.com/501"));

    assert_eq!("method not allowed", get_content("http://example.com/405"));
    assert_eq!("uri too long", get_content("http://example.com/414"));
    assert_eq!("not implemented", get_content("http://example.com/501"));
}

#[test]
fn testItStoresResponsesWithExplicitFreshnessEvenForOtherStatuses() {
    let t = set_up();
    let mock_client = mock_client(vec![
        response(
            "legal reasons",
            info(451, headers([("Cache-Control", "max-age=60")])),
        ),
        plain("should not be served"),
    ]);

    let client = t.client(mock_client);

    assert_eq!(
        "legal reasons",
        content_unchecked(&get(&client, "http://example.com/451"))
    );
    assert_eq!(
        "legal reasons",
        content_unchecked(&get(&client, "http://example.com/451"))
    );
}

/// Two GET requests to `url`: the status codes and the bodies
/// (`getContent(false)`) they give.
fn statuses_and_bodies(client: &impl HttpClientInterface, url: &str) -> [(i64, String); 2] {
    [0, 1].map(|_| {
        let response = get(client, url);
        (status(&response), content_unchecked(&response))
    })
}

#[test]
fn testConditionalCacheableStatusCodeWithoutExpiration() {
    let t = set_up();
    let client = t.build_client(vec![
        response("redirected", code(302)),
        response("new redirect", code(302)),
    ]);

    let [first, second] = statuses_and_bodies(&client, "http://example.com/redirect");
    assert_eq!((302, "redirected".to_owned()), first);
    assert_eq!((302, "new redirect".to_owned()), second);
}

#[test]
fn testConditionalCacheableStatusCodeWithExpiration() {
    let t = set_up();
    let client = t.build_client(vec![
        response(
            "redirected",
            info(302, headers([("Cache-Control", "max-age=5")])),
        ),
        plain("should not be served"),
    ]);

    let [first, second] = statuses_and_bodies(&client, "http://example.com/redirect");
    assert_eq!((302, "redirected".to_owned()), first);
    assert_eq!((302, "redirected".to_owned()), second);
}

#[test]
fn testHeuristicDefaultCacheableStatusCode() {
    let t = set_up();
    let last_modified = http_date(time() - 1000);
    let mock_client = mock_client(vec![
        response(
            "permanent redirect",
            info(308, headers([("Last-Modified", &last_modified)])),
        ),
        response("should not be served", code(308)),
    ]);

    let client = t.client(mock_client);

    let [first, second] = statuses_and_bodies(&client, "http://example.com/redirect-308");
    assert_eq!((308, "permanent redirect".to_owned()), first);
    assert_eq!((308, "permanent redirect".to_owned()), second);
}

#[test]
fn testExplicitFreshnessStatusCode206IsNotStored() {
    let t = set_up();
    let mock_client = mock_client(vec![
        response(
            "partial response one",
            info(206, headers([("Cache-Control", "max-age=60")])),
        ),
        response(
            "partial response two",
            info(206, headers([("Cache-Control", "max-age=60")])),
        ),
    ]);

    let client = t.client(mock_client);

    let [first, second] = statuses_and_bodies(&client, "http://example.com/partial");
    assert_eq!((206, "partial response one".to_owned()), first);
    assert_eq!((206, "partial response two".to_owned()), second);
}

#[test]
fn testExplicitFreshnessStandaloneStatusCode304IsNotStored() {
    let t = set_up();
    let mock_client = mock_client(vec![
        response("", info(304, headers([("Cache-Control", "max-age=60")]))),
        response("fresh payload", code(200)),
    ]);

    let client = t.client(mock_client);

    let [first, second] = statuses_and_bodies(&client, "http://example.com/not-modified");
    assert_eq!((304, String::new()), first);
    assert_eq!((200, "fresh payload".to_owned()), second);
}

#[test]
fn testExplicitFreshnessInformationalStatusCodeIsNotStored() {
    let t = set_up();
    let mock_client = mock_client(vec![
        response("", info(103, headers([("Cache-Control", "max-age=60")]))),
        response("fresh payload", code(200)),
    ]);

    let client = t.client(mock_client);

    let [first, second] = statuses_and_bodies(&client, "http://example.com/early-hints");
    assert_eq!((103, String::new()), first);
    assert_eq!((200, "fresh payload".to_owned()), second);
}

#[test]
fn testPublicNonDefaultStatusCodeUsesHeuristicFreshness() {
    let t = set_up();
    let last_modified = http_date(time() - 1000);
    let mock_client = mock_client(vec![
        response(
            "created once",
            info(
                201,
                headers([
                    ("Cache-Control", "public"),
                    ("Last-Modified", &last_modified),
                ]),
            ),
        ),
        response("should not be served", code(201)),
    ]);

    let client = t.client(mock_client);

    let [first, second] = statuses_and_bodies(&client, "http://example.com/created");
    assert_eq!((201, "created once".to_owned()), first);
    assert_eq!((201, "created once".to_owned()), second);
}

#[test]
fn testNonDefaultStatusCodeWithoutPublicDirectiveDoesNotUseHeuristicFreshness() {
    let t = set_up();
    let last_modified = http_date(time() - 1000);
    let mock_client = mock_client(vec![
        response(
            "created once",
            info(201, headers([("Last-Modified", &last_modified)])),
        ),
        response("created twice", code(201)),
    ]);

    let client = t.client(mock_client);

    let [first, second] = statuses_and_bodies(&client, "http://example.com/created");
    assert_eq!((201, "created once".to_owned()), first);
    assert_eq!((201, "created twice".to_owned()), second);
}

#[test]
fn testETagRevalidation() {
    let t = set_up();
    let client = t.build_client(vec![
        response(
            "foo",
            info(
                200,
                headers([("ETag", "\"abc123\""), ("Cache-Control", "max-age=5")]),
            ),
        ),
        response("", info(304, headers([("ETag", "\"abc123\"")]))),
    ]);

    let response = get(&client, "http://example.com/etag");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));

    sleep(6);

    let response = get(&client, "http://example.com/etag");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));
}

#[test]
fn testRevalidationUsesUpdatedMetadataFrom304Response() {
    let t = set_up();
    let mock_client = mock_client(vec![
        response(
            "foo",
            info(
                200,
                headers([("ETag", "\"abc123\""), ("Cache-Control", "max-age=1")]),
            ),
        ),
        response(
            "",
            info(
                304,
                headers([
                    ("ETag", "\"abc123\""),
                    ("Cache-Control", "max-age=60"),
                    ("X-Revalidated", "yes"),
                ]),
            ),
        ),
        plain("should not be served"),
    ]);

    let client = t.client(mock_client);
    let url = "http://example.com/etag-updated-metadata";

    let response = get(&client, url);
    assert_eq!("foo", content(&response));

    sleep(2);

    let response = get(&client, url);
    assert_eq!("foo", content(&response));
    assert_eq!(vec!["max-age=60"], header_list(&response, "cache-control"));
    assert_eq!(vec!["yes"], header_list(&response, "x-revalidated"));

    sleep(2);

    let response = get(&client, url);
    assert_eq!("foo", content(&response));
}

#[test]
fn testRevalidationRetainsStoredFreshnessWhen304OmitsCacheDirectives() {
    let t = set_up();
    // Upstream gives a generator; a lazy iterator yields the same way.
    let responses = (0..3).map(|i| match i {
        0 => response(
            "foo",
            info(
                200,
                headers([("ETag", "\"abc123\""), ("Cache-Control", "max-age=60")]),
            ),
        ),
        1 => response("", info(304, headers([("ETag", "\"abc123\"")]))),
        _ => plain("should not be served"),
    });
    let mock_client = MockHttpClient::with_factory(ResponseFactory::sequence(responses));

    let client = t.client(mock_client);
    let url = "http://example.com/etag-retain-max-age";

    assert_eq!("foo", content(&get(&client, url)));

    sleep(61);

    assert_eq!("foo", content(&get(&client, url)));
    assert_eq!("foo", content(&get(&client, url)));
}

#[test]
fn test304UpdatedMetadataCanInvalidateCacheability() {
    let t = set_up();
    for cache_control in ["no-store", "private", "max-age=60"] {
        let mut response_headers =
            headers([("ETag", "\"abc123\""), ("Cache-Control", cache_control)]);
        if "max-age=60" == cache_control {
            response_headers.insert("Set-Cookie", s("foo=bar"));
        }

        let mock_client = mock_client(vec![
            response(
                "foo",
                info(
                    200,
                    headers([("ETag", "\"abc123\""), ("Cache-Control", "max-age=1")]),
                ),
            ),
            response("", info(304, response_headers)),
            response("bar", info(200, headers([("Cache-Control", "max-age=60")]))),
        ]);

        let client = t.build_with(mock_client, PhpArray::new(), true);
        let url = format!("http://example.com/etag-invalidate-{cache_control}");

        assert_eq!("foo", content(&get(&client, &url)));
        sleep(2);

        assert_eq!("foo", content(&get(&client, &url)));
        assert_eq!("bar", content(&get(&client, &url)));
    }
}

#[test]
fn test304UpdatedMetadataEvictsUncacheableResponseBeforeStaleFallback() {
    let t = set_up();
    let mock_client = mock_client(vec![
        response(
            "foo",
            info(
                200,
                headers([
                    ("ETag", "\"abc123\""),
                    ("Cache-Control", "max-age=1, stale-if-error=60"),
                ]),
            ),
        ),
        response(
            "",
            info(
                304,
                headers([("ETag", "\"abc123\""), ("Cache-Control", "no-store")]),
            ),
        ),
        response("origin error", code(500)),
    ]);

    let client = t.client(mock_client);
    let url = "http://example.com/etag-no-store-evicts";

    assert_eq!("foo", content(&get(&client, url)));
    sleep(2);

    assert_eq!("foo", content(&get(&client, url)));

    let response = get(&client, url);
    assert_eq!(500, status(&response));
    assert_eq!("origin error", content_unchecked(&response));
}

/// `['headers' => ['Accept-Language' => $language]]`.
fn accept_language(language: &str) -> PhpArray {
    with_headers(headers([("Accept-Language", language)]))
}

#[test]
fn test304VaryChangePreventsReuseWithDifferentVaryHeader() {
    let t = set_up();
    let mock_client = mock_client(vec![
        response(
            "foo",
            info(
                200,
                headers([
                    ("ETag", "\"abc123\""),
                    ("Cache-Control", "max-age=1"),
                    ("Vary", "Accept-Language"),
                ]),
            ),
        ),
        response(
            "",
            info(
                304,
                headers([("ETag", "\"abc123\""), ("Vary", "Accept-Encoding")]),
            ),
        ),
        response(
            "bar",
            info(
                200,
                headers([("Cache-Control", "max-age=60"), ("Vary", "Accept-Language")]),
            ),
        ),
    ]);

    let client = t.client(mock_client);
    let url = "http://example.com/etag-vary-change";

    assert_eq!(
        "foo",
        content(&request(&client, "GET", url, accept_language("en")))
    );
    sleep(2);

    assert_eq!(
        "foo",
        content(&request(&client, "GET", url, accept_language("en")))
    );
    assert_eq!(
        "bar",
        content(&request(&client, "GET", url, accept_language("fr")))
    );
}

#[test]
fn testLastModifiedRevalidation() {
    let t = set_up();
    let last_modified = "Wed, 21 Oct 2015 07:28:00 GMT";
    let client = t.build_client(vec![
        response(
            "foo",
            info(
                200,
                headers([
                    ("Last-Modified", last_modified),
                    ("Cache-Control", "max-age=5"),
                ]),
            ),
        ),
        response("", info(304, headers([("Last-Modified", last_modified)]))),
    ]);

    let response = get(&client, "http://example.com/last-modified");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));

    sleep(6);

    let response = get(&client, "http://example.com/last-modified");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));
}

#[test]
fn testAgeCalculation() {
    let t = set_up();
    let client = t.build_client(vec![response(
        "foo",
        info(200, headers([("Cache-Control", "max-age=300")])),
    )]);

    let response = get(&client, "http://example.com/age-test");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));

    sleep(3);

    let response = get(&client, "http://example.com/age-test");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));
    assert_eq!("3", header_list(&response, "age")[0]);
}

#[test]
fn testStartTimeInfoDoesNotAgeTheStoredResponse() {
    let t = set_up();
    let mut replayed = info(200, headers([("Cache-Control", "max-age=300")]));
    // replayed responses report the start time of the recording
    replayed.insert("start_time", Value::Int(time() - 86400 * 90));
    let mock_client = mock_client(vec![
        response("foo", replayed),
        plain("should not be served"),
    ]);

    let client = t.client(mock_client);

    assert_eq!("foo", content(&get(&client, "http://example.com/replayed")));

    let response = get(&client, "http://example.com/replayed");
    assert_eq!("foo", content(&response));
    assert_eq!("0", header_list(&response, "age")[0]);
}

#[test]
fn testOldDateWithShortMaxAgeIsImmediatelyStale() {
    let t = set_up();
    let date = http_date(time() - 60);
    let mock_client = mock_client(vec![
        response(
            "foo",
            info(
                200,
                headers([("Date", &date), ("Cache-Control", "max-age=30")]),
            ),
        ),
        response("bar", code(200)),
    ]);

    let client = t.client(mock_client);

    assert_eq!(
        "foo",
        content(&get(&client, "http://example.com/date-max-age"))
    );
    assert_eq!(
        "bar",
        content(&get(&client, "http://example.com/date-max-age"))
    );
}

#[test]
fn testOldDateWithExpiresUsesRemainingTtl() {
    let t = set_up();
    let date_timestamp = time() - 60;
    let date = http_date(date_timestamp);
    let expires = http_date(date_timestamp + 300);

    let mock_client = mock_client(vec![
        response(
            "foo",
            info(200, headers([("Date", &date), ("Expires", &expires)])),
        ),
        response("bar", code(200)),
    ]);

    let client = t.client(mock_client);
    content(&get(&client, "http://example.com/date-expires"));

    sleep(245);

    assert_eq!(
        "bar",
        content(&get(&client, "http://example.com/date-expires"))
    );
}

#[test]
fn testRevalidationUsesUpdatedMetadataImmediately() {
    let t = set_up();
    let date = http_date(time() - 10);
    let mock_client = mock_client(vec![
        response(
            "foo",
            info(
                200,
                headers([("ETag", "\"abc123\""), ("Cache-Control", "max-age=1")]),
            ),
        ),
        response(
            "",
            info(
                304,
                headers([
                    ("ETag", "\"abc123\""),
                    ("Date", &date),
                    ("Cache-Control", "max-age=30"),
                ]),
            ),
        ),
    ]);

    let client = t.client(mock_client);
    assert_eq!(
        "foo",
        content(&get(&client, "http://example.com/etag-metadata"))
    );

    sleep(2);

    let response = get(&client, "http://example.com/etag-metadata");
    assert_eq!("foo", content(&response));
    let age = php2rs_compatibility_tools::value::ops::to_int(&s(&header_list(&response, "age")[0]));
    assert!(age >= 10, "{age} >= 10");
}

#[test]
fn testGatewayTimeoutOnMustRevalidateFailure() {
    let t = set_up();
    let client = t.build_client(vec![
        response(
            "foo",
            info(
                200,
                headers([("Cache-Control", "max-age=1, must-revalidate")]),
            ),
        ),
        response("server error", code(500)),
    ]);

    let response = get(&client, "http://example.com/must-revalidate");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));

    sleep(2);

    let response = get(&client, "http://example.com/must-revalidate");
    assert_eq!(504, status(&response));
}

#[test]
fn testVaryAsteriskPreventsCaching() {
    let t = set_up();
    let client = t.build_client(vec![
        response("foo", info(200, headers([("Vary", "*")]))),
        response("bar", code(200)),
    ]);

    let response = get(&client, "http://example.com/vary-asterisk");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));

    let response = get(&client, "http://example.com/vary-asterisk");
    assert_eq!(200, status(&response));
    assert_eq!("bar", content(&response));
}

#[test]
fn testExcludedHeadersAreNotCached() {
    let t = set_up();
    let client = t.build_client(vec![
        response(
            "foo",
            info(
                200,
                headers([
                    ("Cache-Control", "max-age=300"),
                    ("Connection", "keep-alive"),
                    ("Proxy-Authenticate", "Basic"),
                    ("Proxy-Authentication-Info", "info"),
                    ("Proxy-Authorization", "Bearer token"),
                    ("Content-Type", "text/plain"),
                    ("X-Custom-Header", "custom-value"),
                ]),
            ),
        ),
        response("should not be served", code(200)),
    ]);

    let response = get(&client, "http://example.com/header-test");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));

    let cached_response = get(&client, "http://example.com/header-test");
    assert_eq!(200, status(&cached_response));
    assert_eq!("foo", content(&cached_response));

    assert!(!has_header(&cached_response, "connection"));
    assert!(!has_header(&cached_response, "proxy-authenticate"));
    assert!(!has_header(&cached_response, "proxy-authentication-info"));
    assert!(!has_header(&cached_response, "proxy-authorization"));

    assert!(has_header(&cached_response, "cache-control"));
    assert!(has_header(&cached_response, "content-type"));
    assert!(has_header(&cached_response, "x-custom-header"));
}

#[test]
fn testHeuristicFreshnessWithLastModified() {
    let t = set_up();
    let last_modified =
        php2rs_compatibility_tools::value::datetime::gmdate("D, d M Y H:i:s T", time() - 3600); // 1 hour ago
    let client = t.build_client(vec![
        response(
            "foo",
            info(200, headers([("Last-Modified", &last_modified)])),
        ),
        plain("bar"),
    ]);

    // First request caches with heuristic
    let response = get(&client, "http://example.com/heuristic");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));

    // Heuristic: 10% of 3600s = 360s; should be fresh within this time
    sleep(359); // 5 minutes

    let response = get(&client, "http://example.com/heuristic");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));

    // After heuristic expires
    sleep(2); // Total 361s, past 360s heuristic

    let response = get(&client, "http://example.com/heuristic");
    assert_eq!(200, status(&response));
    assert_eq!("bar", content(&response));
}

#[test]
fn testResponseInfluencingHeadersAffectCacheKey() {
    let t = set_up();
    let client = t.build_client(vec![
        response(
            "response for en",
            info(200, headers([("Cache-Control", "max-age=300")])),
        ),
        response("response for fr", code(200)),
    ]);
    let url = "http://example.com/lang-test";

    // First request with Accept-Language: en
    let response = request(&client, "GET", url, accept_language("en"));
    assert_eq!(200, status(&response));
    assert_eq!("response for en", content(&response));

    // Same request with Accept-Language: en should return cached response
    let response = request(&client, "GET", url, accept_language("en"));
    assert_eq!(200, status(&response));
    assert_eq!("response for en", content(&response));

    // Request with Accept-Language: fr should fetch new response
    let response = request(&client, "GET", url, accept_language("fr"));
    assert_eq!(200, status(&response));
    assert_eq!("response for fr", content(&response));
}

/// `['body' => $body]`.
fn body(body: &str) -> PhpArray {
    assoc([("body", s(body))])
}

#[test]
fn testUnsafeInvalidationInBypassFlow() {
    let t = set_up();
    let client = t.build_client(vec![
        response(
            "initial get",
            info(200, headers([("Cache-Control", "max-age=300")])),
        ),
        response("", code(204)),
        response("after invalidate", code(200)),
    ]);
    let url = "http://example.com/unsafe-test";

    // Warm cache with GET
    let response = get(&client, url);
    assert_eq!(200, status(&response));
    assert_eq!("initial get", content(&response));

    // Unsafe POST with body (bypasses cache but invalidates on successful responses)
    let response = request(&client, "POST", url, body("invalidate"));
    assert_eq!(204, status(&response));
    assert_eq!("", content(&response));

    // Next GET should miss cache and fetch new
    let response = get(&client, url);
    assert_eq!(200, status(&response));
    assert_eq!("after invalidate", content(&response));
}

#[test]
fn testUnknownMethodInvalidationInBypassFlow() {
    let t = set_up();
    let mock_client = mock_client(vec![
        response(
            "initial get",
            info(200, headers([("Cache-Control", "max-age=300")])),
        ),
        response("", code(204)),
        response("after invalidate", code(200)),
    ]);

    let client = t.client(mock_client);
    let url = "http://example.com/unknown-method-test";

    let response = get(&client, url);
    assert_eq!(200, status(&response));
    assert_eq!("initial get", content(&response));

    // Deliberately unknown methods are treated as unsafe and must invalidate cache entries on successful responses.
    let response = request(&client, "FOO", url, body("invalidate"));
    assert_eq!(204, status(&response));
    assert_eq!("", content(&response));

    let response = get(&client, url);
    assert_eq!(200, status(&response));
    assert_eq!("after invalidate", content(&response));
}

#[test]
fn testNoInvalidationOnInformationalResponseInBypassFlow() {
    let t = set_up();
    let mock_client = mock_client(vec![
        response(
            "initial get",
            info(200, headers([("Cache-Control", "max-age=300")])),
        ),
        response("", code(103)),
        response("should not be fetched", code(200)),
    ]);

    let client = t.client(mock_client);
    let url = "http://example.com/no-invalidate-1xx-test";

    let response = get(&client, url);
    assert_eq!(200, status(&response));
    assert_eq!("initial get", content(&response));

    let response = request(&client, "FOO", url, body("do not invalidate"));
    assert_eq!(103, status(&response));
    assert_eq!("", content_unchecked(&response));

    // Informational response must not invalidate.
    let response = get(&client, url);
    assert_eq!(200, status(&response));
    assert_eq!("initial get", content(&response));
}

#[test]
fn testNoInvalidationOnErrorInBypassFlow() {
    let t = set_up();
    let client = t.build_client(vec![
        response(
            "initial get",
            info(200, headers([("Cache-Control", "max-age=300")])),
        ),
        response("server error", code(500)),
        plain("should not be fetched"),
    ]);
    let url = "http://example.com/no-invalidate-test";

    // Warm cache with GET
    let response = get(&client, url);
    assert_eq!(200, status(&response));
    assert_eq!("initial get", content(&response));

    // Unsafe POST with body (bypasses cache, but 500 shouldn't invalidate)
    let response = request(&client, "POST", url, body("no invalidate"));
    assert_eq!(500, status(&response));

    // Next GET should hit cache
    let response = get(&client, url);
    assert_eq!(200, status(&response));
    assert_eq!("initial get", content(&response));
}

#[test]
fn testMultipleValuesForResponseInfluencingHeadersAffectCacheKey() {
    let t = set_up();
    // Test that multiple values for a response-influencing header (like Accept-Language)
    // result in different cache keys and don't incorrectly share cached responses.
    let client = t.build_client(vec![
        response(
            "response for de",
            info(200, headers([("Cache-Control", "max-age=300")])),
        ),
        response("response for de-fr", code(200)),
        response("response for fr", code(200)),
    ]);
    let url = "http://example.com/lang-multi";

    // First request with Accept-Language: de
    let response = request(&client, "GET", url, accept_language("de"));
    assert_eq!(200, status(&response));
    assert_eq!("response for de", content(&response));

    // Same request with Accept-Language: de should return cached response
    let response = request(&client, "GET", url, accept_language("de"));
    assert_eq!(200, status(&response));
    assert_eq!("response for de", content(&response));

    // Request with multiple Accept-Language values should fetch new response
    // because the cache key includes all header values
    let options = with_headers(header_values("Accept-Language", &["de", "fr"]));
    let response = request(&client, "GET", url, options);
    assert_eq!(200, status(&response));
    assert_eq!("response for de-fr", content(&response));

    // Request with only Accept-Language: fr should fetch yet another response
    let response = request(&client, "GET", url, accept_language("fr"));
    assert_eq!(200, status(&response));
    assert_eq!("response for fr", content(&response));
}

#[test]
fn testETagRevalidationWithTraceableClient() {
    let t = set_up();
    let mock_client = mock_client(vec![
        response(
            "foo",
            info(
                200,
                headers([("ETag", "\"abc123\""), ("Cache-Control", "max-age=5")]),
            ),
        ),
        response("", info(304, headers([("ETag", "\"abc123\"")]))),
    ]);

    let caching_client = t.client(mock_client);
    let client = TraceableHttpClient::new(caching_client, None, None);

    let response = get(&client, "http://example.com/etag-traceable");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));

    sleep(6);

    let response = get(&client, "http://example.com/etag-traceable");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));
}

/// `['headers' => [$name => $value]]`.
fn conditional(name: &str, value: &str) -> PhpArray {
    with_headers(headers([(name, value)]))
}

#[test]
fn testConditional304FromUserHeadersIsPassedThroughAndDoesNotFreshenCacheWhenValidatorsDoNotMatch()
{
    let t = set_up();
    let mock_client = mock_client(vec![
        response(
            "cached",
            info(
                200,
                headers([("ETag", "\"cache-etag\""), ("Cache-Control", "max-age=0")]),
            ),
        ),
        response("", code(304)),
    ]);

    let client = t.client(mock_client);
    let url = "http://example.com/user-conditional-304";

    let response = get(&client, url);
    assert_eq!("cached", content(&response));

    let response = request(
        &client,
        "GET",
        url,
        conditional("If-None-Match", "\"user-etag\""),
    );

    assert_eq!(304, status(&response));
    assert_eq!("", content_unchecked(&response));
}

#[test]
fn testConditional304FromUserHeadersIsPassedThroughAndFreshensCacheWhenValidatorsMatch() {
    let t = set_up();
    let request_count = Arc::new(std::sync::atomic::AtomicI64::new(0));
    let count = Arc::clone(&request_count);
    let mock_client = MockHttpClient::with_factory(ResponseFactory::callback(move |_, _, _| {
        let n = count.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;

        Ok(Returned::from(match n {
            1 => MockResponse::new(
                "cached",
                info(
                    200,
                    headers([("ETag", "\"cache-etag\""), ("Cache-Control", "max-age=0")]),
                ),
            ),
            2 => MockResponse::new(
                "",
                info(
                    304,
                    headers([("ETag", "\"cache-etag\""), ("Cache-Control", "max-age=60")]),
                ),
            ),
            _ => MockResponse::new("should not be requested", code(500)),
        }))
    }));

    let client = t.client(mock_client);
    let url = "http://example.com/matching-user-conditional-304";

    let response = get(&client, url);
    assert_eq!("cached", content(&response));

    let response = request(
        &client,
        "GET",
        url,
        conditional("If-None-Match", "\"cache-etag\""),
    );

    assert_eq!(304, status(&response));
    assert_eq!("", content_unchecked(&response));

    let response = get(&client, url);
    assert_eq!("cached", content(&response));
    assert_eq!(2, request_count.load(std::sync::atomic::Ordering::SeqCst));
}

#[test]
fn testConditional304FromCacheRevalidationIsPassedThroughWhenResponseValidatorsDoNotMatch() {
    let t = set_up();
    let mock_client = mock_client(vec![
        response(
            "cached",
            info(
                200,
                headers([("ETag", "\"cache-etag\""), ("Cache-Control", "max-age=0")]),
            ),
        ),
        response("", info(304, headers([("ETag", "\"other-etag\"")]))),
    ]);

    let client = t.client(mock_client);
    let url = "http://example.com/mismatching-response-validator-304";

    let response = get(&client, url);
    assert_eq!("cached", content(&response));

    let response = get(&client, url);

    assert_eq!(304, status(&response));
    assert_eq!("", content_unchecked(&response));
}

#[test]
fn testRevalidationForwardsExpectedConditionalHeaders() {
    let t = set_up();
    let request_count = Arc::new(std::sync::atomic::AtomicI64::new(0));
    let count = Arc::clone(&request_count);
    let mock_client =
        MockHttpClient::with_factory(ResponseFactory::callback(move |_, _, options| {
            let n = count.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;

            if 1 == n {
                return Ok(Returned::from(MockResponse::new(
                    "cached",
                    info(
                        200,
                        headers([
                            ("ETag", "\"cache-etag\""),
                            ("Last-Modified", "Wed, 21 Oct 2015 07:28:00 GMT"),
                            ("Cache-Control", "max-age=0"),
                        ]),
                    ),
                )));
            }

            if 2 == n {
                assert_eq!(
                    vec!["If-None-Match: \"user-etag\""],
                    normalized(options, "if-none-match")
                );
                assert!(!has_normalized(options, "if-modified-since"));

                return Ok(Returned::from(MockResponse::new("", code(304))));
            }

            assert_eq!(
                vec!["If-None-Match: \"cache-etag\""],
                normalized(options, "if-none-match")
            );
            assert!(has_normalized(options, "if-modified-since"));

            Ok(Returned::from(MockResponse::new(
                "",
                info(304, headers([("ETag", "\"cache-etag\"")])),
            )))
        }));

    let client = t.client(mock_client);
    let url = "http://example.com/conditional-headers";

    let response = get(&client, url);
    assert_eq!("cached", content(&response));

    let response = request(
        &client,
        "GET",
        url,
        conditional("If-None-Match", "\"user-etag\""),
    );
    assert_eq!(304, status(&response));

    let response = get(&client, url);
    assert_eq!(200, status(&response));
    // The callback's assertions ran: three requests reached it.
    assert_eq!(3, request_count.load(std::sync::atomic::Ordering::SeqCst));
}

#[test]
fn test304StrongEtagDoesNotMatchWeakCachedEtag() {
    let t = set_up();
    let mock_client = mock_client(vec![
        response(
            "cached",
            info(
                200,
                headers([("ETag", "W/\"abc123\""), ("Cache-Control", "max-age=0")]),
            ),
        ),
        response("", info(304, headers([("ETag", "\"abc123\"")]))),
    ]);

    let client = t.client(mock_client);

    let response = get(&client, "http://example.com/strong-vs-weak");
    assert_eq!("cached", content(&response));

    let response = get(&client, "http://example.com/strong-vs-weak");
    assert_eq!(304, status(&response));
}

#[test]
fn testFreshCachedResponseHonorsMatchingClientIfNoneMatch() {
    let t = set_up();
    let mock_client = mock_client(vec![
        response(
            "cached",
            info(
                200,
                headers([("ETag", "\"cache-etag\""), ("Cache-Control", "max-age=300")]),
            ),
        ),
        plain("should not be served"),
    ]);

    let client = t.client(mock_client);
    let url = "http://example.com/fresh-client-conditional";

    let response = get(&client, url);
    assert_eq!("cached", content(&response));

    let response = request(
        &client,
        "GET",
        url,
        conditional("If-None-Match", "W/\"cache-etag\""),
    );

    assert_eq!(304, status(&response));
    assert_eq!("", content_unchecked(&response));
}

#[test]
fn testFreshCachedResponseHonorsMatchingClientIfModifiedSince() {
    let t = set_up();
    let last_modified = "Wed, 21 Oct 2015 07:28:00 GMT";
    let mock_client = mock_client(vec![
        response(
            "cached",
            info(
                200,
                headers([
                    ("Last-Modified", last_modified),
                    ("Cache-Control", "max-age=300"),
                ]),
            ),
        ),
        plain("should not be served"),
    ]);

    let client = t.client(mock_client);
    let url = "http://example.com/fresh-client-modified-since";

    let response = get(&client, url);
    assert_eq!("cached", content(&response));

    let response = request(
        &client,
        "GET",
        url,
        conditional("If-Modified-Since", last_modified),
    );

    assert_eq!(304, status(&response));
    assert_eq!("", content_unchecked(&response));
}

#[test]
fn testStaleResponseWithTraceableClient() {
    let t = set_up();
    let mock_client = mock_client(vec![
        response(
            "foo",
            info(
                200,
                headers([("Cache-Control", "max-age=1, stale-if-error=60")]),
            ),
        ),
        response("", code(500)),
    ]);

    let caching_client = t.client(mock_client);
    let client = TraceableHttpClient::new(caching_client, None, None);

    let response = get(&client, "http://example.com/stale-traceable");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));

    sleep(2);

    let response = get(&client, "http://example.com/stale-traceable");
    assert_eq!(200, status(&response));
    assert_eq!("foo", content(&response));
}

#[test]
fn testETagRevalidationWithNativeHttpClient() {
    // `TestHttpServer::start()`: the shared server on port 8057.
    let _server = crate::http_client_test_case::set_up();
    let t = set_up();

    let client = TraceableHttpClient::new(
        t.client(NativeHttpClient::new(PhpArray::new(), 6).expect("the client")),
        None,
        None,
    );

    let response = get(&client, "http://localhost:8057/304/etag");
    assert_eq!(200, status(&response));
    let body = content(&response);
    assert!(
        !body.is_empty(),
        "Legacy symfony/http-client-contracts in use"
    );

    // the server returns 304 when If-None-Match matches
    let response = get(&client, "http://localhost:8057/304/etag");
    assert_eq!(200, status(&response));
    assert_eq!(body, content(&response));
}

#[test]
fn testNullMaxTtlTriggersDeprecation() {
    let t = set_up();
    let ((), deprecations) = symfony_deprecation_contracts::collect(|| {
        CachingHttpClient::new(
            mock_client(Vec::new()),
            Arc::clone(&t.cache_adapter),
            PhpArray::new(),
            true,
            None,
        )
        .unwrap();
    });

    assert_eq!(
        vec![
            "Since symfony/http-client 8.1: Passing null as \"$maxTtl\" to \"Symfony\\Component\\HttpClient\\CachingHttpClient::__construct()\" is deprecated, pass a positive integer instead."
                .to_owned()
        ],
        deprecations
            .iter()
            .map(|d| String::from_utf8_lossy(&d.message).into_owned())
            .collect::<Vec<_>>()
    );
}

/// `['response_headers' => $headers]`.
fn with_response_headers(headers: PhpArray) -> PhpArray {
    php_array!["response_headers" => headers]
}

/// `new MockResponse($pieces, $info)`.
fn pieces<const N: usize>(pieces: [&'static str; N], info: PhpArray) -> FactoryItem {
    FactoryItem::from(MockResponse::new(MockBody::pieces(pieces), info))
}

/// `new ArrayAdapter(0, false)`, and the cache over it.
fn items() -> (ArrayAdapter, Arc<TagAwareAdapter>) {
    let items = ArrayAdapter::with_options(0, false, 0.0, 0, None).unwrap();
    let cache = Arc::new(TagAwareAdapter::new(Arc::new(items.clone()), None, None));
    (items, cache)
}

/// `new CachingHttpClient($client, $cache, $defaultOptions, true, $maxTtl)`.
fn caching<C: HttpClientInterface + 'static>(
    client: C,
    cache: &Arc<TagAwareAdapter>,
    max_ttl: i64,
) -> CachingHttpClient<C, TagAwareAdapter> {
    CachingHttpClient::new(
        client,
        Arc::clone(cache),
        PhpArray::new(),
        true,
        Some(max_ttl),
    )
    .unwrap()
}

/// The values of `$items->getValues()` as `$value['value'] ?? $value`.
fn cached_values(items: &ArrayAdapter) -> Vec<(Vec<u8>, PhpArray)> {
    items
        .get_values(false)
        .into_iter()
        .filter_map(|(key, value)| match value {
            StoredValue::Plain(Value::Array(value)) => match value.get(&Key::from("value")) {
                Some(Value::Array(inner)) => Some((key, inner.clone())),
                _ => Some((key, value)),
            },
            _ => None,
        })
        .collect()
}

/// `self::getCachedChunkKeys($items, $content)`.
fn cached_chunk_keys(items: &ArrayAdapter, content: &str) -> Vec<Vec<u8>> {
    cached_values(items)
        .into_iter()
        .filter(|(_, value)| value.get(&Key::from("content")) == Some(&s(content)))
        .map(|(key, _)| key)
        .collect()
}

/// `self::deleteCachedChunk($items, $content)`.
fn delete_cached_chunk(items: &ArrayAdapter, content: &str) {
    let keys = cached_chunk_keys(items, content);
    assert_eq!(1, keys.len());
    assert!(items.delete_item(&keys[0]).unwrap());
}

/// `date_default_timezone_set($name)`. The default belongs to the thread,
/// and each test has its own.
fn set_default_timezone(name: &str) {
    assert!(datetime::date_default_timezone_set(name));
}

const RESOURCE: &str = "https://example.com/resource";

#[rstest]
#[case::origin_fallback(PhpArray::new(), 200)]
#[case::cache_only(with_headers(headers([("Cache-Control", "only-if-cached")])), 504)]
fn testItTreatsMissingCachedChunkAsCacheMiss(#[case] options: PhpArray, #[case] expected: i64) {
    let _t = set_up();
    let (items, cache) = items();
    let max_age = || with_response_headers(headers([("Cache-Control", "max-age=300")]));
    let (mock_client, decorated) = shared(mock_client(vec![
        pieces(["first ", "second"], max_age()),
        response("replacement", max_age()),
    ]));
    let client = caching(decorated, &cache, 86400);

    assert_eq!("first second", content(&get(&client, RESOURCE)));

    delete_cached_chunk(&items, "first second");

    let response = request(&client, "GET", RESOURCE, options);
    assert_eq!(expected, status(&response));

    if expected == 200 {
        assert_eq!("replacement", content(&response));
        assert_eq!("replacement", content(&get(&client, RESOURCE)));
        assert_eq!(2, mock_client.get_requests_count());
    } else {
        assert_eq!("", content_unchecked(&response));
        assert_eq!(1, mock_client.get_requests_count());
    }
}

#[test]
fn testItRefetchesWithoutValidatorsWhenRevalidatedCachedChunkIsMissing() {
    let _t = set_up();
    let (items, cache) = items();
    let replacement = MockResponse::new(
        "replacement",
        with_response_headers(headers([("Cache-Control", "max-age=300")])),
    );
    let (mock_client, decorated) = shared(mock_client(vec![
        pieces(
            ["first ", "second"],
            with_response_headers(headers([
                ("Cache-Control", "max-age=0"),
                ("ETag", "\"abc\""),
            ])),
        ),
        response("", info(304, headers([("ETag", "\"abc\"")]))),
        FactoryItem::from(Arc::clone(&replacement)),
    ]));
    let client = caching(decorated, &cache, 86400);

    assert_eq!("first second", content(&get(&client, RESOURCE)));
    delete_cached_chunk(&items, "first second");

    let response = get(&client, RESOURCE);
    assert_eq!(200, status(&response));
    assert_eq!("replacement", content(&response));
    assert_eq!(
        None,
        sent_header(&replacement.get_request_options(), "if-none-match")
    );
    assert_eq!(1, cached_chunk_keys(&items, "replacement").len());

    assert_eq!("replacement", content(&get(&client, RESOURCE)));
    assert_eq!(3, mock_client.get_requests_count());
}

#[test]
fn testItDoesNotRevalidateTheRefetchOfAMissingCachedChunk() {
    let _t = set_up();
    let (items, cache) = items();
    let not_modified = || response("", info(304, headers([("ETag", "\"abc\"")])));
    let (mock_client, decorated) = shared(mock_client(vec![
        pieces(
            ["first ", "second"],
            with_response_headers(headers([
                ("Cache-Control", "max-age=0"),
                ("ETag", "\"abc\""),
            ])),
        ),
        not_modified(),
        not_modified(),
    ]));
    let client = caching(decorated, &cache, 86400);

    assert_eq!("first second", content(&get(&client, RESOURCE)));
    delete_cached_chunk(&items, "first second");

    assert_eq!(304, status(&get(&client, RESOURCE)));
    assert_eq!(3, mock_client.get_requests_count());
}

/// The client of the two tests below: a stale response whose body is
/// missing from the cache, then `$second`.
fn stale_without_body(second: FactoryItem) -> CachingHttpClient<MockHttpClient, TagAwareAdapter> {
    let (items, cache) = items();
    let mock_client = mock_client(vec![
        pieces(
            ["first ", "second"],
            with_response_headers(headers([("Cache-Control", "max-age=0, stale-if-error=60")])),
        ),
        second,
    ]);
    let client = caching(mock_client, &cache, 86400);

    assert_eq!("first second", content(&get(&client, RESOURCE)));
    delete_cached_chunk(&items, "first second");

    client
}

#[test]
fn testItForwardsServerErrorWhenStaleCachedChunkIsMissing() {
    let _t = set_up();
    let client = stale_without_body(response("error", code(500)));

    let response = get(&client, RESOURCE);
    assert_eq!(500, status(&response));
    assert_eq!("error", content_unchecked(&response));
}

#[test]
fn testItForwardsTransportErrorWhenStaleCachedChunkIsMissing() {
    let _t = set_up();
    let client = stale_without_body(response("", php_array!["error" => "Connection refused"]));

    let e = get(&client, RESOURCE).get_status_code().unwrap_err();
    assert!(e.is_a("Symfony\\Component\\HttpClient\\Exception\\TransportException"));
    assert!(e.message().to_string().contains("Connection refused"));
}

#[test]
fn testVariantsOfTheSameUrlAreCachedSideBySide() {
    let t = set_up();
    let (requests, mock_client) = recorder(
        |_, _| (),
        |_, _, options| {
            MockResponse::new(
                sent_header(options, "accept").unwrap(),
                with_response_headers(headers([
                    ("Cache-Control", "max-age=300"),
                    ("Vary", "Accept"),
                ])),
            )
        },
    );
    let client = t.client(mock_client);

    for round in ["first", "second"] {
        for accept in ["application/json", "application/xml"] {
            let options = with_headers(headers([("Accept", accept)]));
            let response = request(&client, "GET", "http://example.com/", options);
            assert_eq!(format!("Accept: {accept}"), content(&response), "{round}");
        }
    }

    assert_eq!(2, requests.lock().unwrap().len());
}

#[test]
fn testResponseStoredBeforeTheVaryHeaderChangedIsEvicted() {
    let t = set_up();
    let vary =
        || with_response_headers(headers([("Cache-Control", "max-age=300"), ("Vary", "Foo")]));
    let client = t.build_client(vec![
        response("for foo", vary()),
        response(
            "without vary",
            with_response_headers(headers([("Cache-Control", "max-age=1")])),
        ),
        response("for bar", vary()),
        response("for foo again", vary()),
    ]);
    let with_foo = |value: &str| {
        let options = with_headers(headers([("Foo", value)]));
        content(&request(&client, "GET", "http://example.com/", options))
    };

    assert_eq!("for foo", with_foo("foo"));
    assert_eq!("for foo", with_foo("foo"));
    assert_eq!("without vary", with_foo("bar"));
    sleep(2);
    assert_eq!("for bar", with_foo("bar"));
    assert_eq!("for foo again", with_foo("foo"));
}

#[test]
fn testItCanStreamNoStoreResponseWithOtherResponses() {
    let t = set_up();
    let client = t.build_client(vec![response("foo", code(200)), response("bar", code(200))]);

    let no_store = with_headers(headers([("Cache-Control", "no-store")]));
    let no_store_response = request(&client, "GET", "http://example.com/foo", no_store);
    let async_response = get(&client, "http://example.com/bar");

    assert_eq!(
        "foobar",
        collect(&client, vec![no_store_response, async_response])
    );
}

#[test]
fn testNumberOfCacheItemsDoesNotDependOnHowTheBodyIsChunked() {
    let _t = set_up();
    let (items, cache) = items();
    let body = "-".repeat(20000);
    let max_age = || with_response_headers(headers([("Cache-Control", "max-age=300")]));
    let (mock_client, decorated) = shared(mock_client(vec![
        response(&body, max_age()),
        FactoryItem::from(MockResponse::new(
            MockBody::pieces(vec!["-"; 20000]),
            max_age(),
        )),
    ]));
    let client = caching(decorated, &cache, 86400);

    assert_eq!(body, content(&get(&client, "http://example.com/one-chunk")));
    let items_count = items.get_values(false).len();

    let url = "http://example.com/one-byte-chunks";
    assert_eq!(body, content(&get(&client, url)));
    assert_eq!(2 * items_count, items.get_values(false).len());

    assert_eq!(body, content(&get(&client, url)));
    assert_eq!(2, mock_client.get_requests_count());
}

#[test]
fn testCachedBodyStoredInManySmallItemsIsReadInLargerPieces() {
    let _t = set_up();
    let (items, cache) = items();
    let (mock_client, decorated) = shared(mock_client(vec![response(
        "-",
        with_response_headers(headers([("Cache-Control", "max-age=300")])),
    )]));
    let client = caching(decorated, &cache, 86400);

    assert_eq!("-", content(&get(&client, "http://example.com/")));

    // store the body with one item per byte, like before chunks were merged
    let (metadata_key, mut metadata) = cached_values(&items)
        .into_iter()
        .find(|(_, value)| value.contains_key(&Key::from("status_code")))
        .unwrap();
    metadata.insert("next_chunk", s("chunk0"));
    let store = |key: &[u8], value: PhpArray| {
        let mut item = cache.get_item(key).unwrap();
        item.set(Value::Array(value));
        assert!(cache.save_deferred(&item));
    };
    store(&metadata_key, metadata);
    for i in 0..20000 {
        let next_chunk = if i < 19999 {
            s(format!("chunk{}", i + 1))
        } else {
            Value::Null
        };
        store(
            format!("chunk{i}").as_bytes(),
            php_array!["content" => "-", "next_chunk" => next_chunk],
        );
    }
    assert!(cache.commit());

    let response = get(&client, "http://example.com/");
    let pieces = client
        .stream(vec![Arc::clone(&response)], None)
        .filter(|item| {
            let (_, chunk) = item.as_ref().unwrap();
            !chunk.get_content().unwrap().as_bytes().is_empty()
        })
        .count();

    assert_eq!("-".repeat(20000), content(&response));
    assert_eq!(2, pieces);
    assert_eq!(1, mock_client.get_requests_count());
}

#[test]
fn testRedirectsThatAreNotFollowedAreCachedSeparately() {
    let t = set_up();
    let (_, mock_client) = recorder(
        |_, _| (),
        |_, _, options| {
            if options
                .get(&Key::from("max_redirects"))
                .is_none_or(Value::is_truthy)
            {
                MockResponse::new(
                    "final",
                    with_response_headers(headers([("Cache-Control", "max-age=300")])),
                )
            } else {
                MockResponse::new(
                    "moved",
                    info(
                        301,
                        headers([("Location", "/final"), ("Cache-Control", "max-age=300")]),
                    ),
                )
            }
        },
    );
    let client = t.client(mock_client);

    for state in ["stored", "cached"] {
        let options = php_array!["max_redirects" => 0];
        let response = request(&client, "GET", "http://example.com/moved", options);
        assert_eq!(301, status(&response), "{state}");
        assert_eq!("moved", content_unchecked(&response), "{state}");
        assert_eq!("cached" == state, has_header(&response, "age"), "{state}");

        let response = get(&client, "http://example.com/moved");
        assert_eq!(200, status(&response), "{state}");
        assert_eq!("final", content(&response), "{state}");
        assert_eq!("cached" == state, has_header(&response, "age"), "{state}");
    }
}

#[rstest]
#[case(s("0"))]
#[case(s("-1"))]
#[case(s("3600"))]
#[case(s("not-a-date"))]
#[case(Value::Array(php_array!["0", "Thu, 01 Jan 2099 00:00:00 GMT"]))]
#[case(s("Thu, 01 Jan 2099 00:00:00 +0100"))]
#[case(s("Fri, 01 Jan 2099 00:00:00 GMT"))]
fn testInvalidExpiresDoesNotProvideExplicitFreshness(#[case] expires: Value) {
    let t = set_up();
    let second_response = MockResponse::new("fresh redirect", code(302));
    let client = t.build_client(vec![
        response(
            "invalid expires",
            info(302, php_array!["Expires" => expires, "ETag" => "\"v1\""]),
        ),
        FactoryItem::from(Arc::clone(&second_response)),
    ]);

    let [first, second] = statuses_and_bodies(&client, "http://example.com/invalid-expires");
    assert_eq!((302, "invalid expires".to_owned()), first);
    assert_eq!((302, "fresh redirect".to_owned()), second);
    assert_eq!(
        None,
        sent_header(&second_response.get_request_options(), "if-none-match")
    );
}

#[rstest]
#[case(s("0"))]
#[case(s("-1"))]
#[case(s("3600"))]
#[case(s("not-a-date"))]
#[case(Value::Array(php_array!["0", "Thu, 01 Jan 2099 00:00:00 GMT"]))]
#[case(s("Thu, 01 Jan 2099 00:00:00 +0100"))]
#[case(s("Fri, 01 Jan 2099 00:00:00 GMT"))]
fn testInvalidExpiresMeansAlreadyExpired(#[case] expires: Value) {
    let t = set_up();
    set_default_timezone("Europe/Paris");
    let last_modified = http_date(time() - 30 * 86400);
    let client = t.build_client(vec![
        response(
            "first",
            with_response_headers(
                php_array!["Expires" => expires, "Last-Modified" => last_modified],
            ),
        ),
        response("second", PhpArray::new()),
    ]);

    assert_eq!(
        ("first".to_owned(), "second".to_owned()),
        twice(&client, "http://example.com/invalid-expires")
    );
}

#[rstest]
#[case::imf_fixdate(|time| gmdate("D, d M Y H:i:s \\G\\M\\T", time))]
#[case::rfc_850(|time| gmdate("l, d-M-y H:i:s \\G\\M\\T", time))]
#[case::asctime(|time| format!("{} {:>2} {}", gmdate("D M", time), gmdate("j", time), gmdate("H:i:s Y", time)))]
#[case::imf_fixdate_with_0000(|time| gmdate("D, d M Y H:i:s +0000", time))]
#[case::imf_fixdate_with_utc(|time| gmdate("D, d M Y H:i:s \\U\\T\\C", time))]
#[case::imf_fixdate_in_lowercase(|time| gmdate("D, d M Y H:i:s \\G\\M\\T", time).to_lowercase())]
fn testExpiresIsReadAsUtcInEachHttpDateFormat(#[case] format: fn(i64) -> String) {
    let t = set_up();
    set_default_timezone("America/New_York");
    let expires = format(time() + 60);
    let client = t.build_client(vec![
        response(
            "first",
            with_response_headers(headers([("Expires", &expires)])),
        ),
        response("second", PhpArray::new()),
    ]);

    let url = "http://example.com/expires";
    assert_eq!(
        ("first".to_owned(), "first".to_owned()),
        twice(&client, url)
    );

    sleep(61);

    assert_eq!("second", content(&get(&client, url)));
}

#[test]
fn testExpiresAfter2038() {
    let t = set_up();
    let client = t.build_client(vec![
        response(
            "first",
            with_response_headers(headers([("Expires", "Thu, 01 Jan 2099 00:00:00 GMT")])),
        ),
        response("second", PhpArray::new()),
    ]);

    assert_eq!(
        ("first".to_owned(), "first".to_owned()),
        twice(&client, "http://example.com/expires")
    );
}

#[test]
fn testRfc850TwoDigitYearMoreThan50YearsAheadIsInThePastCentury() {
    let t = set_up();
    let year: i32 = gmdate("Y", time()).parse().unwrap();
    let new_year = |year: i32| {
        let date = php2rs_compatibility_tools::date::DateTimeImmutable::new(
            &format!("{year}-01-01 00:00:00 UTC"),
            None,
        );
        gmdate("l, d-M-y H:i:s \\G\\M\\T", date.unwrap().get_timestamp())
    };
    let expiring = |body: &str, expires: &str| {
        response(body, with_response_headers(headers([("Expires", expires)])))
    };
    let client = t.build_client(vec![
        expiring("next fifty years", &new_year(year + 50)),
        expiring("past century", &new_year(year + 51 - 100)),
        response("fresh", PhpArray::new()),
    ]);

    assert_eq!(
        ("next fifty years".to_owned(), "next fifty years".to_owned()),
        twice(&client, "http://example.com/next-fifty-years")
    );
    assert_eq!(
        ("past century".to_owned(), "fresh".to_owned()),
        twice(&client, "http://example.com/past-century")
    );
}

#[test]
fn testInvalidLastModifiedGivesNoHeuristicFreshness() {
    let t = set_up();
    set_default_timezone("America/New_York");
    let client = t.build_client(vec![
        response(
            "first",
            with_response_headers(headers([("Last-Modified", "-1")])),
        ),
        response("second", PhpArray::new()),
    ]);

    assert_eq!(
        ("first".to_owned(), "second".to_owned()),
        twice(&client, "http://example.com/invalid-last-modified")
    );
}

#[test]
fn testInvalidLastModifiedIsNotSentAsValidator() {
    let t = set_up();
    let second_response = MockResponse::new("second", PhpArray::new());
    let client = t.build_client(vec![
        response(
            "first",
            with_response_headers(headers([
                ("Last-Modified", "-1"),
                ("Cache-Control", "max-age=0"),
            ])),
        ),
        FactoryItem::from(Arc::clone(&second_response)),
    ]);

    assert_eq!(
        ("first".to_owned(), "second".to_owned()),
        twice(&client, "http://example.com/invalid-last-modified")
    );
    assert_eq!(
        None,
        sent_header(&second_response.get_request_options(), "if-modified-since")
    );
}

#[test]
fn testInvalidLastModifiedDoesNotMatchClientIfModifiedSince() {
    let t = set_up();
    set_default_timezone("America/New_York");
    let client = t.build_client(vec![response(
        "cached",
        with_response_headers(headers([
            ("Last-Modified", "-1"),
            ("Cache-Control", "max-age=300"),
        ])),
    )]);

    let url = "http://example.com/invalid-last-modified";
    assert_eq!("cached", content(&get(&client, url)));

    let now = http_date(time());
    let options = with_headers(headers([("If-Modified-Since", &now)]));
    let response = request(&client, "GET", url, options);

    assert_eq!(200, status(&response));
    assert_eq!("cached", content(&response));
}

#[rstest]
#[case("-1")]
#[case("3600")]
fn testInvalidIfModifiedSinceIsIgnored(#[case] if_modified_since: &str) {
    let t = set_up();
    let client = t.build_client(vec![response(
        "cached",
        with_response_headers(headers([
            ("Last-Modified", "Wed, 21 Oct 2015 07:28:00 GMT"),
            ("Cache-Control", "max-age=300"),
        ])),
    )]);

    let url = "http://example.com/invalid-if-modified-since";
    assert_eq!("cached", content(&get(&client, url)));

    let options = with_headers(headers([("If-Modified-Since", if_modified_since)]));
    let response = request(&client, "GET", url, options);

    assert_eq!(200, status(&response));
    assert_eq!("cached", content(&response));
}

#[rstest]
#[case(headers([("Date", "-1"), ("Cache-Control", "max-age=600")]))]
#[case(headers([("Date", "3600"), ("Expires", "Thu, 01 Jan 2099 00:00:00 GMT")]))]
fn testInvalidDateFallsBackToTheResponseTime(#[case] headers: PhpArray) {
    let t = set_up();
    set_default_timezone("America/New_York");
    let client = t.build_client(vec![
        response("first", with_response_headers(headers)),
        response("second", PhpArray::new()),
    ]);

    assert_eq!(
        ("first".to_owned(), "first".to_owned()),
        twice(&client, "http://example.com/invalid-date")
    );
}

#[rstest]
#[case::zero("0")]
#[case::shorter("1")]
#[case::longer("1000")]
fn testRevalidationKeepsTheContentLengthOfTheStoredResponse(#[case] content_length: &str) {
    let t = set_up();
    let client = t.build_client(vec![
        response(
            "foo",
            with_response_headers(headers([
                ("ETag", "\"abc\""),
                ("Cache-Control", "max-age=1"),
                ("Content-Length", "3"),
            ])),
        ),
        response(
            "",
            info(
                304,
                headers([
                    ("ETag", "\"abc\""),
                    ("Cache-Control", "max-age=60"),
                    ("Content-Length", content_length),
                ]),
            ),
        ),
    ]);

    assert_eq!("foo", content(&get(&client, "http://example.com/")));

    sleep(2);

    for state in ["revalidated", "cached"] {
        let response = get(&client, "http://example.com/");
        assert_eq!("foo", content(&response), "{state}");
        assert_eq!(
            Some(&Value::Array(php_array!["3"])),
            response_headers(&response).get(&Key::from("content-length")),
            "{state}"
        );
    }
}

const PERMANENT: &str = "HTTP/1.1 301 Moved Permanently";
const FOUND: &str = "HTTP/1.1 302 Found";

#[rstest]
#[case::no_redirect(&[], ["v1", "v1", "v1"])]
#[case::informational_response(&["HTTP/1.1 103 Early Hints", "Link: </style.css>"], ["v1", "v1", "v1"])]
#[case::permanent(&[PERMANENT, "Location: /v1"], ["v1", "v1", "v1"])]
#[case::permanent_308(&["HTTP/2 308", "location: /v1"], ["v1", "v1", "v1"])]
#[case::modified_recently(&[PERMANENT, "Location: /v1", "Last-Modified: {RECENTLY}"], ["v1", "v1", "v1"])]
#[case::can_be_reused_for_longer(&[PERMANENT, "Location: /v1", "Cache-Control: max-age=86400"], ["v1", "v1", "v1"])]
#[case::can_be_reused_for_10_seconds(&[PERMANENT, "Location: /v1", "Cache-Control: max-age=10"], ["v1", "v1", "v2"])]
#[case::already_expired(&[PERMANENT, "Location: /v1", "Expires: 0"], ["v1", "v2", "v3"])]
#[case::must_be_revalidated(&[PERMANENT, "Location: /v1", "Cache-Control: no-cache"], ["v1", "v2", "v3"])]
#[case::must_not_be_stored(&[PERMANENT, "Location: /v1", "Cache-Control: no-store"], ["v1", "v2", "v3"])]
#[case::found(&[FOUND, "Location: /v1"], ["v1", "v2", "v3"])]
#[case::see_other(&["HTTP/1.1 303 See Other", "Location: /v1"], ["v1", "v2", "v3"])]
#[case::temporary_307(&["HTTP/2 307", "location: /v1"], ["v1", "v2", "v3"])]
#[case::permanent_to_found(&[PERMANENT, "Location: /last", FOUND, "Location: /v1"], ["v1", "v2", "v3"])]
#[case::found_to_permanent(&[FOUND, "Location: /last", PERMANENT, "Location: /v1"], ["v1", "v2", "v3"])]
fn testRedirectedResponseIsNotReusedLongerThanItsRedirects(
    #[case] redirect_headers: &[&str],
    #[case] expected_contents: [&str; 3],
) {
    let t = set_up();
    let recently = http_date(time() - 5);
    let lines: Vec<Value> = redirect_headers
        .iter()
        .map(|line| s(line.replace("{RECENTLY}", &recently)))
        .chain([s("HTTP/1.1 200 OK"), s("Cache-Control: max-age=3600")])
        .collect();
    let (_, mock_client) = recorder(
        |_, _| (),
        move |version, _, _| {
            MockResponse::new(
                format!("v{version}"),
                with_response_headers(PhpArray::list(lines.clone())),
            )
        },
    );
    let client = t.client(mock_client);

    let url = "http://example.com/latest";
    let (first, second) = twice(&client, url);
    sleep(11);
    let third = content(&get(&client, url));

    assert_eq!(
        expected_contents,
        [first, second, third].each_ref().map(String::as_str)
    );
}

#[test]
fn testRevalidationDoesNotExtendTheLifetimeBeyondTheOneOfTheRedirects() {
    let t = set_up();
    let lines = |last: &str| {
        header_lines([
            PERMANENT,
            "Location: /v1",
            "Cache-Control: max-age=10",
            last,
            "Cache-Control: max-age=3600",
            "ETag: \"v1\"",
        ])
    };
    let client = t.build_client(vec![
        response("v1", with_response_headers(lines("HTTP/1.1 200 OK"))),
        response("", info(304, lines("HTTP/1.1 304 Not Modified"))),
        response("v2", PhpArray::new()),
    ]);

    let url = "http://example.com/latest";
    assert_eq!("v1", content(&get(&client, url)));
    sleep(11);
    assert_eq!("v1", content(&get(&client, url)));
    sleep(11);
    assert_eq!("v2", content(&get(&client, url)));
}

#[test]
fn testValidatorsOfAResponseReachedThroughATemporaryRedirectAreNotSent() {
    let t = set_up();
    let (sent_validators, mock_client) = recorder(
        |_, options| sent_header(options, "if-none-match"),
        |_, _, _| {
            MockResponse::new(
                "v1",
                with_response_headers(header_lines([
                    FOUND,
                    "Location: /v1",
                    "HTTP/1.1 200 OK",
                    "ETag: \"v1\"",
                ])),
            )
        },
    );
    let client = t.client(mock_client);

    twice(&client, "http://example.com/latest");

    assert_eq!(vec![None, None], *sent_validators.lock().unwrap());
}

#[test]
fn testRevalidationThroughATemporaryRedirectRemovesTheStoredResponse() {
    let t = set_up();
    let (sent_validators, mock_client) = recorder(
        |_, options| sent_header(options, "if-none-match"),
        |number, _, _| match number {
            1 => MockResponse::new(
                "v1",
                with_response_headers(header_lines([
                    PERMANENT,
                    "Location: /v1",
                    "Cache-Control: max-age=10",
                    "HTTP/1.1 200 OK",
                    "Cache-Control: max-age=3600",
                    "ETag: \"v1\"",
                ])),
            ),
            2 => MockResponse::new(
                "",
                info(
                    304,
                    header_lines([
                        FOUND,
                        "Location: /v1",
                        "HTTP/1.1 304 Not Modified",
                        "Cache-Control: max-age=3600",
                        "ETag: \"v1\"",
                    ]),
                ),
            ),
            _ => MockResponse::new("v2", PhpArray::new()),
        },
    );
    let client = t.client(mock_client);

    let url = "http://example.com/latest";
    assert_eq!("v1", content(&get(&client, url)));
    sleep(11);
    assert_eq!("v1", content(&get(&client, url)));
    assert_eq!("v2", content(&get(&client, url)));
    assert_eq!(
        vec![None, Some("If-None-Match: \"v1\"".to_owned()), None],
        *sent_validators.lock().unwrap()
    );
}

#[test]
fn testUnfollowedRedirectIsStoredWithItsOwnLifetime() {
    let t = set_up();
    let client = t.build_client(vec![
        response(
            "v1",
            with_response_headers(header_lines([
                FOUND,
                "Location: /v1",
                "Cache-Control: max-age=60",
            ])),
        ),
        response("v2", PhpArray::new()),
    ]);

    for _ in 0..2 {
        let options = php_array!["max_redirects" => 0];
        let response = request(&client, "GET", "http://example.com/latest", options);
        assert_eq!("v1", content_unchecked(&response));
    }
}

#[rstest]
#[case::canceled(|response: &Response| response.cancel())]
#[case::destructed(|_: &Response| ())]
fn testDiscardedResponseIsNotCached(#[case] discard: fn(&Response)) {
    let t = set_up();
    let max_age = || info(200, headers([("Cache-Control", "max-age=300")]));
    let (mock_client, decorated) = shared(mock_client(vec![
        pieces(["foo", "bar"], max_age()),
        pieces(["foo", "bar"], max_age()),
    ]));
    let client = t.client(decorated);

    let url = "http://example.com/discarded";
    let response = get(&client, url);
    assert_eq!(200, status(&response));
    discard(&response);
    drop(response);

    for _ in 0..2 {
        assert_eq!("foobar", content(&get(&client, url)));
        assert_eq!(2, mock_client.get_requests_count());
    }
}

#[rstest]
#[case::head("HEAD", 200, Some("3"))]
#[case::no_content("GET", 204, None)]
#[case::content_length_0("GET", 200, Some("0"))]
fn testDiscardedResponseWithoutContentIsCached(
    #[case] method: &str,
    #[case] status_code: i64,
    #[case] content_length: Option<&str>,
) {
    let t = set_up();
    let answer = || {
        let mut headers = headers([("Cache-Control", "max-age=300")]);
        if let Some(content_length) = content_length {
            headers.insert("Content-Length", s(content_length));
        }
        response("", info(status_code, headers))
    };
    let (mock_client, decorated) = shared(mock_client(vec![answer(), answer()]));
    let client = t.client(decorated);

    let url = "http://example.com/discarded";
    let response = request(&client, method, url, PhpArray::new());
    assert_eq!(status_code, status(&response));
    drop(response);

    let response = request(&client, method, url, PhpArray::new());
    assert_eq!(status_code, status(&response));
    assert_eq!("", content(&response));
    assert_eq!(1, mock_client.get_requests_count());
}

/// The decorated client of the test below: it cancels a response at its
/// chunk "bar".
struct Canceling(Arc<MockHttpClient>);

impl HttpClientInterface for Canceling {
    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response> {
        let client = Arc::new(Shared(Arc::clone(&self.0)));
        let passthru: Passthru = Arc::new(|chunk: Chunk, context: AsyncContext| {
            let chunk = if chunk.get_content()?.as_bytes() == b"bar" {
                context.cancel()
            } else {
                chunk
            };
            let chunks: ChunkIter = Box::new(std::iter::once(Ok(chunk)));
            Ok(Some(chunks))
        });

        Ok(AsyncResponse::new(
            client,
            method,
            url,
            options,
            Some(passthru),
        )?)
    }

    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        php2rs_rustfony_http_client::async_decorator_trait::stream(responses, timeout, "Canceling")
    }

    fn with_options(&self, options: PhpArray) -> Result<Self> {
        Ok(Self(Arc::new(self.0.with_options(options)?)))
    }

    fn reset(&self) {
        self.0.reset();
    }
}

#[test]
fn testResponseCanceledByDecoratedClientIsNotCached() {
    let t = set_up();
    let max_age = || info(200, headers([("Cache-Control", "max-age=300")]));
    let mock_client = Arc::new(mock_client(vec![
        pieces(["foo", "bar"], max_age()),
        pieces(["foo", "bar"], max_age()),
    ]));
    let client = t.client(Canceling(Arc::clone(&mock_client)));

    assert_eq!(
        ("foo".to_owned(), "foo".to_owned()),
        twice(&client, "http://example.com/canceled")
    );
    assert_eq!(2, mock_client.get_requests_count());
}

#[rstest]
#[case::auth_bearer(php_array!["auth_bearer" => "alice"], php_array!["auth_bearer" => "bob"])]
#[case::auth_basic(php_array!["auth_basic" => "alice:secret"], php_array!["auth_basic" => php_array!["bob", "secret"]])]
#[case::authorization_header(with_headers(headers([("Authorization", "Bearer alice")])), with_headers(headers([("Authorization", "Bearer bob")])))]
#[case::cookie_header(with_headers(headers([("Cookie", "session=alice")])), with_headers(headers([("Cookie", "session=bob")])))]
#[case::accept_language_header(with_headers(headers([("Accept-Language", "fr")])), with_headers(headers([("Accept-Language", "de")])))]
#[case::auth_ntlm(php_array!["auth_ntlm" => "alice:secret"], php_array!["auth_ntlm" => php_array!["bob", "secret"]])]
#[case::local_cert(php_array!["local_cert" => "/path/to/alice.pem"], php_array!["local_cert" => "/path/to/bob.pem"])]
#[case::local_pk(php_array!["local_cert" => "/path/to/cert.pem", "local_pk" => "/path/to/alice.key"], php_array!["local_cert" => "/path/to/cert.pem", "local_pk" => "/path/to/bob.key"])]
#[case::proxy(php_array!["proxy" => "http://alice:secret@proxy.example.com:3128"], php_array!["proxy" => "http://bob:secret@proxy.example.com:3128"])]
fn testWithOptionsAffectsCacheKey(#[case] alice_options: PhpArray, #[case] bob_options: PhpArray) {
    let t = set_up();
    let max_age = || with_response_headers(headers([("Cache-Control", "max-age=300")]));
    let client = t.build_private_client(vec![
        response("response for alice", max_age()),
        response("response for bob", max_age()),
        response("response for anonymous", max_age()),
    ]);
    let alice = client.with_options(alice_options).unwrap();
    let bob = client.with_options(bob_options).unwrap();

    let url = "http://example.com/foo-bar";
    assert_eq!("response for alice", content(&get(&alice, url)));
    assert_eq!("response for bob", content(&get(&bob, url)));
    assert_eq!("response for anonymous", content(&get(&client, url)));
    assert_eq!("response for alice", content(&get(&alice, url)));
}

#[rstest]
#[case::auth_bearer(php_array!["auth_bearer" => "foo"])]
#[case::auth_basic(php_array!["auth_basic" => "foo:bar"])]
#[case::authorization_header(with_headers(headers([("Authorization", "Bearer foo")])))]
#[case::auth_ntlm(php_array!["auth_ntlm" => "foo:bar"])]
fn testASharedCacheDoesntStoreAResponseFromRequestWithAuthorizationFromWithOptions(
    #[case] options: PhpArray,
) {
    let t = set_up();
    let client = t
        .build_client(vec![
            response(
                "foo",
                with_response_headers(headers([("Cache-Control", "max-age=300")])),
            ),
            response("bar", PhpArray::new()),
        ])
        .with_options(options)
        .unwrap();

    assert_eq!(
        ("foo".to_owned(), "bar".to_owned()),
        twice(&client, "http://example.com/foo-bar")
    );
}

/// A mock client that logs the options of each request.
fn options_recorder() -> (Log<PhpArray>, MockHttpClient) {
    recorder(
        |_, options| options.clone(),
        |_, _, _| MockResponse::new("", PhpArray::new()),
    )
}

/// The options of the last request have these values.
#[track_caller]
fn assert_last_options(requests: &Log<PhpArray>, expected: &PhpArray) {
    let requests = requests.lock().unwrap();
    let options = requests.last().unwrap();
    for (name, value) in expected.iter() {
        assert_eq!(Some(value), options.get(name), "{name:?}");
    }
}

fn fingerprint() -> PhpArray {
    php_array!["pin-sha256" => php_array!["AAAA"]]
}

const PROXY: &str = "http://proxy.example.com:3128";

#[test]
fn testOptionsFromWithOptionsReachTheDecoratedClient() {
    let t = set_up();
    let (requests, mock_client) = options_recorder();
    let options = php_array![
        "max_redirects" => 0,
        "timeout" => 1.5,
        "proxy" => PROXY,
        "peer_fingerprint" => fingerprint(),
        "json" => php_array!["foo" => "bar"],
    ];
    let client = t.client(mock_client).with_options(options).unwrap();
    content(&request(
        &client,
        "POST",
        "http://example.com/foo-bar",
        PhpArray::new(),
    ));

    assert_last_options(
        &requests,
        &php_array![
            "max_redirects" => 0,
            "timeout" => 1.5,
            "proxy" => PROXY,
            "peer_fingerprint" => fingerprint(),
            "body" => "{\"foo\":\"bar\"}",
        ],
    );
}

#[test]
fn testDefaultOptionsOfTheDecoratedClientApply() {
    let t = set_up();
    let (requests, mock_client) = options_recorder();
    let mock_client = mock_client
        .with_options(php_array![
            "max_redirects" => 0,
            "max_duration" => 2.5,
            "proxy" => PROXY,
            "peer_fingerprint" => fingerprint(),
            "headers" => headers([("Accept", "application/json")]),
        ])
        .unwrap();
    let client = t.client(mock_client);
    let url = "http://example.com/foo-bar";
    let accept = || Some("Accept: application/json".to_owned());
    let last_accept = || sent_header(requests.lock().unwrap().last().unwrap(), "accept");

    content(&get(&client, url));

    assert_last_options(
        &requests,
        &php_array![
            "max_redirects" => 0,
            "max_duration" => 2.5,
            "proxy" => PROXY,
            "peer_fingerprint" => fingerprint(),
        ],
    );
    assert_eq!(accept(), last_accept());

    let options = php_array!["max_redirects" => 3, "body" => "foo"];
    content(&request(&client, "POST", url, options));

    assert_last_options(
        &requests,
        &php_array!["max_redirects" => 3, "proxy" => PROXY],
    );

    let options = with_headers(headers([("Cache-Control", "no-store")]));
    content(&request(&client, "GET", url, options));

    assert_last_options(
        &requests,
        &php_array!["max_redirects" => 0, "proxy" => PROXY],
    );
    assert_eq!(accept(), last_accept());
}

#[test]
fn testOptionsGivenToTheConstructorOverrideTheOnesOfTheDecoratedClient() {
    let t = set_up();
    let (requests, mock_client) = options_recorder();
    let mock_client = mock_client
        .with_options(php_array![
            "max_redirects" => 0,
            "proxy" => PROXY,
            "headers" => headers([("Accept", "application/json")]),
        ])
        .unwrap();
    let client = t.build_with(
        mock_client,
        php_array!["max_redirects" => 5, "headers" => headers([("Accept", "text/plain")])],
        true,
    );
    let last = |name| sent_header(requests.lock().unwrap().last().unwrap(), name);

    content(&get(&client, "http://example.com/foo-bar"));

    assert_last_options(
        &requests,
        &php_array!["max_redirects" => 5, "proxy" => PROXY],
    );
    assert_eq!(Some("Accept: text/plain".to_owned()), last("accept"));

    let client = client
        .with_options(with_headers(headers([("X-Foo", "bar")])))
        .unwrap();
    content(&get(&client, "http://example.com/foo"));

    assert_last_options(&requests, &php_array!["max_redirects" => 5]);
    assert_eq!(Some("Accept: text/plain".to_owned()), last("accept"));
    assert_eq!(Some("X-Foo: bar".to_owned()), last("x-foo"));
}

#[test]
fn testBypassCacheWhenBodyComesFromWithOptions() {
    let t = set_up();
    let client = t
        .build_client(vec![
            response(
                "first response",
                with_response_headers(headers([("Cache-Control", "max-age=300")])),
            ),
            response("second response", PhpArray::new()),
        ])
        .with_options(php_array!["json" => php_array!["foo" => "bar"]])
        .unwrap();

    assert_eq!(
        ("first response".to_owned(), "second response".to_owned()),
        twice(&client, "http://example.com/foo-bar")
    );
}

#[test]
fn testWithOptionsForwardsTheOptionsOfDecoratedClients() {
    let t = set_up();
    let (requests, mock_client) = recorder(
        |_, _| (),
        |number, _, _| MockResponse::new("", code(if 3 > number { 500 } else { 200 })),
    );
    let strategy = GenericRetryStrategy::new(php_array![500], 0, 2.0, 0, 0.1).unwrap();
    let retryable = RetryableHttpClient::new(mock_client, Some(Arc::new(strategy)), 2, None);
    let client = t
        .client(retryable)
        .with_options(php_array![
            "max_retries" => 1,
            "base_uri" => php_array!["http://example.com/", "http://example.org/"],
        ])
        .unwrap();

    assert_eq!(500, status(&get(&client, "http://example.com/foo-bar")));
    assert_eq!(2, requests.lock().unwrap().len());
}

/// `fn ($method, $url) => new MockResponse('fetched from '.$url, $info)`.
fn fetched_from(info: PhpArray) -> ResponseFactory {
    ResponseFactory::callback(move |_, url, _| {
        let body = format!("fetched from {}", String::from_utf8_lossy(url));
        Ok(Returned::from(MockResponse::new(body, info.clone())))
    })
}

#[test]
fn testRelativeUrlsAreForwardedResolvedAgainstTheBaseUri() {
    let t = set_up();
    let mock_client = MockHttpClient::new(
        fetched_from(with_response_headers(headers([(
            "Cache-Control",
            "max-age=300",
        )]))),
        Some("https://a.example.com/"),
    );
    let client = t.build_with(
        mock_client,
        php_array!["base_uri" => "https://b.example.com/api/"],
        true,
    );

    assert_eq!(
        "fetched from https://b.example.com/api/foo",
        content(&get(&client, "foo"))
    );
    let options = php_array!["base_uri" => "https://c.example.com/"];
    assert_eq!(
        "fetched from https://c.example.com/bar",
        content(&request(&client, "GET", "bar", options))
    );
    assert_eq!(
        "fetched from https://a.example.com/foo",
        content(&get(&client, "https://a.example.com/foo"))
    );

    let response = get(&client, "https://b.example.com/api/foo");
    assert_eq!(
        "fetched from https://b.example.com/api/foo",
        content(&response)
    );
    assert_eq!(
        s("https://b.example.com/api/foo"),
        response.get_info(Some("url"))
    );
}

#[test]
fn testRelativeUrlsArentResolvedAgainstABaseUriReplacedByBaseUrisForRetries() {
    let t = set_up();
    let mock_client = MockHttpClient::with_factory(fetched_from(PhpArray::new()));
    let client = CachingHttpClient::new(
        RetryableHttpClient::new(mock_client, None, 3, None),
        Arc::clone(&t.cache_adapter),
        php_array!["base_uri" => "https://a.example.com/"],
        true,
        Some(86400),
    )
    .unwrap()
    .with_options(php_array![
        "base_uri" => php_array!["https://b.example.com/", "https://c.example.com/"],
    ])
    .unwrap();

    assert_eq!(
        "fetched from https://b.example.com/foo",
        content(&get(&client, "https://b.example.com/foo"))
    );

    let e = client
        .request("GET", b"foo", PhpArray::new())
        .err()
        .unwrap();
    assert!(e.is_a("Symfony\\Component\\HttpClient\\Exception\\InvalidArgumentException"));
}

#[test]
fn testWithOptionsKeepsTheQueryOfPreviousCalls() {
    let t = set_up();
    let client = t
        .build_client(vec![response("", PhpArray::new())])
        .with_options(php_array![
            "base_uri" => "http://example.com/",
            "query" => php_array!["a" => "a", "b" => "b"],
        ])
        .unwrap()
        .with_options(php_array!["query" => php_array!["b" => "c"]])
        .unwrap()
        .with_options(php_array!["timeout" => 5])
        .unwrap();

    assert_eq!(
        s("http://example.com/foo?b=c&a=a"),
        get(&client, "foo").get_info(Some("url"))
    );
}

#[rstest]
#[case::auth_basic(php_array!["auth_basic" => "foo:bar"], php_array!["auth_basic" => Value::Null])]
#[case::auth_bearer(php_array!["auth_bearer" => "foo"], php_array!["auth_bearer" => Value::Null])]
#[case::authorization_header(with_headers(headers([("Authorization", "Bearer foo")])), with_headers(header_values("Authorization", &[])))]
#[case::cookie_header(with_headers(headers([("Cookie", "a=b")])), with_headers(header_values("Cookie", &[])))]
fn testClearedCredentialsAreNotAddedBackByTheDecoratedClient(
    #[case] default_options: PhpArray,
    #[case] mut options: PhpArray,
) {
    let t = set_up();
    let (requests, mock_client) = recorder(
        |_, options| {
            [
                sent_header(options, "authorization"),
                sent_header(options, "cookie"),
            ]
        },
        |_, _, _| MockResponse::new("", PhpArray::new()),
    );
    let client = t.client(mock_client.with_options(default_options).unwrap());

    let url = "http://example.com/foo-bar";
    content(&request(&client, "GET", url, options.clone()));
    options.insert("extra", Value::Array(php_array!["no_cache" => true]));
    content(&request(&client, "GET", url, options));

    assert_eq!(vec![[None, None], [None, None]], *requests.lock().unwrap());
}

/// The validators of `provideRevalidationValidators()`'s "request
/// validators".
fn request_validators() -> PhpArray {
    with_headers(headers([("If-None-Match", "\"abc\"")]))
}

#[rstest]
#[case::cache_validators(PhpArray::new(), 200)]
#[case::request_validators(request_validators(), 304)]
fn testConditional304ExtendsTheLifetimeOfCachedChunks(
    #[case] options: PhpArray,
    #[case] expected: i64,
) {
    let t = set_up();
    let mock_client = mock_client(vec![
        pieces(
            ["first ", "second"],
            with_response_headers(headers([
                ("ETag", "\"abc\""),
                ("Cache-Control", "max-age=1"),
            ])),
        ),
        response(
            "",
            info(
                304,
                headers([("ETag", "\"abc\""), ("Cache-Control", "max-age=60")]),
            ),
        ),
    ]);
    let client = caching(mock_client, &t.cache_adapter, 3);

    assert_eq!("first second", content(&get(&client, RESOURCE)));

    sleep(2);
    assert_eq!(
        expected,
        status(&request(&client, "GET", RESOURCE, options))
    );

    sleep(2);
    assert_eq!("first second", content(&get(&client, RESOURCE)));
}

#[rstest]
#[case::cache_validators(PhpArray::new(), 200)]
#[case::request_validators(request_validators(), 304)]
fn testConditional304ExtendsTheLifetimeOfVaryFields(
    #[case] options: PhpArray,
    #[case] expected: i64,
) {
    let t = set_up();
    let mock_client = mock_client(vec![
        response(
            "body",
            with_response_headers(headers([
                ("ETag", "\"abc\""),
                ("Cache-Control", "max-age=1"),
                ("Vary", "Foo"),
            ])),
        ),
        response(
            "",
            info(
                304,
                headers([("ETag", "\"abc\""), ("Cache-Control", "max-age=60")]),
            ),
        ),
        response("should not be requested", PhpArray::new()),
    ]);
    let client = caching(mock_client, &t.cache_adapter, 3);

    assert_eq!("body", content(&get(&client, RESOURCE)));

    sleep(2);
    assert_eq!(
        expected,
        status(&request(&client, "GET", RESOURCE, options))
    );

    sleep(2);
    assert_eq!("body", content(&get(&client, RESOURCE)));
}

#[test]
fn testConditional304DoesNotExtendTheLifetimeOfCachedChunksOfAnUncacheableResponse() {
    let _t = set_up();
    let (items, cache) = items();
    let mock_client = mock_client(vec![
        response(
            "body",
            with_response_headers(headers([
                ("ETag", "\"abc\""),
                ("Cache-Control", "max-age=1"),
            ])),
        ),
        response(
            "",
            info(
                304,
                headers([("ETag", "\"abc\""), ("Cache-Control", "no-store")]),
            ),
        ),
    ]);
    let client = caching(mock_client, &cache, 3);

    assert_eq!("body", content(&get(&client, RESOURCE)));
    let chunk_key = cached_chunk_keys(&items, "body").remove(0);

    sleep(2);
    assert_eq!(
        304,
        status(&request(&client, "GET", RESOURCE, request_validators()))
    );

    sleep(2);
    assert!(!items.has_item(&chunk_key).unwrap());
}

#[rstest]
#[case::cache_validators(PhpArray::new(), 200)]
#[case::request_validators(request_validators(), 304)]
fn testConditional304KeepsTheTagsOfCachedChunks(#[case] options: PhpArray, #[case] expected: i64) {
    let _t = set_up();
    let (items, cache) = items();
    let mock_client = mock_client(vec![
        response(
            "body",
            with_response_headers(headers([
                ("ETag", "\"abc\""),
                ("Cache-Control", "max-age=0"),
            ])),
        ),
        response(
            "",
            info(
                304,
                headers([("ETag", "\"abc\""), ("Cache-Control", "max-age=60")]),
            ),
        ),
        response("created", code(201)),
    ]);
    let client = caching(mock_client, &cache, 86400);

    assert_eq!("body", content(&get(&client, RESOURCE)));
    let chunk_key = cached_chunk_keys(&items, "body").remove(0);
    assert_eq!(
        expected,
        status(&request(&client, "GET", RESOURCE, options))
    );
    let options = php_array!["body" => "data"];
    assert_eq!(201, status(&request(&client, "POST", RESOURCE, options)));

    assert!(!cache.has_item(&chunk_key).unwrap());
}

#[test]
fn testResponseWithManyHeadersAndChunks() {
    let cache = Arc::new(TagAwareAdapter::new(
        Arc::new(ArrayAdapter::new()),
        None,
        None,
    ));
    let mock_client = mock_client(vec![FactoryItem::from(MockResponse::new(
        MockBody::pieces(vec!["x"; 1000]),
        with_response_headers(PhpArray::list(vec![s("X-Foo: bar"); 10000])),
    ))]);
    let client = caching(mock_client, &cache, 86400);

    let start = Instant::now();
    assert_eq!(
        "x".repeat(1000),
        content(&get(&client, "http://example.com/"))
    );
    // Upstream allows 1 second; this is a debug build.
    assert!(start.elapsed() < Duration::from_secs(10));
}

/// `['extra' => ['cache_policy' => $hook]]`.
fn cache_policy(hook: impl Into<Value>) -> PhpArray {
    php_array!["extra" => php_array!["cache_policy" => hook.into()]]
}

/// The contents of `http://example.com/p` with these options.
fn get_p(client: &Client, options: &PhpArray) -> String {
    let url = "http://example.com/p";
    content(&request(client, "GET", url, options.clone()))
}

fn invalidate(t: &Test, tag: &str) {
    assert!(t.cache_adapter.invalidate_tags(&[tag.as_bytes()]).unwrap());
}

#[test]
fn testTagsAllowTargetedInvalidation() {
    let t = set_up();
    let client = t.build_client(vec![cacheable("body"), response("miss", PhpArray::new())]);
    let options = cache_policy(CachePolicy::hook(|cache, _, _| {
        cache.tag(php_array!["product-1", "catalog"]).map(|_| ())
    }));

    assert_eq!("body", get_p(&client, &options));
    assert_eq!("body", get_p(&client, &options));

    invalidate(&t, "catalog");

    assert_eq!("miss", get_p(&client, &options));
}

#[test]
fn testTagsCanBeDerivedFromTheHeaders() {
    let t = set_up();
    let client = t.build_client(vec![
        response(
            "body",
            with_response_headers(headers([
                ("Cache-Control", "max-age=300"),
                ("X-Entity", "order-7"),
            ])),
        ),
        response("miss", PhpArray::new()),
    ]);
    let options = cache_policy(CachePolicy::hook(|cache, _, headers| {
        let entities = headers.get(&Key::from("x-entity")).cloned();
        cache
            .tag(entities.unwrap_or_else(|| PhpArray::new().into()))
            .map(|_| ())
    }));

    assert_eq!("body", get_p(&client, &options));

    invalidate(&t, "order-7");

    assert_eq!("miss", get_p(&client, &options));
}

/// A hook that gives the policy this resolver of tags.
fn tag_from_body(resolver: impl Fn(&[u8]) -> PhpArray + Send + Sync + Clone + 'static) -> PhpArray {
    cache_policy(CachePolicy::hook(move |cache, _, _| {
        let resolver = resolver.clone();
        cache.tag_from_body(Callback::object(move |arguments| {
            let body = arguments[0].as_string().unwrap();
            Ok(resolver(body.as_bytes()).into())
        }));
        Ok(())
    }))
}

#[test]
fn testTagsCanBeDerivedFromTheBody() {
    let t = set_up();
    let client = t.build_client(vec![
        cacheable("{\"id\":9}"),
        response("miss", PhpArray::new()),
    ]);
    let options =
        tag_from_body(|body| {
            match php2rs_compatibility_tools::value::json::decode_assoc(body, 512, false) {
                Ok(Value::Array(data)) => {
                    let id = data.get(&Key::from("id")).unwrap().to_php_string().unwrap();
                    php_array![format!("item-{id}")]
                }
                _ => PhpArray::new(),
            }
        });

    assert_eq!("{\"id\":9}", get_p(&client, &options));

    invalidate(&t, "item-9");

    assert_eq!("miss", get_p(&client, &options));
}

#[test]
fn testNumberOfCacheItemsDoesNotDependOnHowTheBodyIsChunkedWhenTaggingFromTheBody() {
    let _t = set_up();
    let items = ArrayAdapter::with_options(0, false, 0.0, 0, None).unwrap();
    let cache = Arc::new(TagAwareAdapter::new(
        Arc::new(items.clone()),
        Some(Arc::new(ArrayAdapter::new())),
        None,
    ));
    let body = "-".repeat(20000);
    let mock_client = mock_client(vec![
        cacheable(&body),
        FactoryItem::from(MockResponse::new(
            MockBody::pieces(vec!["-"; 20000]),
            with_response_headers(headers([("Cache-Control", "max-age=300")])),
        )),
        response("miss", PhpArray::new()),
    ]);
    let client = caching(mock_client, &cache, 86400);
    let options = tag_from_body(|body| php_array![format!("length-{}", body.len())]);
    let get = |path: &str| {
        let url = format!("http://example.com/{path}");
        content(&request(&client, "GET", &url, options.clone()))
    };

    assert_eq!(body, get("one-chunk"));
    let items_count = items.get_values(true).len();

    assert_eq!(body, get("one-byte-chunks"));
    assert_eq!(2 * items_count, items.get_values(true).len());
    assert_eq!(body, get("one-byte-chunks"));

    assert!(cache.invalidate_tags(&[b"length-20000"]).unwrap());

    assert_eq!("miss", get("one-byte-chunks"));
}

/// The anonymous logger, which keeps the messages with their
/// placeholders.
#[derive(Default)]
struct Records(Mutex<Vec<(LogLevel, String)>>);

impl LoggerInterface for Records {
    fn log(&self, level: LogLevel, message: &str, _context: Context) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((level, message.to_owned()));
    }
}

#[test]
fn testTagsFromTheBodyAreDroppedAndLoggedWhenBufferingIsOff() {
    let t = set_up();
    let logger = Arc::new(Records::default());
    let mut client = t.build_client(vec![cacheable("{\"id\":9}")]);
    client.set_logger(Arc::clone(&logger) as Arc<dyn LoggerInterface>);

    let mut options = tag_from_body(|_| php_array!["item-9"]);
    options.insert("buffer", Value::Bool(false));
    let response = request(&client, "GET", "http://example.com/p", options);
    collect(&client, vec![response]);

    let expected = (
        LogLevel::Warning,
        "Ignoring the tags of \"tagFromBody()\" for \"{method} {url}\": the \"extra.cache_policy\" option needs the \"buffer\" option to be true to read the response body.".to_owned(),
    );
    let records = logger.0.lock().unwrap();
    assert!(records.contains(&expected), "{records:?}");
}

/// `static fn (CachePolicy $cache) => $cache->expiresAfter(3600)`.
fn expires_after_an_hour() -> PhpArray {
    cache_policy(CachePolicy::hook(|cache, _, _| {
        cache.expires_after(Some(3600)).map(|_| ())
    }))
}

/// A client whose first response has this `Cache-Control`.
fn body_then_miss(t: &Test, cache_control: &str) -> Client {
    let headers = headers([("Cache-Control", cache_control)]);
    t.build_client(vec![
        response("body", with_response_headers(headers)),
        response("miss", PhpArray::new()),
    ])
}

#[rstest]
#[case("no-store")]
#[case("no-cache")]
#[case("no-cache, private")]
fn testExpiresAfterCachesAResponseThatSaysNotTo(#[case] cache_control: &str) {
    let t = set_up();
    let client = body_then_miss(&t, cache_control);
    let options = expires_after_an_hour();

    assert_eq!("body", get_p(&client, &options));
    assert_eq!(
        "body",
        get_p(&client, &options),
        "the forced TTL wins over the cache directives of the response"
    );
}

#[test]
fn testWithoutTheHookANoStoreResponseIsNotCached() {
    let t = set_up();
    let client = body_then_miss(&t, "no-store");

    assert_eq!("body", get_p(&client, &PhpArray::new()));
    assert_eq!("miss", get_p(&client, &PhpArray::new()));
}

#[test]
fn testExpiresAfterReplacesTheFreshnessOfTheHeaders() {
    let t = set_up();
    let client = body_then_miss(&t, "max-age=0");
    let options = expires_after_an_hour();

    assert_eq!("body", get_p(&client, &options));
    assert_eq!(
        "body",
        get_p(&client, &options),
        "max-age=0 would have revalidated, the forced TTL keeps it fresh"
    );
}

#[test]
fn testTheHookMustBeCallable() {
    let t = set_up();
    let client = t.build_client(vec![response("body", PhpArray::new())]);

    let e = expect_exception(
        client.request("GET", b"http://example.com/p", cache_policy("nope")),
        "Symfony\\Component\\HttpClient\\Exception\\InvalidArgumentException",
    );
    assert_eq!(
        "The \"extra.cache_policy\" option must be a callable, \"string\" given.",
        e.message().to_string()
    );
}

#[test]
fn testResetForwardsTheShutdownFlagToShutdownAwareClientsOnly() {
    let t = set_up();
    client_forwards_the_shutdown_flag(|inner| t.client(inner));
}

#[test]
fn testExpiresAfterKeepsARevalidatedResponseThatIsNotCacheable() {
    let t = set_up();
    let headers = || headers([("ETag", "\"v1\""), ("Cache-Control", "private")]);
    let client = t.build_client(vec![
        response("body", with_response_headers(headers())),
        response("", info(304, headers())),
        response("miss", PhpArray::new()),
    ]);
    let ttls = Arc::new(Mutex::new(vec![3600, 0]));
    let left = Arc::clone(&ttls);
    let options = cache_policy(CachePolicy::hook(move |cache, _, _| {
        let ttl = left.lock().unwrap().pop();
        cache.expires_after(ttl).map(|_| ())
    }));

    assert_eq!("body", get_p(&client, &options));
    assert_eq!("body", get_p(&client, &options));
    assert!(
        ttls.lock().unwrap().is_empty(),
        "the second request revalidated the response"
    );
    assert_eq!("body", get_p(&client, &options));
}

/// `pre_connect` needs the IP of the host, so the URL has one here in place
/// of `example.com`.
#[test]
fn testRedirectsFollowedWithPreConnectAreCachedSeparately() {
    let t = set_up();
    let (_, mock_client) = recorder(
        |_, _| (),
        |_, _, options| {
            let extra = |name: &str| match options.get(&Key::from("extra")) {
                Some(Value::Array(extra)) => extra.get(&Key::from(name)).cloned(),
                _ => None,
            };
            let max_age = ("Cache-Control", "max-age=300");
            if extra("pre_connect").is_some_and(|callback| !callback.is_null())
                && extra("pre_connect_max_redirects").is_some_and(|max| max.is_truthy())
            {
                MockResponse::new("checked", with_response_headers(headers([max_age])))
            } else if options
                .get(&Key::from("max_redirects"))
                .is_none_or(Value::is_truthy)
            {
                MockResponse::new("final", with_response_headers(headers([max_age])))
            } else {
                let headers = headers([("Location", "/final"), max_age]);
                MockResponse::new("moved", info(301, headers))
            }
        },
    );
    let client = t.client(mock_client);
    let pre_connect = closure(|_| Ok(Value::Null));
    let pre_connect = php_array![
        "max_redirects" => 0,
        "extra" => php_array!["pre_connect" => pre_connect, "pre_connect_max_redirects" => 20],
    ];

    let url = "http://104.26.14.6/moved";
    for state in ["stored", "cached"] {
        let response = request(&client, "GET", url, php_array!["max_redirects" => 0]);
        assert_eq!("moved", content_unchecked(&response), "{state}");
        assert_eq!("final", content(&get(&client, url)), "{state}");
        let response = request(&client, "GET", url, pre_connect.clone());
        assert_eq!("checked", content(&response), "{state}");
    }
}
