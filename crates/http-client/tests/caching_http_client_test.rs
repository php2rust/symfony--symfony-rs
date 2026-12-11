//! Port of Symfony\Component\HttpClient\Tests\CachingHttpClientTest.php.
//!
//! The class is in the `time-sensitive` group, and `setUp()` registers
//! `TagAwareAdapter` with phpunit-bridge's `ClockMock`: here every test
//! runs under php-value's mocked clock ([`set_up`]), which the client,
//! the cache and the mock responses read. `$this->cacheAdapter` is a
//! `TagAwareAdapter` over an `ArrayAdapter`.
//!
//! Upstream: symfony/http-client Tests/CachingHttpClientTest.php

use std::sync::Arc;

use php_value::clock::{MockClock, mock, sleep, time};
use php_value::{Key, PhpArray, Value};
use symfony_cache::{ArrayAdapter, TagAwareAdapter};
use symfony_http_client::response::AsyncResponse;
use symfony_http_client::{
    CachingHttpClient, FactoryItem, HttpClientInterface, MockBody, MockHttpClient, MockResponse,
    NativeHttpClient, Response, ResponseFactory, ResponseStream, Result, Returned,
    TraceableHttpClient,
};

use crate::php::{assoc, s};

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
        php_value::datetime::gmdate("D, d M Y H:i:s", timestamp)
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
fn testInvalidExpiresDoesNotProvideExplicitFreshness() {
    let t = set_up();
    let mock_client = mock_client(vec![
        response(
            "invalid expires",
            info(302, headers([("Expires", "not-a-date")])),
        ),
        response("fresh redirect", code(302)),
    ]);

    let client = t.client(mock_client);

    let [first, second] = statuses_and_bodies(&client, "http://example.com/invalid-expires");
    assert_eq!((302, "invalid expires".to_owned()), first);
    assert_eq!((302, "fresh redirect".to_owned()), second);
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
    let age = php_value::ops::to_int(&s(&header_list(&response, "age")[0]));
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
    let last_modified = php_value::datetime::gmdate("D, d M Y H:i:s T", time() - 3600); // 1 hour ago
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
