//! What the tests of the OIDC and OAuth 2.0 classes share: keys, signed
//! tokens and mock responses.
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_security_http::access_token::oidc::jose::{
    AlgorithmManager, Es256, Jwk, JwsBuilder, SignatureAlgorithm, base64url_decode,
    base64url_encode,
};
use php2rs_rustfony_security_http::access_token::oidc::oidc_token_handler::{
    DiscoveryCache, DiscoveryResult, ExpiringItem,
};
use php2rs_rustfony_security_http::oidc::{OidcDiscovery, OidcDiscoveryOptions};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Throwable, Ttl};
use symfony_cache::ArrayAdapter;
use symfony_clock::{MockClock, PsrClockInterface};
use symfony_http_client::contracts::HttpClientInterface;
use symfony_http_client::mock_http_client::{FactoryItem, MockHttpClient, ResponseFactory};
use symfony_http_client::response::json_mock_response::JsonMockResponse;
use symfony_http_client::response::mock_response::MockResponse;
use symfony_security_core::Error;

/// `new AlgorithmManager([new ES256()])`.
pub fn es256() -> AlgorithmManager {
    AlgorithmManager::new(vec![Arc::new(Es256)])
}

/// A P-256 key pair. Tip: use <https://mkjwk.org/> to generate a JWK.
pub fn ec_jwk() -> Jwk {
    Jwk::new(php_array![
        "kty" => "EC",
        "crv" => "P-256",
        "x" => "0QEAsI1wGI-dmYatdUZoWSRWggLEpyzopuhwk-YUnA4",
        "y" => "KYl-qyZ26HobuYwlQh-r0iHX61thfP82qqEku7i0woo",
        "d" => "iA_TV2zvftni_9aFAQwFO_9aypfJFCSpcCyevDvz220",
    ])
    .unwrap()
}

/// Another P-256 key pair.
pub fn other_ec_jwk() -> Jwk {
    Jwk::new(php_array![
        "kty" => "EC",
        "crv" => "P-256",
        "x" => "FtgMtrsKDboRO-Zo0XC7tDJTATHVmwuf9GK409kkars",
        "y" => "rWDE0ERU2SfwGYCo1DWWdgFEbZ0MiAXLRBBOzBgs_jY",
        "d" => "4G7bRIiKih0qrFxc0dtvkHUll19tTyctoCR3eIbOrO0",
    ])
    .unwrap()
}

/// `$extra + $key->all()` without its private part.
pub fn public_key(key: &Jwk, extra: &PhpArray) -> PhpArray {
    let mut data = key.all().clone();
    data.remove(&Key::from("d"));
    for (name, value) in extra {
        data.insert(name.clone(), value.clone());
    }
    data
}

/// `$array` with the entries of `$changes`: a `null` stays a `null`.
pub fn merge(array: &PhpArray, changes: &PhpArray) -> PhpArray {
    let mut merged = array.clone();
    for (key, value) in changes {
        merged.insert(key.clone(), value.clone());
    }
    merged
}

/// `$array` without `$key`.
pub fn without(array: &PhpArray, key: &str) -> PhpArray {
    let mut array = array.clone();
    array.remove(&Key::from(key));
    array
}

/// `$array[$key] ?? null`.
pub fn at(array: &PhpArray, key: &str) -> Value {
    array.get(&Key::from(key)).cloned().unwrap_or(Value::Null)
}

/// `json_encode($value)`.
pub fn json(value: &PhpArray) -> String {
    php2rs_compatibility_tools::value::json::encode(&Value::Array(value.clone()), 0, 512)
        .unwrap()
        .json
        .unwrap()
}

/// A compact JWS of `$payload`, signed by `$key` with `$algorithms`.
pub fn sign(payload: &str, header: PhpArray, key: &Jwk, algorithms: AlgorithmManager) -> String {
    JwsBuilder::new(algorithms)
        .with_payload(payload)
        .sign(key, header)
        .unwrap()
        .serialize()
}

/// `$e instanceof $class`, also for the exceptions of the Security
/// component (the kernel knows them when `SecurityBundle` is there).
pub fn instance_of(e: &(dyn std::error::Error + 'static), class: &str) -> bool {
    e.downcast_ref::<Error>().map_or_else(
        || symfony_http_kernel::exception::instance_of(e, class),
        |error| error.is_a(&format!("\\{class}")),
    )
}

/// `new JsonMockResponse($body)`.
pub fn json_response(body: PhpArray) -> Arc<MockResponse> {
    json_response_with(body, PhpArray::new())
}

/// `new JsonMockResponse($body, $info)`.
pub fn json_response_with(body: PhpArray, info: PhpArray) -> Arc<MockResponse> {
    JsonMockResponse::new(&Value::Array(body), info).unwrap()
}

/// `new MockHttpClient($responses, $baseUri)`.
pub fn client(responses: Vec<Arc<MockResponse>>, base_uri: Option<&str>) -> Arc<MockHttpClient> {
    Arc::new(MockHttpClient::new(
        ResponseFactory::sequence(
            responses
                .into_iter()
                .map(FactoryItem::from)
                .collect::<Vec<_>>(),
        ),
        base_uri.or(Some("https://example.com")),
    ))
}

/// One request that a [`Recorder`] saw.
#[derive(Clone, Debug)]
pub struct Recorded {
    pub method: String,
    pub url: String,
    pub options: PhpArray,
}

impl Recorded {
    /// `$options['normalized_headers'][$name][0] ?? null`.
    pub fn header(&self, name: &str) -> Option<String> {
        let Value::Array(headers) = at(&self.options, "normalized_headers") else {
            return None;
        };
        let Value::Array(lines) = at(&headers, name) else {
            return None;
        };
        lines
            .iter()
            .next()
            .and_then(|(_, line)| line.to_php_string())
            .map(|line| line.to_string_lossy().into_owned())
    }

    /// `parse_str($options['body'], $body)`.
    pub fn body(&self) -> PhpArray {
        let body = at(&self.options, "body");
        php2rs_compatibility_tools::value::vars::parse_str(body.to_php_string().unwrap().as_bytes())
    }
}

/// The requests of a mock client, in order.
#[derive(Clone, Default)]
pub struct Recorder(Arc<Mutex<Vec<Recorded>>>);

impl Recorder {
    /// The requests so far.
    pub fn requests(&self) -> Vec<Recorded> {
        self.0.lock().unwrap().clone()
    }

    /// Their URLs.
    pub fn urls(&self) -> Vec<String> {
        self.requests().into_iter().map(|r| r.url).collect()
    }

    /// How many URLs contain `$part`.
    pub fn count(&self, part: &str) -> usize {
        self.urls().iter().filter(|url| url.contains(part)).count()
    }

    /// `new MockHttpClient(function (...) { ... }, $baseUri)`, whose
    /// requests this recorder keeps.
    pub fn client(
        &self,
        base_uri: Option<&str>,
        respond: impl Fn(&Recorded) -> Arc<MockResponse> + Send + Sync + 'static,
    ) -> Arc<MockHttpClient> {
        let recorder = self.clone();
        Arc::new(MockHttpClient::new(
            ResponseFactory::callback(move |method: &str, url: &[u8], options: &PhpArray| {
                let request = Recorded {
                    method: method.to_owned(),
                    url: String::from_utf8_lossy(url).into_owned(),
                    options: options.clone(),
                };
                recorder.0.lock().unwrap().push(request.clone());
                Ok(respond(&request).into())
            }),
            base_uri.or(Some("https://example.com")),
        ))
    }
}

/// The client as the `HttpClientInterface` of a constructor.
pub fn shared(client: &Arc<MockHttpClient>) -> Arc<dyn HttpClientInterface> {
    Arc::clone(client) as Arc<dyn HttpClientInterface>
}

/// The pool as the `CacheInterface` of a discovery.
pub fn discovery_cache(cache: &Arc<ArrayAdapter>) -> Arc<dyn DiscoveryCache> {
    Arc::clone(cache) as Arc<dyn DiscoveryCache>
}

/// The key pair that the `DPoP` and client assertion tests call foreign.
pub fn foreign_ec_jwk() -> Jwk {
    Jwk::new(php_array![
        "kty" => "EC",
        "crv" => "P-256",
        "x" => "N1aUu8Pd2WdClkpCQ4QCPnGjYe_bTmDgEaSoxy5LhTw",
        "y" => "Yr1v-tCNxE8QgAGlartrJAi343bI8VlAaNvgCOp8Azs",
        "d" => "lLB9Zb0-ZBKkqfBiS0-XzRqTZ2Nl_SN7-Wd1oA5dLzM",
    ])
    .unwrap()
}

/// `$part` of a compact JWS, decoded: `0` is the header, `1` the payload.
fn jws_part(jws: &str, part: usize) -> PhpArray {
    let json = base64url_decode(jws.split('.').nth(part).unwrap().as_bytes()).unwrap();
    match php2rs_compatibility_tools::value::json::decode_assoc(&json, 512, false) {
        Ok(Value::Array(values)) => values,
        other => panic!("a JSON object, got {other:?}"),
    }
}

/// `decodeHeader($jws)`.
pub fn decode_header(jws: &str) -> PhpArray {
    jws_part(jws, 0)
}

/// `decodePayload($jws)`.
pub fn decode_payload(jws: &str) -> PhpArray {
    jws_part(jws, 1)
}

/// `(new ES256())->verify($key, $header.'.'.$payload, $signature)`, for any
/// `$algorithm`.
pub fn verifies(algorithm: &dyn SignatureAlgorithm, key: &Jwk, jws: &str) -> bool {
    let (input, signature) = jws.rsplit_once('.').unwrap();
    let signature = base64url_decode(signature.as_bytes()).unwrap();
    algorithm.verify(key, input.as_bytes(), &signature).unwrap()
}

/// `$array[$key]`, an array.
pub fn array_at(array: &PhpArray, key: &str) -> PhpArray {
    match at(array, key) {
        Value::Array(values) => values,
        other => panic!("an array at {key}, got {other:?}"),
    }
}

/// `$array[$key]`, a string.
pub fn string_at(array: &PhpArray, key: &str) -> String {
    match at(array, key) {
        Value::String(value) => value.to_string_lossy().into_owned(),
        other => panic!("a string at {key}, got {other:?}"),
    }
}

/// `strtotime($text)`.
pub fn timestamp(text: &str) -> i64 {
    MockClock::new(text, None).unwrap().now().get_timestamp()
}

/// `new MockClock($now)`, as the clock of a constructor.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the constructors take an optional argument"
)]
pub fn mock_clock(now: &str) -> Option<Arc<dyn PsrClockInterface>> {
    Some(Arc::new(MockClock::new(now, None).unwrap()))
}

/// The discovery of a provider that announces `$announced_issuer`.
pub fn issuer_discovery(announced_issuer: &str) -> Arc<OidcDiscovery> {
    Arc::new(OidcDiscovery::new(
        shared(&client(
            vec![json_response(php_array!["issuer" => announced_issuer])],
            None,
        )),
        Arc::new(ArrayAdapter::default()),
        OidcDiscoveryOptions {
            open_id_configuration_url:
                "https://provider.example.com/.well-known/openid-configuration".to_owned(),
            issuer: Some("https://provider.example.com".to_owned()),
            ..OidcDiscoveryOptions::default()
        },
    ))
}

/// The discovery of a provider that announces `$configuration`.
pub fn provider_discovery(configuration: PhpArray) -> Arc<OidcDiscovery> {
    discovery_over(&client(vec![json_response(configuration)], None))
}

/// A discovery whose HTTP client has no response: the test fails when the
/// document is fetched.
pub fn never_queried_discovery() -> Arc<OidcDiscovery> {
    discovery_over(&Recorder::default().client(None, |request| {
        panic!("The discovery document must not be fetched: {request:?}")
    }))
}

/// The discovery of `https://provider.example.com`, over `$client`.
pub fn discovery_over(client: &Arc<MockHttpClient>) -> Arc<OidcDiscovery> {
    Arc::new(OidcDiscovery::new(
        shared(client),
        Arc::new(ArrayAdapter::default()),
        OidcDiscoveryOptions {
            open_id_configuration_url:
                "https://provider.example.com/.well-known/openid-configuration".to_owned(),
            ..OidcDiscoveryOptions::default()
        },
    ))
}

/// `$array`, without its `null` values.
pub fn filter_null(array: &PhpArray) -> PhpArray {
    array
        .iter()
        .filter(|(_, value)| !value.is_null())
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

/// `$this->createStub(CacheItemInterface::class)`, which keeps the
/// `expiresAfter()` it is given.
#[derive(Clone, Default)]
pub struct StubItem {
    expires_after: Option<Ttl>,
}

impl CacheItemInterface for StubItem {
    fn get_key(&self) -> &[u8] {
        b""
    }

    fn get(&self) -> Value {
        Value::Null
    }

    fn is_hit(&self) -> bool {
        false
    }

    fn set(&mut self, _: Value) -> &mut Self {
        self
    }

    fn expires_at(&mut self, _: Option<&DateTimeImmutable>) -> &mut Self {
        self
    }

    fn expires_after(&mut self, time: Option<Ttl>) -> &mut Self {
        self.expires_after = time;
        self
    }
}

/// `$this->createStub(CacheItemPoolInterface::class)`, whose `save()` gives
/// `saves` and keeps the item, and whose `hasItem()` calls are counted.
#[derive(Clone)]
pub struct StubPool {
    saves: bool,
    saved: Arc<Mutex<Vec<StubItem>>>,
    lookups: Arc<Mutex<usize>>,
}

impl StubPool {
    pub fn new(saves: bool) -> Self {
        Self {
            saves,
            saved: Arc::default(),
            lookups: Arc::default(),
        }
    }

    /// What `expiresAfter()` of each saved item got.
    pub fn expirations(&self) -> Vec<Option<Ttl>> {
        self.saved
            .lock()
            .unwrap()
            .iter()
            .map(|item| item.expires_after)
            .collect()
    }

    /// How many times `hasItem()` was called.
    pub fn lookups(&self) -> usize {
        *self.lookups.lock().unwrap()
    }
}

impl CacheItemPoolInterface for StubPool {
    type Item = StubItem;

    fn get_item(&self, _: &[u8]) -> Result<StubItem, Throwable> {
        Ok(StubItem::default())
    }

    fn get_items(&self, _: &[&[u8]]) -> Result<Vec<StubItem>, Throwable> {
        Ok(Vec::new())
    }

    fn has_item(&self, _: &[u8]) -> Result<bool, Throwable> {
        *self.lookups.lock().unwrap() += 1;
        Ok(false)
    }

    fn clear(&self) -> bool {
        false
    }

    fn delete_item(&self, _: &[u8]) -> Result<bool, Throwable> {
        Ok(false)
    }

    fn delete_items(&self, _: &[&[u8]]) -> Result<bool, Throwable> {
        Ok(false)
    }

    fn save(&self, item: &StubItem) -> bool {
        self.saved.lock().unwrap().push(item.clone());
        self.saves
    }

    fn save_deferred(&self, _: &StubItem) -> bool {
        false
    }

    fn commit(&self) -> bool {
        false
    }
}

/// `$this->createMock(ItemInterface::class)`: keeps what `expiresAfter()`
/// gets.
#[derive(Default)]
pub struct MockItem {
    pub expires_after: Vec<i64>,
}

impl ExpiringItem for MockItem {
    fn expires_after(&mut self, seconds: i64) {
        self.expires_after.push(seconds);
    }

    fn expires_at(&mut self, _: f64) {}

    fn expiry(&self) -> Option<f64> {
        None
    }
}

/// `$this->createStub(CacheInterface::class)`: `get()` gives a value, or
/// runs the callback each time and stores nothing. `get()` with the beta
/// `INF` always runs it.
#[derive(Default)]
pub struct StubCache {
    value: Option<Value>,
    item: Mutex<MockItem>,
    keys: Mutex<Vec<String>>,
}

impl StubCache {
    /// `get()` gives the value.
    pub fn returning(value: PhpArray) -> Arc<Self> {
        Self::returning_value(Value::Array(value))
    }

    /// As [`Self::returning`], for a value that is not an array.
    pub fn returning_value(value: Value) -> Arc<Self> {
        Arc::new(Self {
            value: Some(value),
            ..Self::default()
        })
    }

    /// What `expiresAfter()` of the item got.
    pub fn expirations(&self) -> Vec<i64> {
        self.item.lock().unwrap().expires_after.clone()
    }

    /// The keys that `get()` got.
    pub fn keys(&self) -> Vec<String> {
        self.keys.lock().unwrap().clone()
    }
}

impl DiscoveryCache for StubCache {
    fn get(
        &self,
        key: &[u8],
        callback: &mut dyn FnMut(&mut dyn ExpiringItem, &mut bool) -> DiscoveryResult,
    ) -> DiscoveryResult {
        self.keys
            .lock()
            .unwrap()
            .push(String::from_utf8_lossy(key).into_owned());
        match &self.value {
            Some(value) => Ok(value.clone()),
            None => self.refresh(key, callback),
        }
    }

    fn refresh(
        &self,
        _: &[u8],
        callback: &mut dyn FnMut(&mut dyn ExpiringItem, &mut bool) -> DiscoveryResult,
    ) -> DiscoveryResult {
        callback(&mut *self.item.lock().unwrap(), &mut true)
    }

    fn delete(&self, _: &[u8]) -> Result<bool, Throwable> {
        Ok(true)
    }
}

/// The public part of [`ec_jwk`], as a provider publishes it.
pub fn published_jwk() -> PhpArray {
    public_key(
        &ec_jwk(),
        &php_array!["kid" => "signing-key", "use" => "sig", "alg" => "ES256"],
    )
}

/// The key set of a provider.
pub fn jwks_response(keys: PhpArray) -> Arc<MockResponse> {
    json_response(php_array!["keys" => keys])
}

/// A JWS whose signature nothing verifies.
pub fn fake_jws(header: &PhpArray, claims: &PhpArray, signature: &str) -> String {
    [&json(header), &json(claims), signature]
        .map(|part| base64url_encode(part.as_bytes()))
        .join(".")
}
