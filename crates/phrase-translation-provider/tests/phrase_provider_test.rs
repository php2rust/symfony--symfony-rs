//! PhraseProviderTest.php. The mocked cache pool, cache item, loader,
//! dumper and logger record their calls, as PHPUnit's `expects()` checks
//! them; the stubs answer what PHPUnit's stubs answer (a miss, `null`, an
//! empty string).
//!
//! Upstream: symfony/phrase-translation-provider Tests/PhraseProviderTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use php2rs_rustfony_phrase_translation_provider::PhraseProvider;
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Throwable, Ttl};
use psr_log::{Context, LogLevel, LoggerInterface, NullLogger};
use rstest::rstest;
use symfony_http_client::http_client_trait::{BodyCallback, merge_query_string};
use symfony_http_client::mock_http_client::FactoryFn;
use symfony_http_client::{
    FactoryItem, HttpClientInterface, JsonMockResponse, MockHttpClient, MockResponse, Response,
    ResponseFactory, Returned,
};
use symfony_translation::dumper::{FileDumper, XliffFileDumper};
use symfony_translation::exception::Error;
use symfony_translation::loader::{LoaderInterface, XliffFileLoader};
use symfony_translation::message_catalogue::MessageCatalogue;
use symfony_translation::provider::ProviderInterface;
use symfony_translation::translator_bag::{TranslatorBag, TranslatorBagInterface};

const PROVIDER_EXCEPTION: &str = "Symfony\\Component\\Translation\\Exception\\ProviderException";
const INVALID_RESOURCE: &str =
    "Symfony\\Component\\Translation\\Exception\\InvalidResourceException";
const BASE_URI: &str = "https://api.phrase.com/api/v2/projects/1/";
const ETAG: &str = "W/\"625d11cf081b1697cbc216edf6ebb13c\"";
const MODIFIED: &str = "Wed, 28 Dec 2022 13:16:45 GMT";
const DE_ID: &str = "5fea6ed5c21767730918a9400e420832";
const EN_GB_ID: &str = "13604ec993beefcdaba732812cdb828c";
const NL_ID: &str = "zWlsCvkeSK0EBgBVmGpZ4cySWbQ0s1Dk4";

// ---------------------------------------------------------------------
// Mocks.

/// What the mocked cache items and pool record.
#[derive(Default)]
struct CacheCalls {
    get_item: Mutex<Vec<Vec<u8>>>,
    is_hit: AtomicUsize,
    get: AtomicUsize,
    set: Mutex<Vec<Value>>,
    save: AtomicUsize,
}

/// `$this->createMock(CacheItemInterface::class)`.
struct MockItem {
    calls: Arc<CacheCalls>,
    hit: bool,
    value: Value,
    key: Vec<u8>,
}

impl CacheItemInterface for MockItem {
    fn get_key(&self) -> &[u8] {
        &self.key
    }

    fn get(&self) -> Value {
        self.calls.get.fetch_add(1, Ordering::SeqCst);
        self.value.clone()
    }

    fn is_hit(&self) -> bool {
        self.calls.is_hit.fetch_add(1, Ordering::SeqCst);
        self.hit
    }

    fn set(&mut self, value: Value) -> &mut Self {
        self.calls.set.lock().unwrap().push(value);
        self
    }

    fn expires_at(&mut self, _expiration: Option<&DateTimeImmutable>) -> &mut Self {
        self
    }

    fn expires_after(&mut self, _time: Option<Ttl>) -> &mut Self {
        self
    }
}

/// `$this->createMock(CacheItemPoolInterface::class)`: `getItem()`
/// answers an item with `hit` and `value`.
struct MockPool {
    calls: Arc<CacheCalls>,
    hit: bool,
    value: Value,
}

impl MockPool {
    /// The stub: a miss whose value is `null`.
    fn stub() -> Arc<Self> {
        Self::new(false, Value::Null)
    }

    fn new(hit: bool, value: Value) -> Arc<Self> {
        Arc::new(Self {
            calls: Arc::default(),
            hit,
            value,
        })
    }
}

impl CacheItemPoolInterface for MockPool {
    type Item = MockItem;

    fn get_item(&self, key: &[u8]) -> Result<MockItem, Throwable> {
        self.calls.get_item.lock().unwrap().push(key.to_vec());
        Ok(MockItem {
            calls: Arc::clone(&self.calls),
            hit: self.hit,
            value: self.value.clone(),
            key: key.to_vec(),
        })
    }

    fn get_items(&self, _keys: &[&[u8]]) -> Result<Vec<MockItem>, Throwable> {
        panic!("getItems() is not expected");
    }

    fn has_item(&self, _key: &[u8]) -> Result<bool, Throwable> {
        panic!("hasItem() is not expected");
    }

    fn clear(&self) -> bool {
        false
    }

    fn delete_item(&self, _key: &[u8]) -> Result<bool, Throwable> {
        Ok(false)
    }

    fn delete_items(&self, _keys: &[&[u8]]) -> Result<bool, Throwable> {
        Ok(false)
    }

    fn save(&self, _item: &MockItem) -> bool {
        self.calls.save.fetch_add(1, Ordering::SeqCst);
        false
    }

    fn save_deferred(&self, _item: &MockItem) -> bool {
        false
    }

    fn commit(&self) -> bool {
        false
    }
}

/// `$this->createMock(LoaderInterface::class)`: `load()` answers the
/// given catalogue, or an empty one of the locale (the stub).
#[derive(Default)]
struct MockLoader {
    catalogue: Option<MessageCatalogue>,
    calls: AtomicUsize,
}

impl MockLoader {
    fn returning(catalogue: MessageCatalogue) -> Arc<Self> {
        Arc::new(Self {
            catalogue: Some(catalogue),
            calls: AtomicUsize::new(0),
        })
    }
}

impl LoaderInterface for MockLoader {
    fn load(
        &self,
        _resource: &[u8],
        locale: &[u8],
        _domain: &[u8],
    ) -> Result<MessageCatalogue, Error> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.catalogue.clone().unwrap_or_else(|| {
            MessageCatalogue::new(String::from_utf8_lossy(locale).as_ref(), PhpArray::new())
        }))
    }
}

/// `$this->createStub(XliffFileDumper::class)`: `formatCatalogue()` is
/// `''`.
struct StubDumper;

impl FileDumper for StubDumper {
    fn format_catalogue(
        &self,
        _messages: &MessageCatalogue,
        _domain: &[u8],
        _options: &PhpArray,
    ) -> Result<Vec<u8>, Error> {
        Ok(Vec::new())
    }

    fn get_extension(&self) -> &'static str {
        "xlf"
    }

    fn relative_path_template(&self) -> &str {
        symfony_translation::dumper::file_dumper::DEFAULT_RELATIVE_PATH_TEMPLATE
    }
}

/// `$this->createMock(LoggerInterface::class)`: the calls, by level.
#[derive(Default)]
struct RecordingLogger(Mutex<Vec<(LogLevel, String)>>);

impl RecordingLogger {
    fn errors(&self) -> Vec<String> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .filter(|(l, _)| *l == LogLevel::Error)
            .map(|(_, m)| m.clone())
            .collect()
    }
}

impl LoggerInterface for RecordingLogger {
    fn log(&self, level: LogLevel, message: &str, _context: Context) {
        self.0.lock().unwrap().push((level, message.to_owned()));
    }
}

// ---------------------------------------------------------------------
// The test case.

/// The test case's collaborators, as its `get*()` methods create them.
struct TestCase {
    logger: Arc<dyn LoggerInterface>,
    loader: Arc<dyn LoaderInterface>,
    dumper: Arc<dyn FileDumper>,
    cache: Arc<MockPool>,
}

impl Default for TestCase {
    fn default() -> Self {
        Self {
            logger: Arc::new(NullLogger),
            loader: Arc::new(MockLoader::default()),
            dumper: Arc::new(StubDumper),
            cache: MockPool::stub(),
        }
    }
}

/// `getReadConfig()`.
fn read_config() -> PhpArray {
    let mut format_options = PhpArray::new();
    format_options.insert("enclose_in_cdata", Value::from("1"));
    let mut config = PhpArray::new();
    config.insert("file_format", Value::from("symfony_xliff"));
    config.insert("include_empty_translations", Value::from("1"));
    config.insert("tags", Value::Array(PhpArray::new()));
    config.insert("format_options", Value::Array(format_options));
    config
}

/// `getWriteConfig()`.
fn write_config() -> PhpArray {
    let mut config = PhpArray::new();
    config.insert("file_format", Value::from("symfony_xliff"));
    config.insert("update_translations", Value::from("1"));
    config.insert("tags", Value::from("messages"));
    config.insert("locale_id", Value::from("en_GB"));
    config
}

impl TestCase {
    /// `createProvider($httpClient, $endpoint, $dumper,
    /// $isFallbackLocaleEnabled)`.
    fn create_provider(
        &self,
        http_client: Option<Arc<MockHttpClient>>,
        endpoint: Option<&str>,
        dumper: Option<Arc<dyn FileDumper>>,
        is_fallback_locale_enabled: bool,
    ) -> PhraseProvider<MockPool> {
        PhraseProvider::new(
            http_client
                .unwrap_or_else(|| Arc::new(MockHttpClient::new(ResponseFactory::None, None))),
            Arc::clone(&self.logger),
            Arc::clone(&self.loader),
            dumper.unwrap_or_else(|| Arc::clone(&self.dumper)),
            Arc::clone(&self.cache),
            "en_GB",
            endpoint.unwrap_or("api.phrase.com"),
            read_config(),
            write_config(),
            is_fallback_locale_enabled,
        )
    }
}

/// `(new MockHttpClient($responses))->withOptions(['base_uri' => ...,
/// 'headers' => [...]])`.
fn client(responses: Vec<FactoryItem>) -> Arc<MockHttpClient> {
    let mut headers = PhpArray::new();
    headers.insert("Authorization", Value::from("token API_TOKEN"));
    headers.insert("User-Agent", Value::from("myProject"));
    let mut options = PhpArray::new();
    options.insert("base_uri", Value::from(BASE_URI));
    options.insert("headers", Value::Array(headers));
    Arc::new(
        MockHttpClient::with_factory(ResponseFactory::sequence(responses))
            .with_options(options)
            .unwrap(),
    )
}

fn callback(f: impl Fn(&str, &str, &PhpArray) -> Response + Send + Sync + 'static) -> FactoryItem {
    let f: FactoryFn = Arc::new(move |method, url, options| {
        Ok(Returned::Response(f(
            method,
            &String::from_utf8_lossy(url),
            options,
        )))
    });
    FactoryItem::Callback(f)
}

fn decode(json: &str) -> Value {
    php2rs_compatibility_tools::value::json::decode_assoc(json.as_bytes(), 512, false).unwrap()
}

fn info(code: i64, headers: &[(&str, &str)]) -> PhpArray {
    let mut info = PhpArray::new();
    info.insert("http_code", Value::Int(code));
    if !headers.is_empty() {
        let mut response_headers = PhpArray::new();
        for (name, value) in headers {
            response_headers.insert(*name, Value::from(*value));
        }
        info.insert("response_headers", Value::Array(response_headers));
    }
    info
}

/// `new JsonMockResponse($json, $info)`.
fn json_response(json: &str, info: PhpArray) -> Response {
    JsonMockResponse::new(&decode(json), info).unwrap()
}

fn text(value: &Value) -> String {
    String::from_utf8_lossy(value.to_php_string().unwrap().as_bytes()).into_owned()
}

fn option<'a>(options: &'a PhpArray, name: &str) -> &'a Value {
    options.get(&Key::from(name)).unwrap()
}

fn at<'a>(value: &'a Value, key: &str) -> &'a Value {
    value.as_array().unwrap().get(&Key::from(key)).unwrap()
}

/// `$options['headers']`, the list of header lines.
fn header_lines(options: &PhpArray) -> Vec<String> {
    option(options, "headers")
        .as_array()
        .unwrap()
        .values()
        .map(text)
        .collect()
}

/// `$options['normalized_headers']` has `$name`.
fn has_normalized_header(options: &PhpArray, name: &str) -> bool {
    option(options, "normalized_headers")
        .as_array()
        .unwrap()
        .get(&Key::from(name))
        .is_some()
}

/// The `$query` of `getDownloadLocaleResponseMock()`.
fn download_query(domain: &str, fallback_locale_id: Option<&str>) -> PhpArray {
    let mut query = read_config();
    query.insert("tags", Value::from(domain));
    if let Some(fallback_locale_id) = fallback_locale_id {
        query.insert("fallback_locale_id", Value::from(fallback_locale_id));
    }
    query
}

/// `$this->mergeQueryString(null, $query, true)`.
fn query_string(query: &PhpArray) -> String {
    String::from_utf8(merge_query_string(None, query, true).unwrap().unwrap()).unwrap()
}

fn download_url(locale_id: &str, query: &PhpArray) -> String {
    format!(
        "{BASE_URI}locales/{locale_id}/download?{}",
        query_string(query)
    )
}

/// `getDownloadLocaleResponseMock($domain, $localeId, $responseContent)`.
fn download_locale(domain: &str, locale_id: &str, response_content: &str) -> FactoryItem {
    let query = download_query(domain, None);
    let url = download_url(locale_id, &query);
    let response_content = response_content.to_owned();
    callback(move |method, u, options| {
        assert_eq!(method, "GET");
        assert_eq!(u, url);
        assert!(Value::Array(query.clone()).identical(option(options, "query")));

        MockResponse::new(
            response_content.as_str(),
            info(200, &[("ETag", ETAG), ("Last-Modified", MODIFIED)]),
        )
    })
}

const DEFAULT_LOCALES: &str = r#"[
    {"id": "5fea6ed5c21767730918a9400e420832", "name": "de", "code": "de", "fallback_locale": null},
    {"id": "13604ec993beefcdaba732812cdb828c", "name": "en-GB", "code": "en-GB",
     "fallback_locale": {"id": "5fea6ed5c21767730918a9400e420832", "name": "de", "code": "de"}}
]"#;

/// `getInitLocaleResponseMock($phraseLocales)`.
fn init_locales(phrase_locales: Option<&'static str>) -> FactoryItem {
    callback(move |method, url, _| {
        assert_eq!(method, "GET");
        assert_eq!(url, format!("{BASE_URI}locales?per_page=100&page=1"));

        json_response(phrase_locales.unwrap_or(DEFAULT_LOCALES), PhpArray::new())
    })
}

/// The pieces of a `BodyCallback` body, as `$options['body']()` gives
/// them.
struct Body<'a>(&'a BodyCallback);

impl Body<'_> {
    fn next(&self) -> String {
        String::from_utf8(self.0.read(16_384).unwrap()).unwrap()
    }
}

fn body_callback(options: &PhpArray) -> &BodyCallback {
    option(options, "body")
        .as_object()
        .and_then(|o| o.downcast_ref::<BodyCallback>())
        .unwrap()
}

/// `getUploadResponseMock($localeId)`.
fn upload(locale_id: &'static str) -> FactoryItem {
    callback(move |method, url, options| {
        assert_eq!(method, "POST");
        assert_eq!(url, format!("{BASE_URI}uploads"));

        let body = Body(body_callback(options));
        let mut tested = false;
        loop {
            let part = body.next();
            if part.contains("name=\"locale_id\"") {
                body.next();
                assert_eq!(body.next(), locale_id);
                tested = true;
            }
            if part.is_empty() {
                break;
            }
        }
        assert!(tested);

        MockResponse::new("success", info(201, &[]))
    })
}

/// A provider error answer with the rate limit headers.
fn provider_error(status_code: i64) -> FactoryItem {
    let mut headers = PhpArray::new();
    headers.insert(
        "x-rate-limit-limit",
        Value::Array(PhpArray::list([Value::from("1000")])),
    );
    headers.insert(
        "x-rate-limit-reset",
        Value::Array(PhpArray::list([Value::from("60")])),
    );
    let mut info = PhpArray::new();
    info.insert("http_code", Value::Int(status_code));
    info.insert("response_headers", Value::Array(headers));
    FactoryItem::Response(MockResponse::new("provider error", info))
}

fn assert_thrown<T: std::fmt::Debug>(result: Result<T, Thrown>, class: &str, message: &str) {
    let thrown = result.unwrap_err();
    assert_eq!(thrown.class, class);
    assert_eq!(thrown.code, 0);
    assert!(
        String::from_utf8_lossy(thrown.message.as_bytes()).contains(message),
        "{thrown:?}"
    );
}

/// `getExceptionResponses()`: (status code, exception message).
fn exception_responses(
    exception_message: &'static str,
    status_code: i64,
) -> [(i64, &'static str); 3] {
    [
        (status_code, exception_message),
        (429, "Rate limit exceeded (1000). please wait 60 seconds."),
        (503, "Provider server error."),
    ]
}

fn list(values: &[&str]) -> PhpArray {
    PhpArray::list(values.iter().map(|v| Value::from(*v)))
}

fn pairs(entries: &[(&str, &str)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(Key::from_bytes(key.as_bytes()), Value::from(*value));
    }
    array
}

fn catalogue(locale: &str, domains: &[(&str, &[(&str, &str)])]) -> MessageCatalogue {
    let mut messages = PhpArray::new();
    for (domain, entries) in domains {
        messages.insert(
            Key::from_bytes(domain.as_bytes()),
            Value::Array(pairs(entries)),
        );
    }
    MessageCatalogue::new(locale, messages)
}

fn bag(catalogues: Vec<MessageCatalogue>) -> TranslatorBag {
    let bag = TranslatorBag::new();
    for catalogue in catalogues {
        bag.add_catalogue(catalogue).unwrap();
    }
    bag
}

fn metadata(json: &str) -> Value {
    decode(json)
}

/// `$this->assertSame($expected->getCatalogues(),
/// $actual->getCatalogues())`: the loader's catalogues, compared by
/// content.
fn assert_catalogues(expected: &TranslatorBag, actual: &TranslatorBag) {
    let expected = expected.get_catalogues();
    let actual = actual.get_catalogues();
    assert_eq!(expected.len(), actual.len());
    for (e, a) in expected.iter().zip(&actual) {
        assert_eq!(e.get_locale(), a.get_locale());
        let (e_raw, a_raw) = (e.raw(), a.raw());
        for (e, a) in [(e_raw.0, a_raw.0), (e_raw.1, a_raw.1), (e_raw.2, a_raw.2)] {
            assert!(
                phpunit_equals(&Value::Array(e.clone()), &Value::Array(a.clone())),
                "expected {e:?}, got {a:?}"
            );
        }
    }
}

// ---------------------------------------------------------------------
// Data providers.

/// `readProvider()`: (locale, locale id, domain, response content,
/// expected bag).
fn read_provider(
    row: usize,
) -> (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    TranslatorBag,
) {
    if row == 0 {
        let catalogue = MessageCatalogue::new(
            "en_GB",
            decode(r#"{"general.back": "back  {{ placeholder }} </rant >", "general.cancel": "Cancel"}"#)
                .as_array()
                .unwrap()
                .clone(),
        );
        catalogue.set_metadata(
            b"general.back",
            metadata(r#"{"notes": ["this should have a cdata section"], "target-attributes": {"state": "signed-off"}}"#),
            b"messages",
        );
        catalogue.set_metadata(
            b"general.cancel",
            metadata(r#"{"target-attributes": {"state": "translated"}}"#),
            b"messages",
        );
        (
            "en_GB",
            EN_GB_ID,
            "messages",
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<xliff xmlns=\"urn:oasis:names:tc:xliff:document:1.2\" version=\"1.2\">\n  <file original=\"global\" datatype=\"plaintext\" source-language=\"de\" target-language=\"en-GB\">\n    <body>\n      <trans-unit id=\"general.back\" resname=\"general.back\">\n        <source xml:lang=\"de\"><![CDATA[zurück </rant >]]></source>\n        <target xml:lang=\"en\" state=\"signed-off\"><![CDATA[back  {{ placeholder }} </rant >]]></target>\n        <note>this should have a cdata section</note>\n      </trans-unit>\n      <trans-unit id=\"general.cancel\" resname=\"general.cancel\">\n        <source xml:lang=\"de\">Abbrechen</source>\n        <target xml:lang=\"en\" state=\"translated\">Cancel</target>\n      </trans-unit>\n    </body>\n  </file>\n</xliff>",
            bag(vec![catalogue]),
        )
    } else {
        let catalogue = MessageCatalogue::new(
            "de",
            decode(r#"{"A PHP extension caused the upload to fail.": "Eine PHP-Erweiterung verhinderte den Upload.", "An empty file is not allowed.": "Eine leere Datei ist nicht erlaubt."}"#)
                .as_array()
                .unwrap()
                .clone(),
        );
        catalogue.set_metadata(
            b"An empty file is not allowed.",
            metadata(r#"{"notes": ["be sure not to allow an empty file"], "target-attributes": {"state": "signed-off"}}"#),
            b"messages",
        );
        catalogue.set_metadata(
            b"A PHP extension caused the upload to fail.",
            metadata(r#"{"target-attributes": {"state": "signed-off"}}"#),
            b"validators",
        );
        (
            "de",
            DE_ID,
            "validators",
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<xliff xmlns=\"urn:oasis:names:tc:xliff:document:1.2\" version=\"1.2\">\n  <file original=\"file.ext\" datatype=\"plaintext\" source-language=\"de\" target-language=\"de\">\n    <body>\n      <trans-unit id=\"A PHP extension caused the upload to fail.\" resname=\"A PHP extension caused the upload to fail.\">\n        <source xml:lang=\"de\">Eine PHP-Erweiterung verhinderte den Upload.</source>\n        <target xml:lang=\"de\" state=\"signed-off\">Eine PHP-Erweiterung verhinderte den Upload.</target>\n      </trans-unit>\n      <trans-unit id=\"An empty file is not allowed.\" resname=\"An empty file is not allowed.\">\n        <source xml:lang=\"de\">Eine leere Datei ist nicht erlaubt.</source>\n        <target xml:lang=\"de\" state=\"signed-off\">Eine leere Datei ist nicht erlaubt.</target>\n        <note>be sure not to allow an empty file</note>\n      </trans-unit>\n    </body>\n  </file>\n</xliff>",
            bag(vec![catalogue]),
        )
    }
}

// ---------------------------------------------------------------------
// Tests.

#[rstest]
#[case::default_endpoint(None, "phrase://api.phrase.com")]
#[case::custom_endpoint(Some("api.us.app.phrase.com"), "phrase://api.us.app.phrase.com")]
#[case::custom_endpoint_with_port(
    Some("api.us.app.phrase.com:8080"),
    "phrase://api.us.app.phrase.com:8080"
)]
fn testToString(#[case] endpoint: Option<&str>, #[case] expected: &str) {
    let provider = TestCase::default().create_provider(None, endpoint, None, false);

    assert_eq!(provider.to_php_string().to_string(), expected);
}

/// The checks of the `set()` mock in testRead and testReadCached.
fn assert_cache_set(calls: &CacheCalls, response_content: &str) {
    let set = calls.set.lock().unwrap();
    assert_eq!(set.len(), 1);
    assert_eq!(text(at(&set[0], "etag")), ETAG);
    assert_eq!(text(at(&set[0], "modified")), MODIFIED);
    assert_eq!(text(at(&set[0], "content")), response_content);
}

fn assert_cache_key(calls: &CacheCalls, locale: &str, domain: &str) {
    let keys = calls.get_item.lock().unwrap();
    assert_eq!(keys.len(), 1);
    assert!(
        String::from_utf8_lossy(&keys[0]).starts_with(&format!("{locale}.{domain}.")),
        "{keys:?}"
    );
}

#[rstest]
#[case::d0(0)]
#[case::d1(1)]
fn testRead(#[case] row: usize) {
    let (locale, locale_id, domain, response_content, expected_translator_bag) = read_provider(row);
    let case = TestCase {
        cache: MockPool::new(false, Value::Null),
        loader: MockLoader::returning(expected_translator_bag.get_catalogue(Some(locale)).unwrap()),
        ..TestCase::default()
    };

    let responses = vec![
        init_locales(None),
        download_locale(domain, locale_id, response_content),
    ];

    let provider = case.create_provider(
        Some(client(responses)),
        Some("api.phrase.com/api/v2"),
        None,
        false,
    );

    let translator_bag = provider.read(&list(&[domain]), &list(&[locale])).unwrap();

    assert_catalogues(&expected_translator_bag, &translator_bag);
    let calls = &case.cache.calls;
    assert_eq!(calls.is_hit.load(Ordering::SeqCst), 1);
    assert_cache_set(calls, response_content);
    assert_cache_key(calls, locale, domain);
}

#[rstest]
#[case::d0(0)]
#[case::d1(1)]
fn testReadCached(#[case] row: usize) {
    let (locale, _locale_id, domain, response_content, expected_translator_bag) =
        read_provider(row);
    let mut cached_response = PhpArray::new();
    cached_response.insert("etag", Value::from(ETAG));
    cached_response.insert("modified", Value::from(MODIFIED));
    cached_response.insert("content", Value::from(response_content));
    let case = TestCase {
        cache: MockPool::new(true, Value::Array(cached_response)),
        loader: MockLoader::returning(expected_translator_bag.get_catalogue(Some(locale)).unwrap()),
        ..TestCase::default()
    };

    let responses = vec![
        init_locales(None),
        callback(|method, _, options| {
            assert_eq!(method, "GET");
            assert!(header_lines(options).contains(&format!("If-None-Match: {ETAG}")));

            MockResponse::new(
                "",
                info(304, &[("ETag", ETAG), ("Last-Modified", MODIFIED)]),
            )
        }),
    ];

    let provider = case.create_provider(
        Some(client(responses)),
        Some("api.phrase.com/api/v2"),
        None,
        false,
    );

    let translator_bag = provider.read(&list(&[domain]), &list(&[locale])).unwrap();

    assert_catalogues(&expected_translator_bag, &translator_bag);
    let calls = &case.cache.calls;
    assert_eq!(calls.is_hit.load(Ordering::SeqCst), 1);
    assert_eq!(calls.get.load(Ordering::SeqCst), 1);
    assert_cache_set(calls, response_content);
    assert_cache_key(calls, locale, domain);
    assert_eq!(calls.save.load(Ordering::SeqCst), 1);
}

#[rstest]
fn testReadFallbackLocale() {
    let (locale, domain) = ("en_GB", "messages");

    let catalogue = MessageCatalogue::new(
        "en_GB",
        decode(
            r#"{"general.back": "back  {{ placeholder }} </rant >", "general.cancel": "Cancel"}"#,
        )
        .as_array()
        .unwrap()
        .clone(),
    );
    let loader = MockLoader::returning(catalogue);
    let case = TestCase {
        cache: MockPool::new(false, Value::Null),
        loader: Arc::clone(&loader) as Arc<dyn LoaderInterface>,
        ..TestCase::default()
    };

    let query = download_query("messages", Some("de"));
    let url = download_url(EN_GB_ID, &query);
    let responses = vec![
        init_locales(None),
        callback(move |method, u, options| {
            assert_eq!(method, "GET");
            assert_eq!(u, url);
            assert!(!header_lines(options).contains(&format!("If-None-Match: {ETAG}")));
            assert!(Value::Array(query.clone()).identical(option(options, "query")));

            MockResponse::new(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
                PhpArray::new(),
            )
        }),
    ];

    let provider = case.create_provider(
        Some(client(responses)),
        Some("api.phrase.com/api/v2"),
        None,
        true,
    );

    provider.read(&list(&[domain]), &list(&[locale])).unwrap();

    let calls = &case.cache.calls;
    assert_eq!(calls.is_hit.load(Ordering::SeqCst), 1);
    assert!(calls.set.lock().unwrap().is_empty());
    assert_cache_key(calls, locale, domain);
    assert_eq!(calls.save.load(Ordering::SeqCst), 0);
    assert_eq!(loader.calls.load(Ordering::SeqCst), 1);
}

/// A mocked loader that gives the text of the content (`strip_tags()`) as
/// the message `a`.
struct ContentLoader;

impl LoaderInterface for ContentLoader {
    fn load(
        &self,
        resource: &[u8],
        locale: &[u8],
        domain: &[u8],
    ) -> Result<MessageCatalogue, Error> {
        let content = String::from_utf8_lossy(resource);
        let (_, message) = content.split_once("?>").unwrap();
        Ok(catalogue(
            &String::from_utf8_lossy(locale),
            &[(&String::from_utf8_lossy(domain), &[("a", message)])],
        ))
    }
}

/// `getTagsResponseMock()`.
fn list_tags() -> FactoryItem {
    callback(|method, url, _| {
        assert_eq!(method, "GET");
        assert_eq!(
            url,
            "https://api.phrase.com/api/v2/projects/1/tags?per_page=100&page=1&exclude_system_tags=1"
        );

        json_response(
            r#"[
                {"name": "messages", "keys_count": 2, "system_tag": false},
                {"name": "validators", "keys_count": 1, "system_tag": false}
            ]"#,
            PhpArray::new(),
        )
    })
}

/// A download of `$domain`, whose message is `$message`.
fn download_message(domain: &str, locale_id: &str, message: &str) -> FactoryItem {
    let content = format!("<?xml version=\\\"1.0\\\" encoding=\\\"UTF-8\\\"?>{message}");
    download_locale(domain, locale_id, &content)
}

/// Reads with the responses, checks that each was used, and gives the bag.
fn read_all(responses: Vec<FactoryItem>, domains: &[&str], locales: &[&str]) -> Arc<TranslatorBag> {
    let count = responses.len();
    let http_client = client(responses);
    let case = TestCase {
        loader: Arc::new(ContentLoader),
        ..TestCase::default()
    };
    let provider = case.create_provider(
        Some(Arc::clone(&http_client)),
        Some("api.phrase.com/api/v2"),
        None,
        false,
    );

    let translator_bag = provider.read(&list(domains), &list(locales)).unwrap();

    // no locale is created on the way
    assert_eq!(
        usize::try_from(http_client.get_requests_count()).unwrap(),
        count
    );
    translator_bag
}

fn locales_of(bag: &TranslatorBag) -> Vec<String> {
    bag.get_catalogues()
        .iter()
        .map(|catalogue| catalogue.get_locale().to_string_lossy().into_owned())
        .collect()
}

/// `$this->assertSame(['a' => $message], $bag->getCatalogue($locale)
/// ->all($domain))`.
fn assert_message(bag: &TranslatorBag, locale: &str, domain: &str, message: &str) {
    assert_eq!(
        bag.get_catalogue(Some(locale))
            .unwrap()
            .all(Some(domain.as_bytes())),
        pairs(&[("a", message)])
    );
}

#[rstest]
fn testReadWithoutLocales() {
    let translator_bag = read_all(
        vec![
            init_locales(None),
            download_message("messages", DE_ID, "trans_de_a"),
            download_message("messages", EN_GB_ID, "trans_en_GB_a"),
        ],
        &["messages"],
        &[],
    );

    assert_eq!(locales_of(&translator_bag), ["de", "en_GB"]);
    assert_message(&translator_bag, "en_GB", "messages", "trans_en_GB_a");
}

#[rstest]
fn testReadWithoutDomains() {
    let translator_bag = read_all(
        vec![
            list_tags(),
            init_locales(None),
            download_message("messages", DE_ID, "trans_de_messages_a"),
            download_message("validators", DE_ID, "trans_de_validators_a"),
        ],
        &[],
        &["de"],
    );

    // the tags of the project are the domains, under their own names
    assert_message(&translator_bag, "de", "messages", "trans_de_messages_a");
    assert_message(&translator_bag, "de", "validators", "trans_de_validators_a");
}

#[rstest]
fn testReadWithoutDomainsNorLocales() {
    let translator_bag = read_all(
        vec![
            init_locales(None),
            list_tags(),
            download_message("messages", DE_ID, "trans_de_messages_a"),
            download_message("validators", DE_ID, "trans_de_validators_a"),
            download_message("messages", EN_GB_ID, "trans_en_GB_messages_a"),
            download_message("validators", EN_GB_ID, "trans_en_GB_validators_a"),
        ],
        &[],
        &[],
    );

    assert_eq!(locales_of(&translator_bag), ["de", "en_GB"]);
    assert_message(&translator_bag, "de", "validators", "trans_de_validators_a");
    assert_message(
        &translator_bag,
        "en_GB",
        "messages",
        "trans_en_GB_messages_a",
    );
}

#[rstest]
fn testReadDoesNotLoadLocalFiles() {
    let file = std::env::temp_dir().join(format!("sf_phrase_{}", std::process::id()));
    let content = XliffFileDumper::new("xlf")
        .format_catalogue(
            &catalogue("de", &[("messages", &[("a", "local")])]),
            b"messages",
            &PhpArray::new(),
        )
        .unwrap();
    std::fs::write(&file, &content).unwrap();
    let path = file.to_string_lossy().into_owned();

    let responses = vec![
        init_locales(None),
        download_locale("messages", DE_ID, &path),
    ];

    let case = TestCase {
        loader: Arc::new(XliffFileLoader::default()),
        ..TestCase::default()
    };

    let provider = case.create_provider(
        Some(client(responses)),
        Some("api.phrase.com/api/v2"),
        None,
        false,
    );

    let result = provider.read(&list(&["messages"]), &list(&["de"]));
    std::fs::remove_file(&file).unwrap();
    assert_thrown(
        result,
        INVALID_RESOURCE,
        "Phrase did not return XLIFF content for locale \"de\" and domain \"messages\".",
    );
}

/// A download answer with the cache headers.
fn xml_answer() -> FactoryItem {
    callback(|method, _, _| {
        assert_eq!(method, "GET");

        MockResponse::new(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
            info(200, &[("ETag", ETAG), ("Last-Modified", MODIFIED)]),
        )
    })
}

#[rstest]
#[case::sortorder_one(
    r#"{"file_format": "symfony_xliff", "include_empty_translations": "1", "tags": [], "format_options": {"enclose_in_cdata": "1"}}"#,
    "en_GB.messages.099584009f94b788bd46580c17f49c0b22c55e16"
)]
#[case::sortorder_two(
    r#"{"include_empty_translations": "1", "file_format": "symfony_xliff", "format_options": {"enclose_in_cdata": "1"}, "tags": []}"#,
    "en_GB.messages.099584009f94b788bd46580c17f49c0b22c55e16"
)]
fn testCacheKeyOptionsSort(#[case] options: &str, #[case] expected_key: &str) {
    // Upstream's data set is not used by the test body: the key comes from
    // the provider's own read configuration.
    let _ = decode(options);
    let case = TestCase {
        cache: MockPool::new(false, Value::Null),
        loader: MockLoader::returning(MessageCatalogue::new("en", PhpArray::new())),
        ..TestCase::default()
    };

    let responses = vec![init_locales(None), xml_answer()];

    let provider = case.create_provider(
        Some(client(responses)),
        Some("api.phrase.com/api/v2"),
        None,
        false,
    );

    provider
        .read(&list(&["messages"]), &list(&["en_GB"]))
        .unwrap();

    assert_eq!(
        *case.cache.calls.get_item.lock().unwrap(),
        vec![expected_key.as_bytes().to_vec()]
    );
}

#[rstest]
#[case::null_value(None, false)]
#[case::correct_value(
    Some(r#"{"etag": "W\\Foo", "modified": "foo", "content": "bar"}"#),
    true
)]
fn testGetCacheItem(#[case] cached_value: Option<&str>, #[case] has_match_header: bool) {
    let case = TestCase {
        cache: MockPool::new(true, cached_value.map_or(Value::Null, decode)),
        loader: MockLoader::returning(MessageCatalogue::new("en", PhpArray::new())),
        ..TestCase::default()
    };

    let responses = vec![
        init_locales(None),
        callback(move |_, _, options| {
            assert_eq!(
                has_normalized_header(options, "if-none-match"),
                has_match_header
            );

            MockResponse::new(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
                info(200, &[("ETag", ETAG), ("Last-Modified", MODIFIED)]),
            )
        }),
    ];

    let provider = case.create_provider(
        Some(client(responses)),
        Some("api.phrase.com/api/v2"),
        None,
        false,
    );

    provider
        .read(&list(&["messages"]), &list(&["en_GB"]))
        .unwrap();

    assert_eq!(case.cache.calls.is_hit.load(Ordering::SeqCst), 1);
}

/// The test case with a recording logger.
fn logging_case() -> (TestCase, Arc<RecordingLogger>) {
    let logger = Arc::new(RecordingLogger::default());
    (
        TestCase {
            logger: Arc::clone(&logger) as Arc<dyn LoggerInterface>,
            ..TestCase::default()
        },
        logger,
    )
}

#[rstest]
#[case::bad_request(0)]
#[case::rate_limit_exceeded(1)]
#[case::server_unavailable(2)]
fn testReadProviderExceptions(#[case] row: usize) {
    let (status_code, expected_exception_message) =
        exception_responses("Unable to get translations from phrase.", 400)[row];
    let (case, logger) = logging_case();

    let responses = vec![init_locales(None), provider_error(status_code)];

    let provider = case.create_provider(
        Some(client(responses)),
        Some("api.phrase.com/api/v2"),
        None,
        false,
    );

    assert_thrown(
        provider.read(&list(&["messages"]), &list(&["en_GB"])),
        PROVIDER_EXCEPTION,
        expected_exception_message,
    );
    assert_eq!(
        logger.errors(),
        vec!["Unable to get translations for locale \"en_GB\" from phrase: \"provider error\"."]
    );
}

#[rstest]
#[case::bad_request(0)]
#[case::rate_limit_exceeded(1)]
#[case::server_unavailable(2)]
fn testInitLocalesExceptions(#[case] row: usize) {
    let (status_code, expected_exception_message) =
        exception_responses("Unable to get locales from phrase.", 400)[row];
    let (case, logger) = logging_case();

    let responses = vec![provider_error(status_code)];

    let provider = case.create_provider(
        Some(client(responses)),
        Some("api.phrase.com/api/v2"),
        None,
        false,
    );

    assert_thrown(
        provider.read(&list(&["messages"]), &list(&["en_GB"])),
        PROVIDER_EXCEPTION,
        expected_exception_message,
    );
    assert_eq!(
        logger.errors(),
        vec!["Unable to get locales from phrase: \"provider error\"."]
    );
}

#[rstest]
fn testInitLocalesPaginated() {
    let case = TestCase {
        loader: MockLoader::returning(MessageCatalogue::new("en", PhpArray::new())),
        ..TestCase::default()
    };
    let page = |n: i64, next: &'static str| {
        callback(move |method, url, _| {
            assert_eq!(method, "GET");
            assert_eq!(url, format!("{BASE_URI}locales?per_page=100&page={n}"));

            json_response(
                r#"[{"id": "5fea6ed5c21767730918a9400e420832", "name": "de", "code": "de", "fallback_locale": null}]"#,
                info(
                    200,
                    &[(
                        "pagination",
                        &format!(
                            r#"{{"total_count":31,"current_page":{n},"current_per_page":25,"previous_page":null,"next_page":{next}}}"#
                        ),
                    )],
                ),
            )
        })
    };

    let responses = vec![
        page(1, "2"),
        page(2, "null"),
        download_locale(
            "messages",
            DE_ID,
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
        ),
    ];

    let provider = case.create_provider(
        Some(client(responses)),
        Some("api.phrase.com/api/v2"),
        None,
        false,
    );

    provider.read(&list(&["messages"]), &list(&["de"])).unwrap();
}

/// The `create locale` callback of testCreateUnknownLocale and
/// testWriteCreatesUnknownLocale.
fn create_locale(check_content_type: bool) -> FactoryItem {
    callback(move |method, url, options| {
        assert_eq!(method, "POST");
        assert_eq!(url, format!("{BASE_URI}locales"));
        if check_content_type {
            let content_type = at(option(options, "normalized_headers"), "content-type");
            assert_eq!(
                text(content_type.as_array().unwrap().get(&Key::Int(0)).unwrap()),
                "Content-Type: application/x-www-form-urlencoded"
            );
        }
        assert_eq!(
            text(option(options, "body")),
            "name=nl-NL&code=nl-NL&default=0"
        );

        json_response(
            r#"{"id": "zWlsCvkeSK0EBgBVmGpZ4cySWbQ0s1Dk4", "name": "nl-NL", "code": "nl-NL", "fallback_locale": null}"#,
            info(201, &[]),
        )
    })
}

#[rstest]
fn testCreateUnknownLocale() {
    let case = TestCase {
        loader: MockLoader::returning(MessageCatalogue::new("en", PhpArray::new())),
        ..TestCase::default()
    };

    let responses = vec![
        init_locales(None),
        create_locale(true),
        download_locale(
            "messages",
            NL_ID,
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
        ),
    ];

    let provider = case.create_provider(
        Some(client(responses)),
        Some("api.phrase.com/api/v2"),
        None,
        false,
    );

    provider
        .read(&list(&["messages"]), &list(&["nl_NL"]))
        .unwrap();
}

/// A read with `$phraseLocales` whose download is `$localeId`'s.
fn read_with_locales(phrase_locales: &'static str, locale_id: &str, locale: &str) {
    let case = TestCase {
        loader: MockLoader::returning(MessageCatalogue::new(locale, PhpArray::new())),
        ..TestCase::default()
    };

    let responses = vec![
        init_locales(Some(phrase_locales)),
        download_locale(
            "messages",
            locale_id,
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
        ),
    ];

    let provider = case.create_provider(
        Some(client(responses)),
        Some("api.phrase.com/api/v2"),
        None,
        false,
    );

    provider
        .read(&list(&["messages"]), &list(&[locale]))
        .unwrap();
}

#[rstest]
fn testReadLocaleWithACustomName() {
    read_with_locales(
        r#"[{"id": "5fea6ed5c21767730918a9400e420832", "name": "German", "code": "de", "fallback_locale": null}]"#,
        DE_ID,
        "de",
    );
}

#[rstest]
fn testReadLocaleWhoseNameUsesAnUnderscore() {
    read_with_locales(
        r#"[{"id": "5fea6ed5c21767730918a9400e420832", "name": "de_DE", "code": "de-DE", "fallback_locale": null}]"#,
        DE_ID,
        "de_DE",
    );
}

#[rstest]
fn testReadLocaleFoundByItsNameOnly() {
    read_with_locales(
        r#"[{"id": "13604ec993beefcdaba732812cdb828c", "name": "en-GB", "code": "en", "fallback_locale": null}]"#,
        EN_GB_ID,
        "en_GB",
    );
}

#[rstest]
fn testReadFallbackLocaleWithACustomName() {
    let case = TestCase {
        loader: MockLoader::returning(MessageCatalogue::new("en_GB", PhpArray::new())),
        ..TestCase::default()
    };

    let responses = vec![
        init_locales(Some(
            r#"[
                {"id": "5fea6ed5c21767730918a9400e420832", "name": "German", "code": "de", "fallback_locale": null},
                {"id": "13604ec993beefcdaba732812cdb828c", "name": "British English", "code": "en-GB",
                 "fallback_locale": {"id": "5fea6ed5c21767730918a9400e420832", "name": "German", "code": "de"}}
            ]"#,
        )),
        callback(|method, url, options| {
            assert_eq!(method, "GET");
            assert!(url.starts_with(&format!("{BASE_URI}locales/{EN_GB_ID}/download?")));
            assert_eq!(
                text(at(option(options, "query"), "fallback_locale_id")),
                "German"
            );

            MockResponse::new(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
                PhpArray::new(),
            )
        }),
    ];

    let provider = case.create_provider(
        Some(client(responses)),
        Some("api.phrase.com/api/v2"),
        None,
        true,
    );

    provider
        .read(&list(&["messages"]), &list(&["en_GB"]))
        .unwrap();
}

#[rstest]
#[case::bad_request(0)]
#[case::rate_limit_exceeded(1)]
#[case::server_unavailable(2)]
fn testCreateLocaleExceptions(#[case] row: usize) {
    let (status_code, expected_exception_message) =
        exception_responses("Unable to create locale phrase.", 400)[row];
    let (case, logger) = logging_case();

    let responses = vec![init_locales(None), provider_error(status_code)];

    let provider = case.create_provider(
        Some(client(responses)),
        Some("api.phrase.com/api/v2"),
        None,
        false,
    );

    assert_thrown(
        provider.read(&list(&["messages"]), &list(&["nl_NL"])),
        PROVIDER_EXCEPTION,
        expected_exception_message,
    );
    assert_eq!(
        logger.errors(),
        vec!["Unable to create locale \"nl-NL\" in phrase: \"provider error\"."]
    );
}

/// A `DELETE keys` callback for the key query `$q`.
fn delete_key(q: &'static str) -> FactoryItem {
    callback(move |method, url, _| {
        assert_eq!(method, "DELETE");
        let mut query = PhpArray::new();
        query.insert("q", Value::from(q));
        assert_eq!(url, format!("{BASE_URI}keys?{}", query_string(&query)));

        MockResponse::new("", info(200, &[]))
    })
}

#[rstest]
fn testDelete() {
    let bag = bag(vec![
        catalogue(
            "en_GB",
            &[
                ("validators", &[]),
                (
                    "messages",
                    &[("delete this,erroneous:key", "translated value")],
                ),
            ],
        ),
        catalogue(
            "de",
            &[
                ("validators", &[]),
                (
                    "messages",
                    &[
                        ("another:erroneous:key", "value to delete"),
                        ("delete this,erroneous:key", "translated value"),
                    ],
                ),
            ],
        ),
    ]);

    let responses = vec![
        delete_key("name:delete\\\\ this\\\\,erroneous\\\\:key"),
        delete_key("name:another\\\\:erroneous\\\\:key"),
    ];

    let provider = TestCase::default().create_provider(
        Some(client(responses)),
        Some("api.phrase.com/api/v2"),
        None,
        false,
    );

    provider.delete(&bag).unwrap();
}

#[rstest]
#[case::bad_request(0)]
#[case::rate_limit_exceeded(1)]
#[case::server_unavailable(2)]
fn testDeleteProviderExceptions(#[case] row: usize) {
    let (status_code, expected_exception_message) =
        exception_responses("Unable to delete key in phrase.", 500)[row];
    let (case, logger) = logging_case();

    let responses = vec![provider_error(status_code)];

    let provider = case.create_provider(
        Some(client(responses)),
        Some("api.phrase.com/api/v2"),
        None,
        false,
    );

    let bag = bag(vec![catalogue(
        "en_GB",
        &[("messages", &[("key.to.delete", "translated value")])],
    )]);

    assert_thrown(
        provider.delete(&bag),
        PROVIDER_EXCEPTION,
        expected_exception_message,
    );
    assert_eq!(
        logger.errors(),
        vec!["Unable to delete key \"key.to.delete\" in phrase: \"provider error\"."]
    );
}

/// `$this->assertStringMatchesFormat($format, $string)` with `%s` (one or
/// more characters other than line ends) and `%%`.
fn assert_string_matches_format(format: &str, string: &str) {
    fn matches(format: &[u8], string: &[u8]) -> bool {
        match format {
            [] => string.is_empty() || string == b"\n",
            [b'%', b'%', rest @ ..] => string.first() == Some(&b'%') && matches(rest, &string[1..]),
            [b'%', b's', rest @ ..] => {
                let run = string
                    .iter()
                    .take_while(|b| **b != b'\n' && **b != b'\r')
                    .count();
                (1..=run).rev().any(|n| matches(rest, &string[n..]))
            }
            [first, rest @ ..] => string.first() == Some(first) && matches(rest, &string[1..]),
        }
    }
    assert!(
        matches(format.as_bytes(), string.as_bytes()),
        "{string:?} does not match {format:?}"
    );
}

/// `writeProvider()`: (locale, locale id, domain, content, bag).
fn write_provider(
    row: usize,
) -> (
    &'static str,
    &'static str,
    &'static str,
    String,
    TranslatorBag,
) {
    let xliff = |target_language: &str, units: [(&str, &str); 2]| {
        let mut out = format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<xliff xmlns=\"urn:oasis:names:tc:xliff:document:1.2\" version=\"1.2\">\n  <file source-language=\"en-GB\" target-language=\"{target_language}\" datatype=\"plaintext\" original=\"file.ext\">\n    <header>\n      <tool tool-id=\"symfony\" tool-name=\"Symfony\"/>\n    </header>\n    <body>\n"
        );
        for (resname, target) in units {
            out.push_str("      <trans-unit id=\"%s\" resname=\"");
            out.push_str(resname);
            out.push_str("\">\n        <source>");
            out.push_str(resname);
            out.push_str("</source>\n        <target>");
            out.push_str(target);
            out.push_str("</target>\n      </trans-unit>\n");
        }
        out.push_str("    </body>\n  </file>\n</xliff>\n");
        out
    };
    if row == 0 {
        (
            "en_GB",
            EN_GB_ID,
            "messages",
            xliff(
                "en-GB",
                [
                    ("general.back", "<![CDATA[back &!]]>"),
                    ("general.cancel", "Cancel"),
                ],
            ),
            bag(vec![catalogue(
                "en_GB",
                &[
                    ("validators", &[]),
                    ("exceptions", &[]),
                    (
                        "messages",
                        &[("general.back", "back &!"), ("general.cancel", "Cancel")],
                    ),
                ],
            )]),
        )
    } else {
        (
            "de",
            DE_ID,
            "validators",
            xliff(
                "de",
                [("general.back", "zurück"), ("general.cancel", "Abbrechen")],
            ),
            bag(vec![catalogue(
                "de",
                &[
                    (
                        "validators",
                        &[("general.back", "zurück"), ("general.cancel", "Abbrechen")],
                    ),
                    ("messages", &[]),
                ],
            )]),
        )
    }
}

#[rstest]
#[case::english_messages(0)]
#[case::german_validators(1)]
fn testWrite(#[case] row: usize) {
    let (locale, locale_id, domain, content, bag) = write_provider(row);

    let responses = vec![
        init_locales(None),
        callback(move |method, url, options| {
            assert_eq!(method, "POST");
            assert_eq!(url, format!("{BASE_URI}uploads"));

            let body = Body(body_callback(options));
            let (mut tested_file_format, mut tested_file_name, mut tested_content) =
                (false, false, false);
            let (mut tested_locale_id, mut tested_tags, mut tested_update_translations) =
                (false, false, false);

            loop {
                let part = body.next();

                if part.find("file_format").is_some_and(|i| i > 0) {
                    body.next();
                    assert_eq!(body.next(), "symfony_xliff");
                    tested_file_format = true;
                }
                if let Some(start) = part.find("filename=\"") {
                    let name: String = part[start + 10..]
                        .chars()
                        .take_while(|c| *c != '"')
                        .collect();
                    assert!(name.ends_with(&format!("{domain}-{locale}.xlf")), "{name}");
                    tested_file_name = true;
                }

                if part.starts_with("<?xml") {
                    assert_string_matches_format(&content, &part);
                    tested_content = true;
                }

                if part.find("locale_id").is_some_and(|i| i > 0) {
                    body.next();
                    assert_eq!(body.next(), locale_id);
                    tested_locale_id = true;
                }

                if part.find("name=\"tags\"").is_some_and(|i| i > 0) {
                    body.next();
                    assert_eq!(body.next(), domain);
                    tested_tags = true;
                }

                if part
                    .find("name=\"update_translations\"")
                    .is_some_and(|i| i > 0)
                {
                    body.next();
                    assert_eq!(body.next(), "1");
                    tested_update_translations = true;
                }

                if part.is_empty() {
                    break;
                }
            }

            assert!(tested_file_format);
            assert!(tested_file_name);
            assert!(tested_content);
            assert!(tested_locale_id);
            assert!(tested_tags);
            assert!(tested_update_translations);

            let content_type = at(option(options, "normalized_headers"), "content-type");
            assert!(
                text(content_type.as_array().unwrap().get(&Key::Int(0)).unwrap())
                    .starts_with("Content-Type: multipart/form-data")
            );

            MockResponse::new("success", info(201, &[]))
        }),
    ];

    let provider = TestCase::default().create_provider(
        Some(client(responses)),
        Some("api.phrase.com/api/v2"),
        Some(Arc::new(XliffFileDumper::new("xlf"))),
        false,
    );

    provider.write(&bag).unwrap();
}

#[rstest]
fn testWriteLocaleWithACustomName() {
    let responses = vec![
        init_locales(Some(
            r#"[{"id": "5fea6ed5c21767730918a9400e420832", "name": "German", "code": "de", "fallback_locale": null}]"#,
        )),
        upload(DE_ID),
    ];

    let provider = TestCase::default().create_provider(
        Some(client(responses)),
        Some("api.phrase.com/api/v2"),
        None,
        false,
    );

    let bag = bag(vec![catalogue(
        "de",
        &[("messages", &[("general.back", "zurück")])],
    )]);

    provider.write(&bag).unwrap();
}

#[rstest]
fn testWriteCreatesUnknownLocale() {
    let responses = vec![
        init_locales(Some(
            r#"[{"id": "5fea6ed5c21767730918a9400e420832", "name": "German", "code": "de", "fallback_locale": null}]"#,
        )),
        create_locale(false),
        upload("zWlsCvkeSK0EBgBVmGpZ4cySWbQ0s1Dk4"),
    ];

    let provider = TestCase::default().create_provider(
        Some(client(responses)),
        Some("api.phrase.com/api/v2"),
        None,
        false,
    );

    let bag = bag(vec![catalogue(
        "nl_NL",
        &[("messages", &[("general.back", "terug")])],
    )]);

    provider.write(&bag).unwrap();
}

#[rstest]
#[case::bad_request(0)]
#[case::rate_limit_exceeded(1)]
#[case::server_unavailable(2)]
fn testWriteProviderExceptions(#[case] row: usize) {
    let (status_code, expected_exception_message) =
        exception_responses("Unable to upload translations to phrase.", 400)[row];
    let (case, logger) = logging_case();

    let responses = vec![init_locales(None), provider_error(status_code)];

    let provider = case.create_provider(
        Some(client(responses)),
        Some("api.phrase.com/api/v2"),
        None,
        false,
    );

    let bag = bag(vec![catalogue(
        "en_GB",
        &[("messages", &[("key.to.delete", "translated value")])],
    )]);

    assert_thrown(
        provider.write(&bag),
        PROVIDER_EXCEPTION,
        expected_exception_message,
    );
    assert_eq!(
        logger.errors(),
        vec![
            "Unable to upload translations for domain \"messages\" to phrase: \"provider error\"."
        ]
    );
}

#[rstest]
fn testReadDoesNotUseTheFallbackLocaleOfAnotherLocale() {
    let fallback_locales = Arc::new(Mutex::new(Vec::new()));
    let download_locale = || {
        let fallback_locales = Arc::clone(&fallback_locales);
        callback(move |_, _, options| {
            let fallback_locale = option(options, "query")
                .as_array()
                .unwrap()
                .get(&Key::from("fallback_locale_id"))
                .map(text);
            fallback_locales.lock().unwrap().push(fallback_locale);

            MockResponse::new(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
                PhpArray::new(),
            )
        })
    };
    let responses = vec![
        init_locales(None),
        download_locale(),
        download_locale(),
        download_locale(),
        download_locale(),
    ];

    let provider = TestCase::default().create_provider(
        Some(client(responses)),
        Some("api.phrase.com/api/v2"),
        None,
        true,
    );

    provider
        .read(&list(&["messages"]), &list(&["en_GB", "de"]))
        .unwrap();
    provider
        .read(&list(&["messages"]), &list(&["de", "en_GB"]))
        .unwrap();

    let de = Some("de".to_owned());
    assert_eq!(
        *fallback_locales.lock().unwrap(),
        [de.clone(), None, None, de]
    );
}
