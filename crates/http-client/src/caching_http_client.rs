//! Port of Symfony\Component\HttpClient\CachingHttpClient.php: a decorator
//! that caches responses as RFC 9111 allows, in a tag-aware cache.
//!
//! A cached response is stored as upstream stores it: a metadata array
//! (`status_code`, `headers`, `initial_age`, `stored_at`, `expires_at`,
//! `next_chunk`, `cache_tags`) and a chain of chunk arrays (`content`, `next_chunk`),
//! tagged with the URL's hash, the metadata key and the attempt's key.
//!
//! PHP's `request()` gives `new AsyncResponse($this, ...)` with
//! `$isInnerRequest` set, so the response's requests go to the decorated
//! client and its `stream()` calls come back to this class, which streams
//! `MockResponse`s (the cached ones), `AsyncResponse`s and the decorated
//! client's responses apart. Here that client is a [`Streamer`], shared by
//! the responses of one `CachingHttpClient`. The passthru keeps the
//! attempt tag and chunk keys of PHP's `static` variables, and the
//! metadata key it captures by reference, in one state per request.
//! Times come from php-value's clock (`time()`, which phpunit-bridge's
//! `ClockMock` mocks in upstream's tests).
//!
//! Upstream: symfony/http-client CachingHttpClient.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::clock::time;
use php2rs_compatibility_tools::value::numeric::int_cast;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, base64, ops, php_array};
use psr_cache::{CacheItemInterface, Throwable};
use psr_log::LoggerInterface;
use sha2::{Digest, Sha256};
use symfony_cache_contracts::{ItemInterface, TagAwareCacheInterface};

use crate::cache_policy::{CachePolicy, merge_cache_tags, resolve_cache_tags_from_body};
use crate::caching::Freshness;
use crate::callback;
use crate::chunk::ErrorChunk;
use crate::contracts::{Chunk, HttpClientInterface, Response, ResponseStream};
use crate::exception::{Exception, Kind, Result};
use crate::http_client_trait::{
    HttpClientTrait, flatten, merge_default_query, normalize_headers, pre_connect_max_redirects,
    pre_connect_option, query_of,
};
use crate::internal::generator::{Co, Generator};
use crate::internal::http_date_trait::parse_http_date;
use crate::response::async_response::AsyncResponse;
use crate::response::mock_response::{MockBody, MockResponse};
use crate::response::{AsyncContext, ChunkIter, Passthru, transport};

const CLASS: &str = "Symfony\\Component\\HttpClient\\CachingHttpClient";

const DEFAULT_CACHEABLE_STATUS_CODES: [i64; 11] =
    [200, 203, 204, 300, 301, 308, 404, 405, 410, 414, 501];
const CACHEABLE_METHODS: [&str; 3] = ["GET", "HEAD", "QUERY"];
const SAFE_METHODS: [&str; 5] = ["GET", "HEAD", "OPTIONS", "TRACE", "QUERY"];
const RESPONSE_INFLUENCING_HEADERS: [&str; 9] = [
    "accept",
    "accept-charset",
    "accept-encoding",
    "accept-language",
    "authorization",
    "cookie",
    "expect",
    "host",
    "user-agent",
];
/// Options that contain credentials.
const CREDENTIAL_OPTIONS: [&str; 4] = ["auth_ntlm", "local_cert", "local_pk", "proxy"];
const EXCLUDED_HEADERS: [&str; 9] = [
    "connection",
    "keep-alive",
    "proxy-authenticate",
    "proxy-authentication-info",
    "proxy-authorization",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
];
const MAX_HEURISTIC_FRESHNESS_TTL: i64 = 86400;
const HEURISTIC_FRESHNESS_FRACTION: f64 = 0.1;
/// `self::$CHUNK_SIZE`: the bytes of a body that one cache item holds.
const CHUNK_SIZE: usize = 16372;

/// A directive of a parsed `Cache-Control` header: a name alone (`true`
/// in PHP) or with a value.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Directive {
    Flag,
    Value(Vec<u8>),
}

/// `parseCacheControlHeader()`'s array: the directives by name, in order.
#[derive(Debug, Default)]
struct CacheControl(Vec<(Vec<u8>, Directive)>);

impl CacheControl {
    fn get(&self, name: &[u8]) -> Option<&Directive> {
        self.0.iter().find(|(n, _)| n == name).map(|(_, d)| d)
    }

    fn contains_key(&self, name: &[u8]) -> bool {
        self.get(name).is_some()
    }

    fn insert(&mut self, name: Vec<u8>, directive: Directive) {
        match self.0.iter_mut().find(|(n, _)| *n == name) {
            Some((_, d)) => *d = directive,
            None => self.0.push((name, directive)),
        }
    }
}

/// A cache callback: `callable(ItemInterface $item, bool &$save)`.
type ItemCallback<'a, I> =
    dyn FnMut(&mut I, &mut bool) -> std::result::Result<Value, Throwable> + 'a;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A cache error as the component's exception: the exception itself when
/// it is one (a callback threw it through the cache), else its message.
fn from_cache(error: &Throwable) -> Exception {
    let error: &(dyn std::error::Error + 'static) = &**error;
    match error.downcast_ref::<Exception>() {
        Some(e) => e.clone(),
        None => Exception::other("Psr\\Cache\\CacheException", error.to_string()),
    }
}

/// The component's exception thrown through a cache callback.
fn to_cache(error: Exception) -> Throwable {
    Throwable::from(Box::new(error) as Box<dyn std::error::Error + Send + Sync>)
}

fn bytes(value: impl Into<Vec<u8>>) -> Value {
    Value::String(PhpString::from(value.into()))
}

/// `(string) $value`.
fn string_bytes(value: &Value) -> Vec<u8> {
    value
        .to_php_string()
        .map_or_else(Vec::new, |s| s.as_bytes().to_vec())
}

/// `$array[$name] ?? null`.
fn get<'a>(array: &'a PhpArray, name: &str) -> Option<&'a Value> {
    array.get(&Key::from(name)).filter(|v| !v.is_null())
}

/// `$array[$name]` as an array (`[]` when missing).
fn array(array: &PhpArray, name: &str) -> PhpArray {
    match get(array, name) {
        Some(Value::Array(values)) => values.clone(),
        _ => PhpArray::new(),
    }
}

/// `$headers[$name] ?? []`: the lines of a header, as strings.
fn lines(headers: &PhpArray, name: &str) -> Vec<Vec<u8>> {
    match get(headers, name) {
        Some(Value::Array(values)) => values.values().map(string_bytes).collect(),
        Some(other) => vec![string_bytes(other)],
        None => Vec::new(),
    }
}

/// `isset($array[$name])`.
fn isset(array: &PhpArray, name: &str) -> bool {
    get(array, name).is_some()
}

/// `$array[$name]` as an int (`null` is `None`).
fn int_of(array: &PhpArray, name: &str) -> Option<i64> {
    get(array, name).map(int_cast)
}

/// PHP's `trim()` of whitespace and NUL.
fn trim(text: &[u8]) -> &[u8] {
    let ws = |b: &u8| b" \t\n\r\0\x0B".contains(b);
    let start = text.iter().position(|b| !ws(b)).unwrap_or(text.len());
    let end = text.iter().rposition(|b| !ws(b)).map_or(start, |i| i + 1);
    &text[start..end]
}

/// `substr($text, $start)`.
fn substr(text: &[u8], start: usize) -> &[u8] {
    text.get(start..).unwrap_or_default()
}

/// `self::hash($toHash)`: the URL-safe base64 of the SHA-256 digest, with
/// `/` as `_`.
fn hash(to_hash: &[u8]) -> Vec<u8> {
    let digest = Sha256::digest(to_hash);
    base64::encode(digest.as_slice())
        .as_bytes()
        .iter()
        .map(|&b| if b == b'/' { b'_' } else { b })
        .collect()
}

/// `self::generateChunkKey()`.
fn generate_chunk_key() -> Result<Vec<u8>> {
    let mut random = [0u8; 6];
    getrandom::fill(&mut random)
        .map_err(|e| Exception::other("Random\\RandomException", e.to_string()))?;
    Ok(base64::encode(&random)
        .as_bytes()
        .iter()
        .map(|&b| if b == b'/' { b'_' } else { b })
        .collect())
}

/// `self::getMetadataKey($requestHash, $normalizedHeaders, $varyFields)`.
fn get_metadata_key(request_hash: &[u8], headers: &PhpArray, vary_fields: &[Vec<u8>]) -> Vec<u8> {
    let variant_key = hash(&build_variant_key(headers, vary_fields));
    [b"metadata_", request_hash, b"_", &variant_key[..]].concat()
}

/// `self::buildVariantKey($normalizedHeaders, $varyFields)`.
fn build_variant_key(headers: &PhpArray, vary_fields: &[Vec<u8>]) -> Vec<u8> {
    let mut parts = PhpArray::new();
    for field in vary_fields {
        let lower = field.to_ascii_lowercase();
        let name = String::from_utf8_lossy(&lower).into_owned();
        let mut part = lower.clone();
        part.push(b'=');
        if isset(headers, &name) {
            let encoded: Vec<Vec<u8>> = lines(headers, &name)
                .iter()
                .map(|line| php2rs_compatibility_tools::value::url::rawurlencode(line))
                .collect();
            part.extend_from_slice(&encoded.join(&b","[..]));
        }
        parts.insert(Key::from_bytes(&lower), bytes(part));
    }
    parts.ksort();
    let parts: Vec<Vec<u8>> = parts.values().map(string_bytes).collect();
    parts.join(&b"&"[..])
}

/// `self::parseCacheControlHeader($header)`.
fn parse_cache_control_header(header: &[Vec<u8>]) -> CacheControl {
    let mut parsed = CacheControl::default();
    for line in header {
        for directive in line.split(|&b| b == b',') {
            let (name, value) = match directive.iter().position(|&b| b == b'=') {
                Some(at) => (
                    trim(&directive[..at]).to_ascii_lowercase(),
                    Directive::Value(unquote_cache_control_value(trim(&directive[at + 1..]))),
                ),
                None => (trim(directive).to_ascii_lowercase(), Directive::Flag),
            };

            if name.is_empty() {
                continue;
            }

            if parsed.contains_key(&name) {
                // Duplicate directive values are ambiguous; make value-based checks fail closed.
                parsed.insert(name, Directive::Value(Vec::new()));

                continue;
            }

            parsed.insert(name, value);
        }
    }

    parsed
}

/// `self::unquoteCacheControlValue($value)`.
fn unquote_cache_control_value(value: &[u8]) -> Vec<u8> {
    if 2 <= value.len() && value[0] == b'"' && value[value.len() - 1] == b'"' {
        return value[1..value.len() - 1].to_vec();
    }

    value.to_vec()
}

/// `self::parseDeltaSeconds($value)`: digits only, as PHP's `(int)` reads
/// them (saturating at `PHP_INT_MAX`).
fn parse_delta_seconds(value: Option<&Directive>) -> Option<i64> {
    let Some(Directive::Value(value)) = value else {
        return None;
    };
    if value.is_empty() || !value.iter().all(u8::is_ascii_digit) {
        return None;
    }

    Some(value.iter().fold(0_i64, |n, &d| {
        n.saturating_mul(10).saturating_add(i64::from(d - b'0'))
    }))
}

fn has(cache_control: &CacheControl, name: &str) -> bool {
    cache_control.contains_key(name.as_bytes())
}

fn directive<'a>(cache_control: &'a CacheControl, name: &str) -> Option<&'a Directive> {
    cache_control.get(name.as_bytes())
}

/// `self::getExcludedHeaders($headers)`.
fn get_excluded_headers(headers: &PhpArray) -> Vec<Vec<u8>> {
    let mut excluded: Vec<Vec<u8>> = EXCLUDED_HEADERS
        .iter()
        .map(|h| h.as_bytes().to_vec())
        .collect();

    for connection_header in lines(headers, "connection") {
        for header_name in connection_header.split(|&b| b == b',') {
            let header_name = trim(header_name).to_ascii_lowercase();

            if !header_name.is_empty() && !excluded.contains(&header_name) {
                excluded.push(header_name);
            }
        }
    }

    excluded
}

/// `self::filterStorableHeaders($headers, $excludedHeaders)`.
fn filter_storable_headers(headers: &PhpArray, excluded: Option<&[Vec<u8>]>) -> PhpArray {
    let computed;
    let excluded = if let Some(excluded) = excluded {
        excluded
    } else {
        computed = get_excluded_headers(headers);
        &computed
    };

    headers
        .iter()
        .filter(|(name, _)| !excluded.contains(&key_bytes(name)))
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect()
}

fn key_bytes(key: &Key) -> Vec<u8> {
    match key {
        Key::Int(i) => i.to_string().into_bytes(),
        Key::Str(s) => s.as_bytes().to_vec(),
    }
}

/// `self::stripWeakPrefix($etag)`.
fn strip_weak_prefix(etag: &[u8]) -> &[u8] {
    etag.strip_prefix(b"W/").unwrap_or(etag)
}

/// `self::isWeakEtag($etag)`.
fn is_weak_etag(etag: &[u8]) -> bool {
    etag.starts_with(b"W/")
}

/// `self::notModifiedResponseMatchesCachedResponse($headers, $cachedData)`.
fn not_modified_response_matches_cached_response(
    headers: &PhpArray,
    cached_data: &PhpArray,
) -> bool {
    let cached_headers = array(cached_data, "headers");
    if isset(headers, "etag") {
        let etags = lines(headers, "etag");
        let cached_etags = lines(&cached_headers, "etag");

        for etag in &etags {
            if !is_weak_etag(etag) {
                for cached_etag in &cached_etags {
                    if !is_weak_etag(cached_etag) && etag == cached_etag {
                        return true;
                    }
                }

                return false;
            }
        }

        for etag in &etags {
            for cached_etag in &cached_etags {
                if strip_weak_prefix(etag) == strip_weak_prefix(cached_etag) {
                    return true;
                }
            }
        }

        return false;
    }

    if let Some(last_modified) = lines(headers, "last-modified").first() {
        return lines(&cached_headers, "last-modified").contains(last_modified);
    }

    !isset(&cached_headers, "etag") && !isset(&cached_headers, "last-modified")
}

/// `self::clientValidatorMatchesCachedResponse($requestHeaders,
/// $cachedData)`.
fn client_validator_matches_cached_response(
    request_headers: &PhpArray,
    cached_data: &PhpArray,
) -> bool {
    let cached_headers = array(cached_data, "headers");
    if isset(request_headers, "if-none-match") {
        let cached_etags = lines(&cached_headers, "etag");

        for if_none_match in lines(request_headers, "if-none-match") {
            let if_none_match = substr(&if_none_match, 15);

            for etag in if_none_match.split(|&b| b == b',') {
                let etag = trim(etag);

                if etag == b"*" && !cached_etags.is_empty() {
                    return true;
                }

                for cached_etag in &cached_etags {
                    if strip_weak_prefix(etag) == strip_weak_prefix(cached_etag) {
                        return true;
                    }
                }
            }
        }

        return false;
    }

    let cached_last_modified = lines(&cached_headers, "last-modified");
    let Some(last_modified) = cached_last_modified
        .first()
        .filter(|_| isset(request_headers, "if-modified-since"))
        .and_then(|date| parse_http_date(date))
    else {
        return false;
    };

    lines(request_headers, "if-modified-since")
        .iter()
        .find_map(|if_modified_since| parse_http_date(substr(if_modified_since, 19)))
        .is_some_and(|modified_since| last_modified <= modified_since)
}

/// `self::parseRequestCacheControlHeader($header)`.
fn parse_request_cache_control_header(header: &[Vec<u8>]) -> CacheControl {
    // Strip the "Cache-Control: " prefix added by normalizeHeaders(); response headers contain values only.
    let lines: Vec<Vec<u8>> = header
        .iter()
        .map(|line| substr(line, 15).to_vec())
        .collect();

    parse_cache_control_header(&lines)
}

/// `self::getCurrentAge($headers)`.
fn get_current_age(headers: &PhpArray) -> i64 {
    match get(headers, "age") {
        Some(Value::Array(values)) => values.values().next().map_or(0, int_cast),
        _ => 0,
    }
}

/// `self::getDateHeaderTimestamp($headers)`.
fn get_date_header_timestamp(headers: &PhpArray) -> Option<i64> {
    lines(headers, "date")
        .iter()
        .find_map(|date| parse_http_date(date))
}

/// `self::getCorrectedInitialAge($headers, $requestTime, $responseTime)`.
fn get_corrected_initial_age(headers: &PhpArray, request_time: i64, response_time: i64) -> i64 {
    let age_value = get_current_age(headers);
    let date_value = get_date_header_timestamp(headers);
    let apparent_age = date_value.map_or(0, |date| 0.max(response_time - date));
    let response_delay = 0.max(response_time - request_time);
    let corrected_age_value = age_value.saturating_add(response_delay);

    apparent_age.max(corrected_age_value)
}

/// `self::calculateExpiresAt($maxAge)`.
fn calculate_expires_at(max_age: Option<i64>) -> Value {
    max_age.map_or(Value::Null, |max_age| {
        Value::Int(time().saturating_add(max_age))
    })
}

/// `self::hasValidSharedMaxAge($cacheControl)`.
fn has_valid_shared_max_age(cache_control: &CacheControl) -> bool {
    parse_delta_seconds(directive(cache_control, "s-maxage")).is_some()
}

/// `self::isStatusCodeExcludedFromStorage($statusCode)`.
fn is_status_code_excluded_from_storage(status_code: i64) -> bool {
    // 206 is only cacheable for range requests, which this client does not store.
    206 == status_code || 304 == status_code
}

/// An RFC 9110 token: `preg_match()` of upstream's `/^[...]+$/D`, the
/// characters below.
fn is_token(field: &[u8]) -> bool {
    !field.is_empty()
        && field
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(b))
}

/// PHP's `sort()` of strings.
fn sort(fields: &mut [Vec<u8>]) {
    fields.sort_by(|a, b| ops::compare(&bytes(a.clone()), &bytes(b.clone())));
}

/// A list of strings as a PHP list.
fn list(values: &[Vec<u8>]) -> Value {
    Value::Array(
        values
            .iter()
            .enumerate()
            .map(|(i, v)| (i64::try_from(i).unwrap_or(i64::MAX), bytes(v.clone())))
            .collect(),
    )
}

/// A PHP list of strings (anything else is `[]`).
fn strings(value: &Value) -> Vec<Vec<u8>> {
    match value {
        Value::Array(values) => values.values().map(string_bytes).collect(),
        _ => Vec::new(),
    }
}

/// `DateTimeImmutable::createFromFormat('U', $timestamp)`.
fn at(timestamp: i64) -> DateTimeImmutable {
    DateTimeImmutable::from_parts(timestamp, 0, DateTimeZone::utc())
}

/// `self::createGatewayTimeoutResponse($method, $url, $options)`.
fn create_gateway_timeout_response(
    method: &str,
    url: &[u8],
    options: &PhpArray,
) -> Result<Response> {
    let mut info = PhpArray::new();
    info.insert("http_code", Value::Int(504));
    Ok(MockResponse::from_request(
        method,
        url,
        options.clone(),
        MockResponse::new("", info),
    )?)
}

/// `self::createNotModifiedResponse($method, $url, $options, $headers)`.
fn create_not_modified_response(
    method: &str,
    url: &[u8],
    options: &PhpArray,
    headers: &PhpArray,
) -> Result<Response> {
    let excluded: Vec<Vec<u8>> = EXCLUDED_HEADERS
        .iter()
        .map(|h| h.as_bytes().to_vec())
        .collect();
    let mut info = PhpArray::new();
    info.insert("http_code", Value::Int(304));
    info.insert(
        "response_headers",
        Value::Array(filter_storable_headers(headers, Some(&excluded))),
    );
    Ok(MockResponse::from_request(
        method,
        url,
        options.clone(),
        MockResponse::new("", info),
    )?)
}

/// The decorated client as the responses of a [`CachingHttpClient`] see
/// it: PHP's `$this` with `$isInnerRequest` set. Requests go to the
/// decorated client; `stream()` is `CachingHttpClient::stream()`.
pub struct Streamer<C> {
    client: Arc<C>,
}

impl<C: HttpClientInterface + 'static> Streamer<C> {
    /// `CachingHttpClient::stream($responses, $timeout)`: mock, async and
    /// the decorated client's responses each through their own stream.
    fn stream_responses(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        let mut mock_responses = Vec::new();
        let mut async_responses = Vec::new();
        let mut client_responses = Vec::new();

        for response in responses {
            if let Ok(mock) = Arc::clone(&response).into_any().downcast::<MockResponse>() {
                mock_responses.push(mock);
            } else if let Ok(response) =
                Arc::clone(&response).into_any().downcast::<AsyncResponse>()
            {
                async_responses.push(response);
            } else {
                client_responses.push(response);
            }
        }

        if mock_responses.is_empty() && client_responses.is_empty() {
            return Box::new(AsyncResponse::stream(
                async_responses,
                timeout,
                Some(CLASS.to_owned()),
            ));
        }

        if async_responses.is_empty() && client_responses.is_empty() {
            return Box::new(MockResponse::stream(mock_responses, timeout));
        }

        if mock_responses.is_empty() && async_responses.is_empty() {
            return self.client.stream(client_responses, timeout);
        }

        let mut stream: ResponseStream = Box::new(std::iter::empty());
        if !mock_responses.is_empty() {
            stream = Box::new(stream.chain(MockResponse::stream(mock_responses, timeout)));
        }
        if !client_responses.is_empty() {
            let client = Arc::clone(&self.client);
            let mut pending = Some(client_responses);
            stream = Box::new(stream.chain(LazyStream::new(move || {
                client.stream(pending.take().unwrap_or_default(), timeout)
            })));
        }
        if !async_responses.is_empty() {
            stream = Box::new(stream.chain(AsyncResponse::stream(
                async_responses,
                timeout,
                Some(CLASS.to_owned()),
            )));
        }

        stream
    }
}

/// A stream started when it is first read, as `yield from` starts it.
struct LazyStream<F> {
    start: Option<F>,
    stream: Option<ResponseStream>,
}

impl<F: FnOnce() -> ResponseStream> LazyStream<F> {
    const fn new(start: F) -> Self {
        Self {
            start: Some(start),
            stream: None,
        }
    }
}

impl<F: FnOnce() -> ResponseStream> Iterator for LazyStream<F> {
    type Item = Result<(Response, Chunk)>;

    fn next(&mut self) -> Option<Self::Item> {
        if let Some(start) = self.start.take() {
            self.stream = Some(start());
        }
        self.stream.as_mut()?.next()
    }
}

impl<C: HttpClientInterface + 'static> HttpClientInterface for Streamer<C> {
    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response> {
        self.client.request(method, url, options)
    }

    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        self.stream_responses(responses, timeout)
    }

    fn with_options(&self, options: PhpArray) -> Result<Self> {
        Ok(Self {
            client: Arc::new(self.client.with_options(options)?),
        })
    }

    fn reset(&self) {
        self.client.reset();
    }

    fn shutdown(&self) {
        self.client.shutdown();
    }
}

/// What the responses of a [`CachingHttpClient`] need of it: the cache
/// and the caching rules.
struct Policy<T> {
    cache: Arc<T>,
    shared_cache: bool,
    logger: Option<Arc<dyn LoggerInterface>>,
}

impl<T> Policy<T>
where
    T: TagAwareCacheInterface + 'static,
    T::Item: ItemInterface,
{
    /// `$this->cache->get($key, $callback, $beta)`.
    fn cache_get(
        &self,
        key: &[u8],
        callback: &mut ItemCallback<'_, T::Item>,
        beta: f64,
    ) -> Result<Value> {
        let mut metadata = PhpArray::new();
        self.cache
            .get(key, callback, Some(beta), &mut metadata)
            .map_err(|e| from_cache(&e))
    }

    /// `$this->cache->get($key, static fn ($item, &$save): ?array =>
    /// ($save = false) ?: null, 0)`.
    fn lookup(&self, key: &[u8]) -> Result<Value> {
        self.cache_get(
            key,
            &mut |_, save| {
                *save = false;
                Ok(Value::Null)
            },
            0.0,
        )
    }

    /// `$this->cache->get($key, static function (ItemInterface $item) use
    /// (...): array { $item->tag($tags)->expiresAt($expiresAt); return
    /// $value; }, \INF)`: stores the value.
    fn store(&self, key: &[u8], tags: &[&[u8]], expires_at: i64, value: Value) -> Result<Value> {
        let tags = tag_list(tags);
        let mut value = Some(value);
        self.cache_get(
            key,
            &mut |item, _| {
                item.tag(&tags)?.expires_at(Some(&at(expires_at)));
                Ok(value.take().unwrap_or(Value::Null))
            },
            f64::INFINITY,
        )
    }

    /// `$this->cache->invalidateTags($tags)`.
    fn invalidate_tags(&self, tags: &[&[u8]]) -> Result<bool> {
        self.cache.invalidate_tags(tags).map_err(|e| from_cache(&e))
    }

    /// `$this->evaluateCacheFreshness($data)`.
    fn evaluate_cache_freshness(&self, data: &PhpArray) -> Freshness {
        let cache_control =
            parse_cache_control_header(&lines(&array(data, "headers"), "cache-control"));

        if has(&cache_control, "no-cache") && !is_forced(data) {
            return Freshness::Stale;
        }

        let now = time();
        let expires = int_of(data, "expires_at");

        if expires.is_some_and(|expires| now < expires) {
            return Freshness::Fresh;
        }

        if has(&cache_control, "must-revalidate")
            || (self.shared_cache
                && (has(&cache_control, "proxy-revalidate")
                    || has_valid_shared_max_age(&cache_control)))
        {
            return Freshness::MustRevalidate;
        }

        if let Some(stale_if_error) =
            parse_delta_seconds(directive(&cache_control, "stale-if-error"))
            && now.saturating_sub(expires.unwrap_or(0)) <= stale_if_error
        {
            return Freshness::StaleButUsable;
        }

        Freshness::Stale
    }

    /// `$this->determineMaxAge($headers, $cacheControl,
    /// $correctedInitialAge, $requestTime, $responseTime)`.
    fn determine_max_age(
        &self,
        headers: &PhpArray,
        cache_control: &CacheControl,
        corrected_initial_age: i64,
        request_time: i64,
        response_time: i64,
    ) -> Option<i64> {
        let age = corrected_initial_age;

        for name in ["s-maxage", "max-age"] {
            if has(cache_control, name) && (self.shared_cache || "max-age" == name) {
                let max_age = parse_delta_seconds(directive(cache_control, name))?;

                return Some(0.max(max_age.saturating_sub(age)));
            }
        }

        if let Some(expires) = lines(headers, "expires").first() {
            // RFC 9111 Sections 4.2.1 and 5.3: only the first Expires counts, and an invalid date, especially "0", means that the response is already expired
            let Some(expiration_timestamp) = parse_http_date(expires) else {
                return Some(0);
            };

            let date_timestamp = get_date_header_timestamp(headers).unwrap_or(response_time);

            return Some(0.max((expiration_timestamp - date_timestamp).saturating_sub(age)));
        }

        self.determine_heuristic_freshness_lifetime(headers, cache_control, request_time)
            .map(|lifetime| 0.max(lifetime.saturating_sub(age)))
    }

    /// `$this->determineRedirectsMaxAge($context, $options, $requestTime)`:
    /// for how many seconds the redirects that led to the response can be
    /// skipped by reusing it: 0 when they must be followed each time,
    /// `None` when they don't set any limit.
    fn determine_redirects_max_age(
        &self,
        context: &AsyncContext,
        options: &PhpArray,
        request_time: i64,
    ) -> Option<i64> {
        let mut infos = match context.get_info(Some("previous_info")) {
            Value::Array(previous) => previous.values().cloned().collect(),
            _ => Vec::new(),
        };
        infos.push(context.get_info(None));

        let mut redirects: Vec<(i64, PhpArray)> = Vec::new();
        for info in &infos {
            let Value::Array(info) = info else {
                continue;
            };
            for header in lines(info, "response_headers") {
                if let Some(status_code) = transport::status_line_code(&header) {
                    redirects.push((status_code, PhpArray::new()));
                } else if let Some((_, headers)) = redirects.last_mut()
                    && let Some(at) = header.iter().position(|&b| b == b':')
                {
                    let name = header[..at].to_ascii_lowercase();
                    let value = bytes(transport::trim_start(&header[at + 1..]));
                    transport::push_header(headers, Key::from_bytes(&name), value);
                }
            }
        }

        // the last one is the response itself
        redirects.pop();
        let mut redirects_max_age: Option<i64> = None;

        for (status_code, mut headers) in redirects {
            if !matches!(status_code, 301 | 302 | 303 | 307 | 308) {
                continue;
            }

            let cache_control = parse_cache_control_header(&lines(&headers, "cache-control"));

            if !matches!(status_code, 301 | 308)
                || has(&cache_control, "no-cache")
                || !self.is_server_response_cacheable(
                    status_code,
                    options,
                    &headers,
                    &cache_control,
                )
            {
                return Some(0);
            }

            // these redirects are permanent, so only an explicit lifetime limits them
            headers.remove(&Key::from("last-modified"));
            let max_age = self.determine_max_age(
                &headers,
                &cache_control,
                get_corrected_initial_age(&headers, request_time, time()),
                request_time,
                time(),
            );

            redirects_max_age = match (max_age, redirects_max_age) {
                (Some(max_age), Some(current)) => Some(max_age.min(current)),
                (max_age, current) => max_age.or(current),
            };
        }

        redirects_max_age
    }

    /// `$this->determineHeuristicFreshnessLifetime($headers, $cacheControl,
    /// $requestTime)`.
    fn determine_heuristic_freshness_lifetime(
        &self,
        headers: &PhpArray,
        cache_control: &CacheControl,
        request_time: i64,
    ) -> Option<i64> {
        if !self.allows_heuristic_freshness(headers, cache_control) {
            return None;
        }

        let seconds_since_last_modified = lines(headers, "last-modified")
            .iter()
            .filter_map(|last_modified| parse_http_date(last_modified))
            .map(|last_modified| request_time - last_modified)
            .find(|&seconds| 0 < seconds)?;

        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_precision_loss,
            reason = "PHP's (int) ($seconds * 0.1)"
        )]
        let heuristic_freshness_lifetime =
            (seconds_since_last_modified as f64 * HEURISTIC_FRESHNESS_FRACTION) as i64;

        Some(heuristic_freshness_lifetime.min(MAX_HEURISTIC_FRESHNESS_TTL))
    }

    /// `$this->isCachedResponseAcceptable($cachedData,
    /// $requestCacheControl, $freshness)`.
    fn is_cached_response_acceptable(
        cached_data: &PhpArray,
        request_cache_control: &CacheControl,
        freshness: Freshness,
    ) -> bool {
        if Freshness::Fresh != freshness || has(request_cache_control, "no-cache") {
            return false;
        }

        if !has(request_cache_control, "max-age") {
            return true;
        }

        let Some(max_age) = parse_delta_seconds(directive(request_cache_control, "max-age")) else {
            return true;
        };

        if 0 == max_age {
            return false;
        }

        get_cached_response_age(cached_data) <= max_age
    }

    /// `$this->requestCacheControlRequiresRevalidation($cachedData,
    /// $requestCacheControl)`.
    fn request_cache_control_requires_revalidation(
        cached_data: &PhpArray,
        request_cache_control: &CacheControl,
    ) -> bool {
        if has(request_cache_control, "no-cache") {
            return true;
        }

        let Some(max_age) = parse_delta_seconds(directive(request_cache_control, "max-age")) else {
            return false;
        };

        get_cached_response_age(cached_data) > max_age
    }

    /// `$this->parseVaryFields($varyHeaders)`.
    fn parse_vary_fields(&self, vary_headers: &[Vec<u8>]) -> Vec<Vec<u8>> {
        let mut vary_fields = Vec::new();
        for vary in vary_headers {
            for field in vary.split(|&b| b == b',') {
                let mut field = trim(field).to_ascii_lowercase();
                let is_star = if field == b"cookie" {
                    self.shared_cache
                } else {
                    !is_token(&field)
                };
                if is_star {
                    field = b"*".to_vec();
                }
                vary_fields.push(field);
            }
        }

        sort(&mut vary_fields);

        vary_fields
    }

    /// `$this->isServerResponseCacheable($statusCode, $requestOptions,
    /// $responseHeaders, $cacheControl)`.
    fn is_server_response_cacheable(
        &self,
        status_code: i64,
        request_options: &PhpArray,
        response_headers: &PhpArray,
        cache_control: &CacheControl,
    ) -> bool {
        // Only final status codes are cacheable by RFC 9111 Section 3.
        if !(200..=599).contains(&status_code) || is_status_code_excluded_from_storage(status_code)
        {
            return false;
        }

        // no-store => skip caching
        if has(cache_control, "no-store") {
            return false;
        }

        if self.shared_cache {
            if !has(cache_control, "public")
                && !has_valid_shared_max_age(cache_control)
                && !has(cache_control, "must-revalidate")
                && (isset(
                    &array(request_options, "normalized_headers"),
                    "authorization",
                ) || isset(request_options, "auth_ntlm"))
            {
                return false;
            }

            if has(cache_control, "private") {
                return false;
            }

            if isset(response_headers, "authentication-info")
                || isset(response_headers, "set-cookie")
                || isset(response_headers, "www-authenticate")
            {
                return false;
            }
        }

        if DEFAULT_CACHEABLE_STATUS_CODES.contains(&status_code) {
            return true;
        }

        if self.has_explicit_freshness(response_headers, cache_control) {
            return true;
        }

        self.allows_heuristic_freshness_for_non_default_status(response_headers, cache_control)
    }

    /// `$this->hasExplicitFreshness($headers, $cacheControl)`.
    fn has_explicit_freshness(&self, headers: &PhpArray, cache_control: &CacheControl) -> bool {
        if (self.shared_cache && has_valid_shared_max_age(cache_control))
            || parse_delta_seconds(directive(cache_control, "max-age")).is_some()
        {
            return true;
        }

        lines(headers, "expires")
            .first()
            .is_some_and(|expires| parse_http_date(expires).is_some())
    }

    /// `$this->allowsHeuristicFreshnessForNonDefaultStatus($headers,
    /// $cacheControl)`.
    fn allows_heuristic_freshness_for_non_default_status(
        &self,
        headers: &PhpArray,
        cache_control: &CacheControl,
    ) -> bool {
        has(cache_control, "public") && self.allows_heuristic_freshness(headers, cache_control)
    }

    /// `$this->allowsHeuristicFreshness($headers, $cacheControl)`.
    #[expect(clippy::unused_self, reason = "an instance method upstream")]
    fn allows_heuristic_freshness(&self, headers: &PhpArray, cache_control: &CacheControl) -> bool {
        !has(cache_control, "no-cache")
            && !has(cache_control, "no-store")
            && isset(headers, "last-modified")
    }

    /// `$this->createResponseFromCache($cachedData, $method, $url,
    /// $options, $metadataKey, $newExpiresAt, $newTags)`: a `MockResponse`
    /// with the cached body, or `None` when a chunk of it is missing from
    /// the cache.
    fn create_response_from_cache(
        &self,
        cached_data: &PhpArray,
        method: &str,
        url: &[u8],
        options: &PhpArray,
        metadata_key: &[u8],
        renewal: Option<&Renewal<'_>>,
    ) -> Result<Option<Response>> {
        let Some(body) = self.read_cached_body(cached_data, metadata_key, renewal)? else {
            return Ok(None);
        };

        let mut response_headers = PhpArray::new();
        response_headers.insert("age", Value::Int(get_cached_response_age(cached_data)));
        response_headers.union(&array(cached_data, "headers"));

        let mut info = PhpArray::new();
        info.insert(
            "http_code",
            get(cached_data, "status_code")
                .cloned()
                .unwrap_or(Value::Null),
        );
        info.insert("response_headers", Value::Array(response_headers));

        Ok(Some(MockResponse::from_request(
            method,
            url,
            options.clone(),
            MockResponse::new(MockBody::iter(body.into_iter().map(Ok)), info),
        )?))
    }

    /// `$this->readCachedBody($cachedData, $metadataKey, $newExpiresAt,
    /// $newTags)`: the content of the chunks, or `None` when one of them is
    /// missing from the cache.
    fn read_cached_body(
        &self,
        cached_data: &PhpArray,
        metadata_key: &[u8],
        renewal: Option<&Renewal<'_>>,
    ) -> Result<Option<Vec<Vec<u8>>>> {
        let mut body = Vec::new();
        let mut buffer = Vec::new();
        let mut chunk = cached_data.clone();

        while let Some(next_chunk) = get(&chunk, "next_chunk").map(string_bytes) {
            chunk = match self.fetch_chunk(&next_chunk, metadata_key, renewal) {
                Ok(Value::Array(chunk)) => chunk,
                Ok(_) => PhpArray::new(),
                Err(e) if e.is_a(CHUNK_CACHE_ITEM_NOT_FOUND_EXCEPTION) => return Ok(None),
                Err(e) => return Err(e),
            };
            buffer.extend(get(&chunk, "content").map_or_else(Vec::new, string_bytes));

            // entries stored by previous versions can have one item per received chunk
            if buffer.len() >= CHUNK_SIZE {
                body.push(std::mem::take(&mut buffer));
            }
        }

        if !buffer.is_empty() {
            body.push(buffer);
        }

        Ok(Some(body))
    }

    /// `$cache->get($chunk['next_chunk'], $callback, $beta)`.
    fn fetch_chunk(
        &self,
        key: &[u8],
        metadata_key: &[u8],
        renewal: Option<&Renewal<'_>>,
    ) -> Result<Value> {
        let missing = |item: &T::Item| -> Throwable {
            if let Err(e) = self.invalidate_tags(&[metadata_key]) {
                return to_cache(e);
            }

            to_cache(Exception::new(
                Kind::ChunkCacheItemNotFound,
                format!(
                    "Missing cache item for chunk with key \"{}\". This indicates an internal cache inconsistency.",
                    String::from_utf8_lossy(item.get_key())
                ),
            ))
        };

        let Some(renewal) = renewal else {
            return self.cache_get(key, &mut |item, _| Err(missing(item)), 0.0);
        };
        let tags = tag_list(renewal.tags);
        self.cache_get(
            key,
            &mut |item, _| {
                if !item.is_hit() {
                    return Err(missing(item));
                }

                item.tag(&tags)?.expires_at(Some(&at(renewal.expires_at)));

                Ok(item.get())
            },
            f64::INFINITY,
        )
    }
}

/// `$newExpiresAt` and `$newTags`: what the chunks of a cached body get
/// when they are rewritten, as rewriting an item drops its tags.
struct Renewal<'a> {
    expires_at: i64,
    tags: &'a [&'a [u8]],
}

const CHUNK_CACHE_ITEM_NOT_FOUND_EXCEPTION: &str =
    "Symfony\\Component\\HttpClient\\Exception\\ChunkCacheItemNotFoundException";

fn tag_list(tags: &[&[u8]]) -> Value {
    list(&tags.iter().map(|t| t.to_vec()).collect::<Vec<_>>())
}

/// `[...$tags, ...$extraTags]`.
fn with_tags<'a>(tags: &[&'a [u8]], extra_tags: &'a [Vec<u8>]) -> Vec<&'a [u8]> {
    tags.iter()
        .copied()
        .chain(extra_tags.iter().map(Vec::as_slice))
        .collect()
}

/// `$this->getCachedResponseAge($cachedData)`.
fn get_cached_response_age(cached_data: &PhpArray) -> i64 {
    int_of(cached_data, "initial_age")
        .unwrap_or(0)
        .saturating_add(time().saturating_sub(int_of(cached_data, "stored_at").unwrap_or(0)))
}

/// `class CachingHttpClient`.
pub struct CachingHttpClient<C, T> {
    streamer: Arc<Streamer<C>>,
    policy: Arc<Policy<T>>,
    default_options: PhpArray,
    configured_options: PhpArray,
    max_ttl: Option<i64>,
    trait_: HttpClientTrait,
}

impl<C, T> CachingHttpClient<C, T>
where
    C: HttpClientInterface + 'static,
    T: TagAwareCacheInterface + 'static,
    T::Item: ItemInterface,
{
    /// `new CachingHttpClient($client, $cache, $defaultOptions,
    /// $sharedCache, $maxTtl)`; `None` for `max_ttl` is deprecated (a
    /// day, as upstream).
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for invalid default options.
    pub fn new(
        client: C,
        cache: Arc<T>,
        default_options: PhpArray,
        shared_cache: bool,
        max_ttl: Option<i64>,
    ) -> Result<Self> {
        if max_ttl.is_none() {
            symfony_deprecation_contracts::trigger_deprecation(
                b"symfony/http-client",
                b"8.1",
                format!("Passing null as \"$maxTtl\" to \"{CLASS}::__construct()\" is deprecated, pass a positive integer instead.").as_bytes(),
            );
        }

        let trait_ = HttpClientTrait::new(CLASS);
        let mut defaults = symfony_http_client_contracts::options_defaults();
        let configured_options = if default_options.is_empty() {
            PhpArray::new()
        } else {
            let (_, prepared) =
                trait_.prepare_request(None, None, default_options.clone(), &defaults, false)?;
            defaults = prepared;
            trait_.merge_default_options(default_options, &PhpArray::new(), true)?
        };

        Ok(Self {
            streamer: Arc::new(Streamer {
                client: Arc::new(client),
            }),
            policy: Arc::new(Policy {
                cache,
                shared_cache,
                logger: None,
            }),
            default_options: defaults,
            configured_options,
            max_ttl,
            trait_,
        })
    }

    /// `setLogger($logger)`.
    pub fn set_logger(&mut self, logger: Arc<dyn LoggerInterface>) {
        self.policy = Arc::new(Policy {
            cache: Arc::clone(&self.policy.cache),
            shared_cache: self.policy.shared_cache,
            logger: Some(logger),
        });
    }

    /// `new AsyncResponse($this, $method, $url, $options, $passthru)`.
    fn async_response(
        &self,
        method: &str,
        url: &[u8],
        options: PhpArray,
        passthru: Option<Passthru>,
    ) -> Result<Response> {
        let client = Arc::clone(&self.streamer) as Arc<dyn HttpClientInterface>;

        Ok(AsyncResponse::new(client, method, url, options, passthru)?)
    }

    /// The start of `request()`: the prepared URL, and the options to use
    /// and to pass to the decorated client.
    fn prepare(
        &self,
        method: &str,
        url: &[u8],
        given_options: &PhpArray,
    ) -> Result<(Vec<u8>, PhpArray)> {
        let (url, mut options) = self.trait_.prepare_request(
            Some(method.as_bytes()),
            Some(url),
            given_options.clone(),
            &self.default_options,
            false,
        )?;

        // Credentials removed by the request must not be added back by the decorated client
        for name in ["auth_basic", "auth_bearer"] {
            if given_options
                .get(&Key::from(name))
                .is_some_and(|value| !value.is_truthy())
            {
                options.insert(name, Value::Null);
            }
        }

        // Pass only the options given to this decorator and the ones it needs, so that the decorated client applies its default options to the others
        let needed = ["headers", "normalized_headers", "body"].map(Key::from);
        options = options
            .iter()
            .filter(|(name, _)| {
                given_options.contains_key(name)
                    || self.configured_options.contains_key(name)
                    || needed.contains(name)
            })
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect();

        let given_headers =
            normalize_headers(get(given_options, "headers").unwrap_or(&Value::Null))?;
        if !isset(
            &array(&self.configured_options, "normalized_headers"),
            "accept",
        ) && !isset(&given_headers, "accept")
        {
            let mut headers = array(&options, "normalized_headers");
            headers.remove(&Key::from("accept"));
            options.insert("headers", Value::Array(flatten(&headers)));
            options.insert("normalized_headers", Value::Array(headers));
        }

        Ok((url.unwrap_or_default().implode(), options))
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one PHP method, kept whole to follow upstream"
    )]
    fn do_request(&self, method: &str, url: &[u8], given_options: &PhpArray) -> Result<Response> {
        let (url, mut options) = self.prepare(method, url, given_options)?;
        let url = url.as_slice();
        let full_url_tag = hash(url);
        let normalized_headers = array(&options, "normalized_headers");
        let request_cache_control =
            parse_request_cache_control_header(&lines(&normalized_headers, "cache-control"));

        let extra = array(&options, "extra");
        let cache_hook = get(&extra, "cache_policy")
            .filter(|hook| !hook.is_null())
            .cloned();
        if let Some(cache_hook) = &cache_hook
            && !callback::is_callable(cache_hook)
        {
            return Err(Exception::invalid_argument(format!(
                "The \"extra.cache_policy\" option must be a callable, \"{}\" given.",
                cache_hook.debug_type()
            )));
        }

        let no_cache = get(&extra, "no_cache").is_some_and(Value::is_truthy);
        let is_query = "QUERY" == method;
        let body = match get(&options, "body") {
            Some(Value::String(body)) => Some(body.as_bytes().to_vec()),
            _ => None,
        };
        let has_disqualifying_body = if is_query {
            body.is_none()
        } else {
            body.as_ref().is_none_or(|body| !body.is_empty())
        };
        let is_malformed_query = is_query
            && lines(&normalized_headers, "content-type")
                .first()
                .is_none_or(|line| trim(substr(line, 14)).is_empty());
        if has_disqualifying_body
            || is_malformed_query
            || no_cache
            || isset(&normalized_headers, "range")
            || !CACHEABLE_METHODS.contains(&method)
        {
            if has(&request_cache_control, "only-if-cached") {
                return create_gateway_timeout_response(method, url, &options);
            }

            let policy = Arc::clone(&self.policy);
            let method_owned = method.to_owned();
            let passthru: Passthru = Arc::new(move |chunk: Chunk, context: AsyncContext| {
                let policy = Arc::clone(&policy);
                let method = method_owned.clone();
                let full_url_tag = full_url_tag.clone();
                let body: ChunkIter = Box::new(Generator::new(move |co| async move {
                    if chunk.get_error().is_some() || chunk.is_timeout()? || !chunk.is_first()? {
                        co.yield_(chunk).await;

                        return Ok(());
                    }

                    let status_code = context.get_status_code();
                    if (200..400).contains(&status_code) && !SAFE_METHODS.contains(&method.as_str())
                    {
                        policy.invalidate_tags(&[&full_url_tag])?;
                    }

                    context.passthru(None);

                    co.yield_(chunk).await;

                    Ok(())
                }));
                Ok(Some(body))
            });

            return self.async_response(method, url, options, Some(passthru));
        }

        if has(&request_cache_control, "no-store") {
            return self.async_response(method, url, options, None);
        }

        let mut influencing: PhpArray = normalized_headers
            .iter()
            .filter(|(name, _)| {
                RESPONSE_INFLUENCING_HEADERS
                    .iter()
                    .any(|h| key_bytes(name) == h.as_bytes())
                    || (is_query && key_bytes(name) == b"content-type")
            })
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect();
        influencing.union(
            &options
                .iter()
                .filter(|(name, value)| {
                    value.is_truthy()
                        && CREDENTIAL_OPTIONS
                            .iter()
                            .any(|o| key_bytes(name) == o.as_bytes())
                })
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect(),
        );
        // a redirect that isn't followed is not the response that other requests to the same URL expect, and vice versa
        if pre_connect_option(&options).is_some()
            && pre_connect_max_redirects(&options).is_some_and(|max_redirects| 0 < max_redirects)
        {
            // redirects followed by transports that check each connection must not be mixed with the ones followed without checks
            influencing.union(&php_array!["pre_connect" => true]);
        } else if 0 >= get(&options, "max_redirects").map_or(1, int_cast) {
            influencing.union(&php_array!["max_redirects" => 0]);
        }
        let serialized =
            php2rs_compatibility_tools::value::serialize::serialize(&Value::Array(influencing));
        let query_body = if is_query {
            let body = body.unwrap_or_default();
            [body.len().to_string().as_bytes(), b"\0", &body[..]].concat()
        } else {
            Vec::new()
        };
        let request_hash = hash(
            &[
                method.as_bytes(),
                url,
                &query_body[..],
                serialized.as_bytes(),
            ]
            .concat(),
        );
        let vary_key = [b"vary_", &request_hash[..]].concat();
        let vary_fields = self.policy.lookup(&vary_key)?;
        let has_vary_fields = !vary_fields.is_null();
        let vary_fields = strings(&vary_fields);

        let metadata_key = get_metadata_key(&request_hash, &normalized_headers, &vary_fields);
        let mut cached_data = match self.policy.lookup(&metadata_key)? {
            Value::Array(data) => data,
            _ => PhpArray::new(),
        };
        let has_client_conditional_validator = isset(&normalized_headers, "if-none-match")
            || isset(&normalized_headers, "if-modified-since");
        let mut sent_cache_validator = false;
        let mut allow_stale_fallback = true;

        let mut freshness = None;
        if !cached_data.is_empty() {
            let evaluated = self.policy.evaluate_cache_freshness(&cached_data);
            freshness = Some(evaluated);
            let cached_response_acceptable = Policy::<T>::is_cached_response_acceptable(
                &cached_data,
                &request_cache_control,
                evaluated,
            );
            allow_stale_fallback = cached_response_acceptable
                || !Policy::<T>::request_cache_control_requires_revalidation(
                    &cached_data,
                    &request_cache_control,
                );

            if cached_response_acceptable {
                if has_client_conditional_validator
                    && client_validator_matches_cached_response(&normalized_headers, &cached_data)
                {
                    return create_not_modified_response(
                        method,
                        url,
                        &options,
                        &array(&cached_data, "headers"),
                    );
                }

                if let Some(cached_response) = self.policy.create_response_from_cache(
                    &cached_data,
                    method,
                    url,
                    &options,
                    &metadata_key,
                    None,
                )? {
                    return Ok(cached_response);
                }

                cached_data = PhpArray::new();
                freshness = None;
            } else if !has_client_conditional_validator {
                let cached_headers = array(&cached_data, "headers");
                let mut headers = array(&options, "headers");
                if isset(&cached_headers, "etag") {
                    let etags = lines(&cached_headers, "etag");
                    headers.insert("If-None-Match", bytes(etags.join(&b", "[..])));
                    sent_cache_validator = true;
                }

                if let Some(last_modified) = lines(&cached_headers, "last-modified").first()
                    && parse_http_date(last_modified).is_some()
                {
                    headers.insert("If-Modified-Since", bytes(last_modified.clone()));
                    sent_cache_validator = true;
                }
                options.insert("headers", Value::Array(headers));
            }
        }

        if has(&request_cache_control, "only-if-cached") {
            return create_gateway_timeout_response(method, url, &options);
        }

        let request_time = time();

        // consistent expiration time for all items
        let expires_at = time().saturating_add(self.max_ttl.unwrap_or(86400));

        let request = Arc::new(CachedRequest {
            policy: Arc::clone(&self.policy),
            expires_at,
            full_url_tag,
            cache_hook,
            request_hash,
            vary_key,
            vary_fields,
            has_vary_fields,
            metadata_key: Mutex::new(metadata_key),
            cached_data,
            freshness: Mutex::new(freshness),
            url: url.to_vec(),
            method: method.to_owned(),
            options: options.clone(),
            has_client_conditional_validator,
            sent_cache_validator,
            allow_stale_fallback,
            request_time,
            keys: Mutex::default(),
        });
        let passthru: Passthru = Arc::new(move |chunk: Chunk, context: AsyncContext| {
            let request = Arc::clone(&request);
            let body: ChunkIter = Box::new(Generator::new(move |co| async move {
                on_chunk(co, chunk, context, request).await
            }));
            Ok(Some(body))
        });

        self.async_response(method, url, options, Some(passthru))
    }
}

/// The passthru's `static` variables.
#[derive(Default)]
struct Keys {
    attempt_tag: Option<Vec<u8>>,
    first_chunk_key: Option<Vec<u8>>,
    chunk_key: Option<Vec<u8>>,
    redirects_max_age: Option<i64>,
    buffer: Vec<u8>,
    cache_policy: Option<Arc<CachePolicy>>,
    tags_from_response_resolver: Option<Value>,
    extra_tags: Vec<Vec<u8>>,
    pending_chunks: Vec<PendingChunk>,
    accumulated_content: Vec<u8>,
}

/// An entry of `$pendingChunks`: a chunk that is stored once the tags
/// that depend on the whole body are known.
struct PendingChunk {
    key: Vec<u8>,
    offset: usize,
    length: usize,
    next_chunk: Vec<u8>,
}

/// What the passthru of a cacheable request captures.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the flags upstream's closure captures"
)]
struct CachedRequest<T> {
    policy: Arc<Policy<T>>,
    expires_at: i64,
    full_url_tag: Vec<u8>,
    /// The `extra.cache_policy` option.
    cache_hook: Option<Value>,
    request_hash: Vec<u8>,
    vary_key: Vec<u8>,
    vary_fields: Vec<Vec<u8>>,
    has_vary_fields: bool,
    /// `&$metadataKey`.
    metadata_key: Mutex<Vec<u8>>,
    cached_data: PhpArray,
    /// `&$freshness`.
    freshness: Mutex<Option<Freshness>>,
    url: Vec<u8>,
    method: String,
    options: PhpArray,
    has_client_conditional_validator: bool,
    sent_cache_validator: bool,
    allow_stale_fallback: bool,
    request_time: i64,
    keys: Mutex<Keys>,
}

impl<T> CachedRequest<T>
where
    T: TagAwareCacheInterface + 'static,
    T::Item: ItemInterface,
{
    fn metadata_key(&self) -> Vec<u8> {
        lock(&self.metadata_key).clone()
    }

    /// `$this->createResponseFromCache($cachedData, $method, $url,
    /// $options, $metadataKey, $newExpiresAt, $newTags)` of the passthru.
    fn response_from_cache(
        &self,
        cached_data: &PhpArray,
        renewal: Option<&Renewal<'_>>,
    ) -> Result<Option<Response>> {
        self.policy.create_response_from_cache(
            cached_data,
            &self.method,
            &self.url,
            &self.options,
            &self.metadata_key(),
            renewal,
        )
    }

    /// The stale response to serve when the upstream fails:
    /// `$allowStaleFallback && Freshness::StaleButUsable === $freshness`
    /// and its body is still in the cache.
    fn stale_response(&self) -> Result<Option<Response>> {
        if self.allow_stale_fallback && Some(Freshness::StaleButUsable) == *lock(&self.freshness) {
            self.response_from_cache(&self.cached_data, None)
        } else {
            Ok(None)
        }
    }

    /// `$cacheHook($cachePolicy = new CachePolicy(), $statusCode,
    /// $headers)`, with a hook.
    fn cache_policy(
        &self,
        status_code: i64,
        headers: &PhpArray,
    ) -> Result<Option<Arc<CachePolicy>>> {
        let Some(cache_hook) = &self.cache_hook else {
            return Ok(None);
        };
        let policy = Arc::new(CachePolicy::new());
        callback::call(
            cache_hook,
            &[
                Value::Object(Arc::clone(&policy) as php2rs_compatibility_tools::value::Object),
                Value::Int(status_code),
                Value::Array(headers.clone()),
            ],
        )?;
        Ok(Some(policy))
    }

    fn must_revalidate(&self) -> bool {
        Some(Freshness::MustRevalidate) == *lock(&self.freshness)
    }

    fn info(&self, message: &str, pairs: Vec<(&str, Value)>) {
        if let Some(logger) = &self.policy.logger {
            logger.info(message, psr_log::context(pairs));
        }
    }
}

/// `null === $redirectsMaxAge || null === $maxAge ? $maxAge : min($maxAge,
/// $redirectsMaxAge)`.
fn limit(max_age: i64, redirects_max_age: Option<i64>) -> i64 {
    redirects_max_age.map_or(max_age, |limit| max_age.min(limit))
}

/// The passthru of a cacheable request, for one chunk.
#[expect(
    clippy::too_many_lines,
    reason = "one PHP closure, kept whole to follow upstream"
)]
async fn on_chunk<T>(
    co: Co<Chunk>,
    chunk: Chunk,
    context: AsyncContext,
    request: Arc<CachedRequest<T>>,
) -> Result<()>
where
    T: TagAwareCacheInterface + 'static,
    T::Item: ItemInterface,
{
    let policy = &request.policy;
    let error = chunk.get_error();
    if error.is_some() || chunk.is_timeout()? {
        let attempt_tag = lock(&request.keys).attempt_tag.clone();
        if let Some(attempt_tag) = attempt_tag {
            policy.invalidate_tags(&[&attempt_tag])?;
        }

        let error_chunk = chunk.as_any().downcast_ref::<ErrorChunk>();

        if let Some(stale_response) = request.stale_response()? {
            request.info(
                "Serving stale cached response for \"{method} {url}\" because the upstream call failed: {error}.",
                vec![
                    ("method", Value::from(request.method.clone())),
                    ("url", bytes(request.url.clone())),
                    (
                        "error",
                        match (error_chunk, &error) {
                            (Some(_), Some(error)) => Value::String(error.clone()),
                            _ => Value::from("timeout"),
                        },
                    ),
                ],
            );
            // avoid throwing exception in ErrorChunk#__destruct()
            if let Some(error_chunk) = error_chunk {
                error_chunk.did_throw(Some(true));
            }
            context.passthru(None);
            context.replace_response(stale_response);

            return Ok(());
        }

        if request.must_revalidate() {
            // avoid throwing exception in ErrorChunk#__destruct()
            if let Some(error_chunk) = error_chunk {
                error_chunk.did_throw(Some(true));
            }
            context.passthru(None);
            context.replace_response(create_gateway_timeout_response(
                &request.method,
                &request.url,
                &request.options,
            )?);

            return Ok(());
        }

        co.yield_(chunk).await;

        return Ok(());
    }

    if chunk.is_first()? {
        let headers = context.get_headers();
        let status_code = context.get_status_code();

        let attempt_tag = generate_chunk_key()?;
        let redirects_max_age =
            policy.determine_redirects_max_age(&context, &request.options, request.request_time);
        {
            let mut keys = lock(&request.keys);
            keys.attempt_tag = Some(attempt_tag);
            keys.redirects_max_age = redirects_max_age;
        }

        let has_freshness = lock(&request.freshness).is_some();
        if 304 == status_code && has_freshness {
            let cached_data = &request.cached_data;
            let should_update_cached_metadata = (request.sent_cache_validator
                || request.has_client_conditional_validator)
                && not_modified_response_matches_cached_response(&headers, cached_data);

            if !should_update_cached_metadata {
                context.passthru(None);

                co.yield_(chunk).await;

                return Ok(());
            }

            let response_time = time();
            let corrected_initial_age =
                get_corrected_initial_age(&headers, request.request_time, response_time);
            // RFC 9111 Section 3.2: the Content-Length of the stored response must not be updated
            let mut merged = array(cached_data, "headers");
            for (name, value) in headers.iter() {
                if b"content-length" != &key_bytes(name)[..] {
                    merged.insert(name.clone(), value.clone());
                }
            }
            let excluded = get_excluded_headers(&headers);
            let updated_headers = filter_storable_headers(&merged, Some(&excluded));
            let mut updated_cached_data = cached_data.clone();
            updated_cached_data.insert("stored_at", Value::Int(response_time));
            updated_cached_data.insert("initial_age", Value::Int(corrected_initial_age));
            updated_cached_data.insert("headers", Value::Array(updated_headers.clone()));
            // The entry is shared between requests, so the tags it already carries must
            // survive: a revalidating request can only add to them. Tags coming from the
            // response cannot be re-resolved here anyway, a 304 carries no body.
            let cached_status_code = int_of(cached_data, "status_code").unwrap_or(0);
            let revalidation_policy = request.cache_policy(cached_status_code, &updated_headers)?;
            let tags_for_revalidation = merge_cache_tags(
                &lines(cached_data, "cache_tags"),
                &revalidation_policy
                    .as_ref()
                    .map_or_default(|policy| policy.get_tags()),
            );
            updated_cached_data.insert("cache_tags", list(&tags_for_revalidation));
            let forced_ttl = revalidation_policy.and_then(|policy| policy.get_ttl());
            updated_cached_data.insert("forced_ttl", Value::Bool(forced_ttl.is_some()));

            let updated_cache_control =
                parse_cache_control_header(&lines(&updated_headers, "cache-control"));
            let max_age = policy.determine_max_age(
                &updated_headers,
                &updated_cache_control,
                corrected_initial_age,
                request.request_time,
                response_time,
            );
            updated_cached_data.insert(
                "expires_at",
                calculate_expires_at(
                    forced_ttl.or_else(|| max_age.map(|max_age| limit(max_age, redirects_max_age))),
                ),
            );

            let new_vary_fields = policy.parse_vary_fields(&lines(&updated_headers, "vary"));
            let updated_metadata_is_cacheable = !new_vary_fields.iter().any(|f| f == b"*")
                && request.vary_fields == new_vary_fields
                && (forced_ttl.is_some()
                    || Some(0) != redirects_max_age
                        && policy.is_server_response_cacheable(
                            cached_status_code,
                            &request.options,
                            &updated_headers,
                            &updated_cache_control,
                        ));

            let metadata_key = request.metadata_key();
            let tags = with_tags(
                &[&request.full_url_tag, &metadata_key],
                &tags_for_revalidation,
            );
            let renewal = Renewal {
                expires_at: request.expires_at,
                tags: &tags,
            };
            if updated_metadata_is_cacheable {
                let saved = policy.store(
                    &metadata_key,
                    &tags,
                    request.expires_at,
                    Value::Array(updated_cached_data),
                )?;
                updated_cached_data = match saved {
                    Value::Array(data) => data,
                    _ => PhpArray::new(),
                };

                // the metadata can't be found without the vary fields, so they must not expire before it
                policy.store(
                    &request.vary_key,
                    &[&request.full_url_tag],
                    request.expires_at,
                    list(&new_vary_fields),
                )?;
            } else {
                policy
                    .cache
                    .delete(&metadata_key)
                    .map_err(|e| from_cache(&e))?;
            }

            if request.has_client_conditional_validator {
                if updated_metadata_is_cacheable {
                    // the body is not sent, but its chunks must not expire before the metadata
                    policy.read_cached_body(&updated_cached_data, &metadata_key, Some(&renewal))?;
                }
                context.passthru(None);
            } else if let Some(cached_response) =
                request.response_from_cache(&updated_cached_data, Some(&renewal))?
            {
                context.passthru(None);
                context.replace_response(cached_response);
            } else {
                *lock(&request.freshness) = None;
                let mut options = request.options.clone();
                let mut headers = array(&options, "headers");
                headers.remove(&Key::from("If-None-Match"));
                headers.remove(&Key::from("If-Modified-Since"));
                options.insert("headers", Value::Array(headers));
                context.replace_request(&request.method, &request.url, options)?;
            }

            return Ok(());
        }

        if (500..600).contains(&status_code) {
            if let Some(stale_response) = request.stale_response()? {
                request.info(
                    "Serving stale cached response for \"{method} {url}\" because the upstream returned a server error (HTTP {status}).",
                    vec![
                        ("method", Value::from(request.method.clone())),
                        ("url", bytes(request.url.clone())),
                        ("status", Value::Int(status_code)),
                    ],
                );
                context.passthru(None);
                context.replace_response(stale_response);

                return Ok(());
            }

            if request.must_revalidate() {
                context.passthru(None);
                context.replace_response(create_gateway_timeout_response(
                    &request.method,
                    &request.url,
                    &request.options,
                )?);

                return Ok(());
            }
        }

        let cache_control = parse_cache_control_header(&lines(&headers, "cache-control"));

        let cache_policy = request.cache_policy(status_code, &headers)?;
        let forced_ttl = cache_policy.as_ref().and_then(|policy| policy.get_ttl());

        // a forced TTL stores the response whatever its directives say
        if forced_ttl.is_none()
            && (Some(0) == redirects_max_age
                || !policy.is_server_response_cacheable(
                    status_code,
                    &request.options,
                    &headers,
                    &cache_control,
                ))
        {
            context.passthru(None);

            co.yield_(chunk).await;

            return Ok(());
        }

        // recomputing vary fields in case it changed or for first request
        let mut new_vary_fields = policy.parse_vary_fields(&lines(&headers, "vary"));

        if new_vary_fields.iter().any(|f| f == b"*") {
            context.passthru(None);

            co.yield_(chunk).await;

            return Ok(());
        }

        sort(&mut new_vary_fields);

        if request.vary_fields != new_vary_fields {
            // when no vary fields were stored for this request, there is nothing to replace, and the tag would evict the other variants of the URL
            if request.has_vary_fields {
                policy.invalidate_tags(&[&request.full_url_tag])?;
            }

            *lock(&request.metadata_key) = get_metadata_key(
                &request.request_hash,
                &array(&request.options, "normalized_headers"),
                &new_vary_fields,
            );
        }

        policy.store(
            &request.vary_key,
            &[&request.full_url_tag],
            request.expires_at,
            list(&new_vary_fields),
        )?;

        // Tags depending on the response body are added at isLast(); see below.
        let extra_tags = cache_policy
            .as_ref()
            .map_or_default(|policy| policy.get_tags());
        let mut tags_from_response_resolver = cache_policy
            .as_ref()
            .and_then(|policy| policy.get_body_tag_resolver());

        // Tagging from the body means holding it in memory until the last chunk, which
        // is the caller's decision to make through the "buffer" option. Asking for both
        // is contradictory: the tags are dropped, and saying so out loud matters, the
        // entry would otherwise be stored without the tags meant to invalidate it.
        if tags_from_response_resolver.is_some()
            && !matches!(
                get(&request.options, "buffer"),
                None | Some(Value::Null | Value::Bool(true))
            )
        {
            if let Some(logger) = &policy.logger {
                logger.warning(
                    "Ignoring the tags of \"tagFromBody()\" for \"{method} {url}\": the \"extra.cache_policy\" option needs the \"buffer\" option to be true to read the response body.",
                    psr_log::context(vec![
                        ("method", Value::from(request.method.clone())),
                        ("url", bytes(request.url.clone())),
                    ]),
                );
            }

            tags_from_response_resolver = None;
        }

        let chunk_key = generate_chunk_key()?;
        {
            let mut keys = lock(&request.keys);
            keys.cache_policy = cache_policy;
            keys.tags_from_response_resolver = tags_from_response_resolver;
            keys.extra_tags = extra_tags;
            keys.pending_chunks.clear();
            keys.accumulated_content.clear();
            keys.first_chunk_key = Some(chunk_key.clone());
            keys.chunk_key = Some(chunk_key);
            keys.buffer.clear();
        }

        co.yield_(chunk).await;

        return Ok(());
    }

    let (attempt_tag, first_chunk_key, chunk_key, redirects_max_age, resolver, mut extra_tags) = {
        let keys = lock(&request.keys);
        (
            keys.attempt_tag.clone().unwrap_or_default(),
            keys.first_chunk_key.clone(),
            keys.chunk_key.clone(),
            keys.redirects_max_age,
            keys.tags_from_response_resolver.clone(),
            keys.extra_tags.clone(),
        )
    };
    let Some(chunk_key) = chunk_key else {
        // informational chunks
        co.yield_(chunk).await;

        return Ok(());
    };

    let metadata_key = request.metadata_key();
    let tags: [&[u8]; 3] = [&request.full_url_tag, &metadata_key, &attempt_tag];
    let item = |content: &[u8], next_chunk: Value| {
        let mut data = PhpArray::new();
        data.insert("content", bytes(content));
        data.insert("next_chunk", next_chunk);
        Value::Array(data)
    };

    if chunk.is_last()? {
        let headers = context.get_headers();

        // The last chunk comes before the full body when the response is canceled or destructed, or when the decorated client cancels it, unless there is no body
        let canceled = context.get_info(Some("canceled")).is_truthy()
            || context
                .get_response()
                .get_info(Some("canceled"))
                .is_truthy();

        if canceled
            && "HEAD" != request.method
            && 204 != context.get_status_code()
            && lines(&headers, "content-length")
                .first()
                .is_none_or(|length| b"0" != &length[..])
        {
            policy.invalidate_tags(&[&attempt_tag])?;

            co.yield_(chunk).await;

            return Ok(());
        }

        let mut buffer = std::mem::take(&mut lock(&request.keys).buffer);
        buffer.extend_from_slice(chunk.get_content()?.as_bytes());

        if let Some(resolver) = resolver {
            let (accumulated_content, pending_chunks) = {
                let mut keys = lock(&request.keys);
                keys.accumulated_content.extend_from_slice(&buffer);
                (
                    std::mem::take(&mut keys.accumulated_content),
                    std::mem::take(&mut keys.pending_chunks),
                )
            };
            extra_tags = merge_cache_tags(
                &extra_tags,
                &resolve_cache_tags_from_body(&resolver, &accumulated_content)?,
            );

            for pending in pending_chunks {
                let chunk = accumulated_content
                    .get(pending.offset..pending.offset + pending.length)
                    .unwrap_or_default();
                policy.store(
                    &pending.key,
                    &with_tags(&tags, &extra_tags),
                    request.expires_at,
                    item(chunk, bytes(pending.next_chunk)),
                )?;
            }
        }

        let tags = with_tags(&tags, &extra_tags);
        policy.store(
            &chunk_key,
            &tags,
            request.expires_at,
            item(&buffer, Value::Null),
        )?;

        let response_time = time();
        let corrected_initial_age =
            get_corrected_initial_age(&headers, request.request_time, response_time);
        let max_age = policy.determine_max_age(
            &headers,
            &parse_cache_control_header(&lines(&headers, "cache-control")),
            corrected_initial_age,
            request.request_time,
            response_time,
        );
        let ttl = lock(&request.keys)
            .cache_policy
            .as_ref()
            .and_then(|policy| policy.get_ttl());
        let max_age = ttl.or_else(|| max_age.map(|max_age| limit(max_age, redirects_max_age)));
        let mut metadata = PhpArray::new();
        metadata.insert("status_code", Value::Int(context.get_status_code()));
        metadata.insert(
            "headers",
            Value::Array(filter_storable_headers(&headers, None)),
        );
        metadata.insert("initial_age", Value::Int(corrected_initial_age));
        metadata.insert("stored_at", Value::Int(response_time));
        metadata.insert("expires_at", calculate_expires_at(max_age));
        metadata.insert("next_chunk", first_chunk_key.map_or(Value::Null, bytes));
        metadata.insert("cache_tags", list(&extra_tags));
        metadata.insert("forced_ttl", Value::Bool(ttl.is_some()));
        policy.store(
            &metadata_key,
            &tags,
            request.expires_at,
            Value::Array(metadata),
        )?;

        co.yield_(chunk).await;

        return Ok(());
    }

    // the number of cache items must not depend on how the server chunks the body
    let buffer = {
        let piece = chunk.get_content()?;
        let mut keys = lock(&request.keys);
        keys.buffer.extend_from_slice(piece.as_bytes());
        (keys.buffer.len() >= CHUNK_SIZE).then(|| std::mem::take(&mut keys.buffer))
    };
    let Some(buffer) = buffer else {
        co.yield_(chunk).await;

        return Ok(());
    };

    let next_chunk_key = generate_chunk_key()?;
    if resolver.is_some() {
        // chunk contents are sliced back out of the accumulated content at flush
        // time, so the body is only held once in memory
        let mut keys = lock(&request.keys);
        let offset = keys.accumulated_content.len();
        keys.pending_chunks.push(PendingChunk {
            key: chunk_key,
            offset,
            length: buffer.len(),
            next_chunk: next_chunk_key.clone(),
        });
        keys.accumulated_content.extend_from_slice(&buffer);
    } else {
        policy.store(
            &chunk_key,
            &with_tags(&tags, &extra_tags),
            request.expires_at,
            item(&buffer, bytes(next_chunk_key.clone())),
        )?;
    }
    lock(&request.keys).chunk_key = Some(next_chunk_key);

    co.yield_(chunk).await;

    Ok(())
}

impl<C, T> HttpClientInterface for CachingHttpClient<C, T>
where
    C: HttpClientInterface + 'static,
    T: TagAwareCacheInterface + 'static,
    T::Item: ItemInterface,
{
    fn class_name(&self) -> &str {
        CLASS
    }

    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response> {
        self.do_request(method, url, &options)
    }

    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        self.streamer.stream_responses(responses, timeout)
    }

    fn with_options(&self, mut options: PhpArray) -> Result<Self> {
        // "auth_ntlm" is for curl only, but caching needs it like the other credentials
        let known = symfony_http_client_contracts::options_defaults();
        let mut default_options: PhpArray = options
            .iter()
            .filter(|(name, _)| {
                known.contains_key(name)
                    || CREDENTIAL_OPTIONS
                        .iter()
                        .any(|o| key_bytes(name) == o.as_bytes())
            })
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect();
        // Base URIs for RetryableHttpClient replace the base URI, but only the decorated client can use them
        if matches!(get(&default_options, "base_uri"), Some(Value::Array(_))) {
            default_options.insert("base_uri", Value::Null);
        }

        let mut defaults = self.trait_.merge_default_options(
            default_options.clone(),
            &self.default_options,
            true,
        )?;
        let configured_options =
            self.trait_
                .merge_default_options(default_options, &self.configured_options, true)?;
        let query = merge_default_query(&query_of(&defaults), &query_of(&self.default_options))?;
        defaults.insert("query", Value::Array(query));

        // Requests are forwarded with the body computed from the "json" option, so the decorated client must not get it
        options.remove(&Key::from("json"));

        Ok(Self {
            streamer: Arc::new(self.streamer.with_options(options)?),
            policy: Arc::clone(&self.policy),
            default_options: defaults,
            configured_options,
            max_ttl: self.max_ttl,
            trait_: HttpClientTrait::new(CLASS),
        })
    }

    /// `reset()`.
    fn reset(&self) {
        self.streamer.reset();
    }

    /// `reset(true)`.
    fn shutdown(&self) {
        self.streamer.shutdown();
    }
}

impl<C, T> CachingHttpClient<C, T> {
    /// `CachingHttpClient::class`.
    pub const CLASS: &'static str = CLASS;
}

/// `$data['forced_ttl'] ?? false`: whether `CachePolicy::expiresAfter()`
/// set the freshness of the entry.
fn is_forced(data: &PhpArray) -> bool {
    get(data, "forced_ttl").is_some_and(Value::is_truthy)
}
