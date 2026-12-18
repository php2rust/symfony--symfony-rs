//! LocoProviderTest.php. Each test is a function that takes whether the
//! provider gets a translator bag, so that
//! `LocoProviderWithoutTranslatorBagTest` runs the same bodies with its own
//! `createProvider()`. The mocked loaders count their calls, as
//! PHPUnit's `expects()` does.
//!
//! Upstream: symfony/loco-translation-provider Tests/LocoProviderTest.php

use std::fmt::Write as _;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php_value::vectors::phpunit_equals;
use php_value::{Key, PhpArray, PhpString, Thrown, Value};
use psr_log::{LoggerInterface, NullLogger};
use rstest::rstest;
use symfony_http_client::mock_http_client::FactoryFn;
use symfony_http_client::{
    FactoryItem, HttpClientInterface, MockHttpClient, MockResponse, Response, ResponseFactory,
    Returned,
};
use symfony_loco_translation_provider::LocoProvider;
use symfony_translation::dumper::FileDumper;
use symfony_translation::exception::Error;
use symfony_translation::loader::{ArrayLoader, LoaderInterface, XliffFileLoader};
use symfony_translation::message_catalogue::MessageCatalogue;
use symfony_translation::provider::ProviderInterface;
use symfony_translation::test::ProviderTestCase;
use symfony_translation::translator_bag::{TranslatorBag, TranslatorBagInterface};

const PROVIDER_EXCEPTION: &str = "Symfony\\Component\\Translation\\Exception\\ProviderException";
const INVALID_RESOURCE: &str =
    "Symfony\\Component\\Translation\\Exception\\InvalidResourceException";
const EXPECTED_AUTH_HEADER: &str = "Authorization: Loco API_KEY";

/// `createProvider($client, $loader, $logger, $defaultLocale, $endpoint,
/// $translatorBag, $restrictToStatus)`: `LocoProviderTest`'s gives a bag
/// (a new one when none is given); `LocoProviderWithoutTranslatorBagTest`'s
/// (`with_bag` false) gives none.
#[expect(clippy::too_many_arguments, reason = "upstream's createProvider()")]
pub fn create_provider(
    with_bag: bool,
    client: Arc<dyn HttpClientInterface>,
    loader: Arc<dyn LoaderInterface>,
    logger: Arc<dyn LoggerInterface>,
    default_locale: &str,
    endpoint: &str,
    translator_bag: Option<Arc<dyn TranslatorBagInterface>>,
    restrict_to_status: Option<&str>,
) -> LocoProvider {
    let translator_bag = with_bag.then(|| {
        translator_bag
            .unwrap_or_else(|| Arc::new(TranslatorBag::new()) as Arc<dyn TranslatorBagInterface>)
    });
    LocoProvider::new(
        client,
        loader,
        logger,
        default_locale,
        endpoint,
        translator_bag,
        restrict_to_status,
    )
}

/// `(new MockHttpClient($responses))->withOptions(['base_uri' => $baseUri,
/// 'headers' => ['Authorization' => 'Loco API_KEY']])`.
pub fn scoped_client(responses: ResponseFactory, base_uri: &str) -> Arc<dyn HttpClientInterface> {
    let mut headers = PhpArray::new();
    headers.insert("Authorization", Value::from("Loco API_KEY"));
    let mut options = PhpArray::new();
    options.insert("base_uri", Value::from(base_uri));
    options.insert("headers", Value::Array(headers));
    Arc::new(
        MockHttpClient::with_factory(responses)
            .with_options(options)
            .unwrap(),
    )
}

/// `new MockHttpClient($responses, 'https://localise.biz/api/')`.
pub fn client(responses: Vec<FactoryItem>) -> Arc<dyn HttpClientInterface> {
    Arc::new(MockHttpClient::new(
        ResponseFactory::sequence(responses),
        Some("https://localise.biz/api/"),
    ))
}

/// A callback of the response factory: `($method, $url, $options)`.
pub fn callback(
    f: impl Fn(&str, &str, &PhpArray) -> Response + Send + Sync + 'static,
) -> FactoryItem {
    let f: FactoryFn = Arc::new(move |method, url, options| {
        Ok(Returned::Response(f(
            method,
            &String::from_utf8_lossy(url),
            options,
        )))
    });
    FactoryItem::Callback(f)
}

/// `new MockResponse($body, ['http_code' => $code])`.
pub fn response(body: &str, code: i64) -> Response {
    let mut info = PhpArray::new();
    info.insert("http_code", Value::Int(code));
    MockResponse::new(body, info)
}

/// `$options[$a][$b]...`.
fn at<'a>(options: &'a PhpArray, path: &[Key]) -> &'a Value {
    let mut value = options.get(&path[0]).unwrap();
    for key in &path[1..] {
        value = value.as_array().unwrap().get(key).unwrap();
    }
    value
}

fn string(value: &Value) -> String {
    String::from_utf8_lossy(value.to_php_string().unwrap().as_bytes()).into_owned()
}

/// `$options['normalized_headers']['authorization'][0]`.
fn authorization(options: &PhpArray) -> String {
    string(at(
        options,
        &[
            Key::from("normalized_headers"),
            Key::from("authorization"),
            Key::Int(0),
        ],
    ))
}

/// `$options['body']`.
fn body(options: &PhpArray) -> String {
    string(at(options, &[Key::from("body")]))
}

/// `$options['headers']`, as lines.
pub fn headers(options: &PhpArray) -> Vec<String> {
    at(options, &[Key::from("headers")])
        .as_array()
        .unwrap()
        .values()
        .map(string)
        .collect()
}

/// `['key' => 'value', ...]`.
pub fn pairs(entries: &[(&str, &str)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(Key::from_bytes(key.as_bytes()), Value::from(*value));
    }
    array
}

/// `$this->assertSame($expected, $options['query'])`.
pub fn assert_query(options: &PhpArray, expected: &[(&str, &str)]) {
    assert!(Value::Array(pairs(expected)).identical(at(options, &[Key::from("query")])));
}

/// `http_build_query($data)`.
fn http_build_query(data: &[(&str, &str)]) -> String {
    String::from_utf8(php_value::url::http_build_query(&pairs(data), b"&").unwrap()).unwrap()
}

/// A callback that checks the method, the URL (when given), the
/// Authorization header, the `filter` query (when given) and the body
/// (when given), and answers `$response_body` with `$code`.
fn authed(
    method: &'static str,
    url: Option<&str>,
    filter: Option<&str>,
    body: Option<String>,
    response_body: &str,
    code: i64,
) -> FactoryItem {
    let url = url.map(str::to_owned);
    let filter = filter.map(str::to_owned);
    let response_body = response_body.to_owned();
    callback(move |m, u, options| {
        assert_eq!(m, method);
        if let Some(url) = &url {
            assert_eq!(u, url);
        }
        if let Some(filter) = &filter {
            assert_query(options, &[("filter", filter)]);
        }
        assert_eq!(authorization(options), EXPECTED_AUTH_HEADER);
        if let Some(expected) = &body {
            assert_eq!(&self::body(options), expected);
        }
        response(&response_body, code)
    })
}

fn create_asset(key: &str, domain: &str, response_body: &str, code: i64) -> FactoryItem {
    let id = format!("{domain}__{key}");
    let body = http_build_query(&[
        ("id", &id),
        ("text", key),
        ("type", "text"),
        ("default", "untranslated"),
    ]);
    authed("POST", None, None, Some(body), response_body, code)
}

fn get_tags() -> FactoryItem {
    authed(
        "GET",
        Some("https://localise.biz/api/tags.json"),
        None,
        None,
        "[]",
        200,
    )
}

fn create_tag(name: &str, code: i64) -> FactoryItem {
    authed(
        "POST",
        Some("https://localise.biz/api/tags.json"),
        None,
        Some(http_build_query(&[("name", name)])),
        "",
        code,
    )
}

fn tag_asset(tag: &str, ids: &str, code: i64) -> FactoryItem {
    authed(
        "POST",
        Some(&format!("https://localise.biz/api/tags/{tag}.json")),
        None,
        Some(ids.to_owned()),
        "",
        code,
    )
}

fn get_locales(json: &str) -> FactoryItem {
    authed(
        "GET",
        Some("https://localise.biz/api/locales"),
        None,
        None,
        json,
        200,
    )
}

fn create_locale(body: Option<&str>, code: i64) -> FactoryItem {
    authed(
        "POST",
        Some("https://localise.biz/api/locales"),
        None,
        body.map(str::to_owned),
        "",
        code,
    )
}

fn get_assets_ids(domain: &str, json: &str, code: i64) -> FactoryItem {
    authed(
        "GET",
        Some(&format!("https://localise.biz/api/assets?filter={domain}")),
        Some(domain),
        None,
        json,
        code,
    )
}

fn translate_asset(id: &str, locale: &str, message: &str, code: i64) -> FactoryItem {
    authed(
        "POST",
        Some(&format!(
            "https://localise.biz/api/translations/{id}/{locale}"
        )),
        None,
        Some(message.to_owned()),
        "",
        code,
    )
}

/// `new MessageCatalogue($locale, [$domain => [$key => $message, ...]])`.
pub fn catalogue(locale: &str, domains: &[(&str, &[(&str, &str)])]) -> MessageCatalogue {
    let mut messages = PhpArray::new();
    for (domain, entries) in domains {
        messages.insert(
            Key::from_bytes(domain.as_bytes()),
            Value::Array(pairs(entries)),
        );
    }
    MessageCatalogue::new(locale, messages)
}

/// A bag of the catalogues.
pub fn bag(catalogues: Vec<MessageCatalogue>) -> TranslatorBag {
    let bag = TranslatorBag::new();
    for catalogue in catalogues {
        bag.add_catalogue(catalogue).unwrap();
    }
    bag
}

/// `$expected->addCatalogue($arrayLoader->load($messages, $locale,
/// $domain))`.
pub fn load(bag: &TranslatorBag, messages: &[(&str, &str)], locale: &str, domain: &str) {
    bag.add_catalogue(ArrayLoader::load_array(
        &pairs(messages),
        locale.as_bytes(),
        domain.as_bytes(),
    ))
    .unwrap();
}

/// `$this->assertEquals($expected->getCatalogues(),
/// $actual->getCatalogues())`.
pub fn assert_catalogues(expected: &TranslatorBag, actual: &TranslatorBag) {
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
        assert_eq!(e.get_resources().len(), a.get_resources().len());
    }
}

/// `$this->expectException($class); $this->expectExceptionMessage($message)`.
pub fn assert_thrown<T: std::fmt::Debug>(result: Result<T, Thrown>, class: &str, message: &str) {
    let thrown = result.unwrap_err();
    assert_eq!(thrown.class, class);
    assert!(
        String::from_utf8_lossy(thrown.message.as_bytes()).contains(message),
        "{thrown:?}"
    );
}

/// A mocked `load()`.
type LoadFn = dyn Fn(&[u8], &[u8], &[u8]) -> MessageCatalogue + Send + Sync;

/// `$this->createMock(LoaderInterface::class)` with `load()` answered by
/// a callback; `calls()` is what `expects()` checks.
pub struct MockLoader {
    calls: AtomicUsize,
    load: Box<LoadFn>,
}

impl MockLoader {
    pub fn new(
        load: impl Fn(&[u8], &[u8], &[u8]) -> MessageCatalogue + Send + Sync + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            calls: AtomicUsize::new(0),
            load: Box::new(load),
        })
    }

    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl LoaderInterface for MockLoader {
    fn load(
        &self,
        resource: &[u8],
        locale: &[u8],
        domain: &[u8],
    ) -> Result<MessageCatalogue, Error> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok((self.load)(resource, locale, domain))
    }
}

/// `(new XliffFileLoader())->load($resource, $locale, $domain)`.
pub fn xliff_load(resource: &[u8], locale: &[u8], domain: &[u8]) -> MessageCatalogue {
    XliffFileLoader.load(resource, locale, domain).unwrap()
}

/// The XLIFF document Loco answers, as the heredocs of the data
/// providers write it: units of `(id, resname, target, icu)`.
pub fn xliff(units: &[(&str, &str, &str, bool)]) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<xliff xmlns=\"urn:oasis:names:tc:xliff:document:1.2\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" version=\"1.2\" xsi:schemaLocation=\"urn:oasis:names:tc:xliff:document:1.2 http://docs.oasis-open.org/xliff/v1.2/os/xliff-core-1.2-strict.xsd\">\n  <file original=\"https://localise.biz/user/symfony-translation-provider\" source-language=\"en\" datatype=\"database\" tool-id=\"loco\">\n    <header>\n      <tool tool-id=\"loco\" tool-name=\"Loco\" tool-version=\"1.0.25 20201211-1\" tool-company=\"Loco\"/>\n    </header>\n    <body>\n",
    );
    for (id, resname, target, icu) in units {
        let extradata = if *icu {
            " extradata=\"loco:format=icu\""
        } else {
            ""
        };
        let _ = write!(
            out,
            "      <trans-unit id=\"loco:{id}\" resname=\"{resname}\" datatype=\"plaintext\"{extradata}>\n        <source>{resname}</source>\n        <target state=\"translated\">{target}</target>\n      </trans-unit>\n"
        );
    }
    out.push_str("    </body>\n  </file>\n</xliff>");
    out
}

fn to_string_provider(with_bag: bool) -> Vec<(LocoProvider, &'static str)> {
    [
        (
            "https://localise.biz/api/",
            "localise.biz/api/",
            "loco://localise.biz/api/",
        ),
        ("https://example.com", "example.com", "loco://example.com"),
        (
            "https://example.com:99",
            "example.com:99",
            "loco://example.com:99",
        ),
    ]
    .into_iter()
    .map(|(base_uri, endpoint, expected)| {
        (
            create_provider(
                with_bag,
                scoped_client(ResponseFactory::None, base_uri),
                Arc::new(ArrayLoader),
                Arc::new(NullLogger),
                "en",
                endpoint,
                None,
                None,
            ),
            expected,
        )
    })
    .collect()
}

/// `testToString($provider, $expected)` for `toStringProvider()`'s row.
pub fn to_string(with_bag: bool, row: usize) {
    let (provider, expected) = to_string_provider(with_bag).swap_remove(row);
    assert_eq!(ProviderTestCase::to_string(&provider), expected);
}

/// A provider of the write tests: the scoped mock client, the test case's
/// loader, logger and default locale.
fn write_provider(with_bag: bool, responses: Vec<FactoryItem>) -> LocoProvider {
    let mut case = ProviderTestCase::default();
    create_provider(
        with_bag,
        scoped_client(
            ResponseFactory::sequence(responses),
            "https://localise.biz/api/",
        ),
        case.get_loader(),
        case.get_logger(),
        &case.get_default_locale(),
        "localise.biz/api/",
        None,
        None,
    )
}

const EN_PLURAL: &str = "{count, plural, one {# comment} other {# comments}}";
const FR_PLURAL: &str = "{count, plural, one {# commentaire} other {# commentaires}}";

pub fn complete_write_process(with_bag: bool) {
    let responses = vec![
        create_asset("a", "messages", r#"{"id": "messages__a"}"#, 201),
        create_asset(
            "post.num_comments",
            "validators",
            r#"{"id": "validators__post.num_comments"}"#,
            201,
        ),
        get_tags(),
        create_tag("messages", 201),
        create_tag("validators", 201),
        tag_asset("messages", "messages__a", 200),
        tag_asset("validators", "validators__post.num_comments", 200),
        get_locales(r#"[{"code":"en"}]"#),
        get_assets_ids(
            "messages",
            r#"[{"id":"messages__foo.existing_key"},{"id":"messages__a"}]"#,
            200,
        ),
        translate_asset("messages__a", "en", "trans_en_a", 200),
        get_assets_ids(
            "validators",
            r#"[{"id":"validators__foo.existing_key"},{"id":"validators__post.num_comments"}]"#,
            200,
        ),
        translate_asset("validators__post.num_comments", "en", EN_PLURAL, 200),
        get_locales(r#"[{"code":"en"}]"#),
        create_locale(Some("code=fr"), 201),
        get_assets_ids("messages", r#"[{"id":"messages__a"}]"#, 200),
        translate_asset("messages__a", "fr", "trans_fr_a", 200),
        get_assets_ids(
            "validators",
            r#"[{"id":"validators__post.num_comments"}]"#,
            200,
        ),
        translate_asset("validators__post.num_comments", "fr", FR_PLURAL, 200),
    ];

    let translator_bag = bag(vec![
        catalogue(
            "en",
            &[
                ("messages", &[("a", "trans_en_a")]),
                ("validators", &[("post.num_comments", EN_PLURAL)]),
            ],
        ),
        catalogue(
            "fr",
            &[
                ("messages", &[("a", "trans_fr_a")]),
                ("validators", &[("post.num_comments", FR_PLURAL)]),
            ],
        ),
    ]);

    write_provider(with_bag, responses)
        .write(&translator_bag)
        .unwrap();
}

fn en_a_bag() -> TranslatorBag {
    bag(vec![catalogue(
        "en",
        &[("messages", &[("a", "trans_en_a")])],
    )])
}

fn en_fr_a_bag() -> TranslatorBag {
    bag(vec![
        catalogue("en", &[("messages", &[("a", "trans_en_a")])]),
        catalogue("fr", &[("messages", &[("a", "trans_fr_a")])]),
    ])
}

pub fn write_create_asset_server_error(with_bag: bool) {
    let responses = vec![create_asset("a", "messages", "", 500)];

    assert_thrown(
        write_provider(with_bag, responses).write(&en_a_bag()),
        PROVIDER_EXCEPTION,
        "Unable to add new translation key \"a\" to Loco: (status code: \"500\").",
    );
}

pub fn write_create_tag_server_error(with_bag: bool) {
    let responses = vec![
        create_asset("a", "messages", r#"{"id": "messages__a"}"#, 201),
        get_tags(),
        create_tag("messages", 500),
    ];

    assert_thrown(
        write_provider(with_bag, responses).write(&en_a_bag()),
        PROVIDER_EXCEPTION,
        "Unable to create tag \"messages\" on Loco.",
    );
}

pub fn write_tag_assets_server_error(with_bag: bool) {
    let responses = vec![
        create_asset("a", "messages", r#"{"id": "messages__a"}"#, 201),
        get_tags(),
        create_tag("messages", 201),
        tag_asset("messages", "messages__a", 500),
    ];

    assert_thrown(
        write_provider(with_bag, responses).write(&en_a_bag()),
        PROVIDER_EXCEPTION,
        "Unable to tag assets with \"messages\" on Loco.",
    );
}

pub fn write_tag_assets_server_error_with_comma(with_bag: bool) {
    let responses = vec![
        create_asset("a", "messages", r#"{"id": "messages__a,messages__b"}"#, 201),
        get_tags(),
        create_tag("messages", 201),
        authed(
            "POST",
            Some("https://localise.biz/api/assets/messages__a%2Cmessages__b/tags"),
            None,
            Some("name=messages".to_owned()),
            "",
            500,
        ),
    ];

    assert_thrown(
        write_provider(with_bag, responses).write(&en_a_bag()),
        PROVIDER_EXCEPTION,
        "Unable to tag asset \"messages__a,messages__b\" with \"messages\" on Loco.",
    );
}

pub fn write_create_locale_server_error(with_bag: bool) {
    let responses = vec![
        create_asset("a", "messages", r#"{"id": "messages__a"}"#, 201),
        get_tags(),
        create_tag("messages", 201),
        tag_asset("messages", "messages__a", 200),
        get_locales(r#"[{"code":"fr"}]"#),
        create_locale(None, 500),
    ];

    assert_thrown(
        write_provider(with_bag, responses).write(&en_a_bag()),
        PROVIDER_EXCEPTION,
        "Unable to create locale \"en\" on Loco.",
    );
}

pub fn write_get_assets_ids_server_error(with_bag: bool) {
    let responses = vec![
        create_asset("a", "messages", r#"{"id": "messages__a"}"#, 201),
        get_tags(),
        create_tag("messages", 201),
        tag_asset("messages", "messages__a", 200),
        get_locales(r#"[{"code":"en"}]"#),
        authed(
            "GET",
            Some("https://localise.biz/api/assets?filter=messages"),
            None,
            None,
            "",
            500,
        ),
    ];

    assert_thrown(
        write_provider(with_bag, responses).write(&en_fr_a_bag()),
        PROVIDER_EXCEPTION,
        "Unable to get assets from Loco.",
    );
}

pub fn write_translate_assets_server_error(with_bag: bool) {
    let responses = vec![
        create_asset("a", "messages", r#"{"id": "messages__a"}"#, 201),
        get_tags(),
        create_tag("messages", 201),
        tag_asset("messages", "messages__a", 200),
        get_locales(r#"[{"code":"en"}]"#),
        get_assets_ids(
            "messages",
            r#"[{"id":"messages__foo.existing_key"},{"id":"messages__a"}]"#,
            200,
        ),
        translate_asset("messages__a", "en", "trans_en_a", 500),
    ];

    assert_thrown(
        write_provider(with_bag, responses).write(&en_fr_a_bag()),
        PROVIDER_EXCEPTION,
        "Unable to add translation for key \"messages__a\" in locale \"en\" to Loco.",
    );
}

/// `foreach ($translatorBag->getCatalogues() as $catalogue)
/// $catalogue->deleteMetadata('', '')`.
fn delete_metadata(bag: &TranslatorBag) {
    for catalogue in bag.get_catalogues() {
        catalogue.delete_metadata(b"", b"");
    }
}

/// `getResponsesForOneLocaleAndOneDomain()`: locale, domain, response
/// content, expected bag.
fn responses_for_one_locale_and_one_domain(
    row: usize,
) -> (&'static str, &'static str, String, TranslatorBag) {
    let (locale, hello, greetings) = [
        ("en", "Hello", "Welcome, {firstname}!"),
        ("fr", "Bonjour", "Bienvenue, {firstname} !"),
    ][row];
    let expected = TranslatorBag::new();
    load(
        &expected,
        &[("index.hello", hello), ("index.greetings", greetings)],
        locale,
        "messages+intl-icu",
    );
    let content = xliff(&[
        ("5fd89b853ee27904dd6c5f67", "index.hello", hello, true),
        (
            "5fd89b8542e5aa5cc27457e2",
            "index.greetings",
            greetings,
            true,
        ),
    ]);
    (locale, "messages+intl-icu", content, expected)
}

pub fn read_for_one_locale_and_one_domain(with_bag: bool, row: usize) {
    let (locale, domain, response_content, expected) = responses_for_one_locale_and_one_domain(row);
    let loaded = xliff_load(
        response_content.as_bytes(),
        locale.as_bytes(),
        domain.as_bytes(),
    );
    let mock = MockLoader::new(move |_, _, _| loaded.clone());

    let provider = create_provider(
        with_bag,
        scoped_client(
            ResponseFactory::response(MockResponse::new(response_content, PhpArray::new())),
            "https://localise.biz/api/",
        ),
        Arc::clone(&mock) as Arc<dyn LoaderInterface>,
        Arc::new(NullLogger),
        "en",
        "localise.biz/api/",
        None,
        None,
    );
    let translator_bag = provider
        .read(
            &PhpArray::list([Value::from(domain)]),
            &PhpArray::list([Value::from(locale)]),
        )
        .unwrap();
    // We don't want to assert equality of metadata here, due to the ArrayLoader usage.
    delete_metadata(&translator_bag);

    assert_catalogues(&expected, &translator_bag);
    assert_eq!(mock.calls(), 1);
}

/// What `getResponsesForManyLocalesAndManyDomains()` yields: locales,
/// domains, response contents by locale and domain, expected bag.
pub struct ManyRow {
    pub locales: Vec<&'static str>,
    pub domains: Vec<&'static str>,
    pub contents: Vec<((&'static str, &'static str), String)>,
    pub expected: TranslatorBag,
}

impl ManyRow {
    pub fn content(&self, locale: &[u8], domain: &[u8]) -> &str {
        &self
            .contents
            .iter()
            .find(|((l, d), _)| l.as_bytes() == locale && d.as_bytes() == domain)
            .unwrap()
            .1
    }

    /// `$this->loader` answering with the XLIFF loader, after checking the
    /// resource is the response content.
    pub fn loader(row: &Arc<Self>) -> Arc<MockLoader> {
        let row = Arc::clone(row);
        MockLoader::new(move |resource, locale, domain| {
            assert_eq!(resource, row.content(locale, domain).as_bytes());
            xliff_load(resource, locale, domain)
        })
    }

    pub fn locales(&self) -> PhpArray {
        PhpArray::list(self.locales.iter().map(|l| Value::from(*l)))
    }

    pub fn domains(&self) -> PhpArray {
        PhpArray::list(self.domains.iter().map(|d| Value::from(*d)))
    }
}

pub fn responses_for_many_locales_and_many_domains() -> ManyRow {
    let expected = TranslatorBag::new();
    load(&expected, &[("index.hello", "Hello")], "en", "messages");
    load(
        &expected,
        &[("index.greetings", "Welcome, {firstname}!")],
        "en",
        "messages+intl-icu",
    );
    load(&expected, &[("index.hello", "Bonjour")], "fr", "messages");
    load(
        &expected,
        &[("index.greetings", "Bienvenue, {firstname} !")],
        "fr",
        "messages+intl-icu",
    );
    load(
        &expected,
        &[
            ("firstname.error", "Firstname must contains only letters."),
            ("lastname.error", "Lastname must contains only letters."),
        ],
        "en",
        "validators",
    );
    load(
        &expected,
        &[
            (
                "firstname.error",
                "Le prénom ne peut contenir que des lettres.",
            ),
            (
                "lastname.error",
                "Le nom de famille ne peut contenir que des lettres.",
            ),
        ],
        "fr",
        "validators",
    );

    let mut contents = Vec::new();
    for (locale, hello, greetings, firstname, lastname) in [
        (
            "en",
            "Hello",
            "Welcome, {firstname}!",
            "Firstname must contains only letters.",
            "Lastname must contains only letters.",
        ),
        (
            "fr",
            "Bonjour",
            "Bienvenue, {firstname} !",
            "Le prénom ne peut contenir que des lettres.",
            "Le nom de famille ne peut contenir que des lettres.",
        ),
    ] {
        contents.push((
            (locale, "messages"),
            xliff(&[("5fd89b853ee27904dd6c5f67", "index.hello", hello, false)]),
        ));
        contents.push((
            (locale, "messages+intl-icu"),
            xliff(&[(
                "5fd89b8542e5aa5cc27457e2",
                "index.greetings",
                greetings,
                true,
            )]),
        ));
        contents.push((
            (locale, "validators"),
            xliff(&[
                (
                    "5fd89b853ee27904dd6c5f68",
                    "firstname.error",
                    firstname,
                    false,
                ),
                ("5fd89b8542e5aa5cc27457e3", "lastname.error", lastname, true),
            ]),
        ));
    }

    ManyRow {
        locales: vec!["en", "fr"],
        domains: vec!["messages", "messages+intl-icu", "validators"],
        contents,
        expected,
    }
}

pub fn read_for_many_locales_and_many_domains(with_bag: bool) {
    let row = Arc::new(responses_for_many_locales_and_many_domains());
    let mut responses = Vec::new();
    for locale in &row.locales {
        for domain in &row.domains {
            responses.push(FactoryItem::Response(MockResponse::new(
                row.content(locale.as_bytes(), domain.as_bytes()),
                PhpArray::new(),
            )));
        }
    }
    let count = responses.len();
    let loader = ManyRow::loader(&row);

    let mut case = ProviderTestCase::default();
    let provider = create_provider(
        with_bag,
        scoped_client(
            ResponseFactory::sequence(responses),
            "https://localise.biz/api/",
        ),
        Arc::clone(&loader) as Arc<dyn LoaderInterface>,
        case.get_logger(),
        "en",
        "localise.biz/api/",
        None,
        None,
    );
    let translator_bag = provider.read(&row.domains(), &row.locales()).unwrap();
    // We don't want to assert equality of metadata here, due to the ArrayLoader usage.
    delete_metadata(&translator_bag);

    assert_catalogues(&row.expected, &translator_bag);
    assert_eq!(loader.calls(), count);
}

/// The last-modified dates of `getResponsesForReadWithLastModified()`.
pub fn last_modified(locale: &str) -> &'static str {
    if locale == "en" {
        "Tue, 16 Nov 2021 11:35:24 GMT"
    } else {
        "Wed, 17 Nov 2021 11:22:33 GMT"
    }
}

/// `getResponsesForReadWithLastModified()`: the rows of
/// `getResponsesForManyLocalesAndManyDomains()`, the expected catalogues
/// with each domain's `last-modified` catalogue metadata.
pub fn responses_for_read_with_last_modified() -> ManyRow {
    let row = responses_for_many_locales_and_many_domains();
    for locale in &row.locales {
        for domain in &row.domains {
            let catalogue = row.expected.catalogue(Some(&PhpString::from(*locale)));
            catalogue.set_catalogue_metadata(
                b"last-modified",
                Value::from(last_modified(locale)),
                domain.as_bytes(),
            );
        }
    }
    row
}

/// The export URL the read requests ask for.
pub fn export_url(locale: &str, domain: &str) -> String {
    format!(
        "https://localise.biz/api/export/locale/{locale}.xlf?filter={}&status=translated%2Cblank-translation",
        String::from_utf8_lossy(&php_value::url::rawurlencode(domain.as_bytes()))
    )
}

/// The responses of a read with the `Last-Modified` header, checking the
/// request headers with `check_headers`.
pub fn last_modified_responses(
    row: &Arc<ManyRow>,
    code: i64,
    check_headers: impl Fn(&str, &[String]) + Clone + Send + Sync + 'static,
) -> Vec<FactoryItem> {
    let mut responses = Vec::new();
    for locale in &row.locales {
        for domain in &row.domains {
            let (locale, domain) = (*locale, *domain);
            let row = Arc::clone(row);
            let check_headers = check_headers.clone();
            responses.push(callback(move |method, url, options| {
                assert_eq!(method, "GET");
                assert_eq!(url, export_url(locale, domain));
                assert_query(
                    options,
                    &[
                        ("filter", domain),
                        ("status", "translated,blank-translation"),
                    ],
                );
                check_headers(locale, &headers(options));

                let mut response_headers = PhpArray::new();
                response_headers.insert("Last-Modified", Value::from(last_modified(locale)));
                let mut info = PhpArray::new();
                info.insert("http_code", Value::Int(code));
                info.insert("response_headers", Value::Array(response_headers));
                MockResponse::new(row.content(locale.as_bytes(), domain.as_bytes()), info)
            }));
        }
    }
    responses
}

fn read_with_last_modified_with_bag() {
    let row = Arc::new(responses_for_read_with_last_modified());
    let responses = last_modified_responses(&row, 200, |_, headers| {
        assert_eq!(headers, ["Accept: */*"]);
    });
    let count = responses.len();

    let loader = ManyRow::loader(&row);
    let mut case = ProviderTestCase {
        loader: Some(Arc::clone(&loader) as Arc<dyn LoaderInterface>),
        ..ProviderTestCase::default()
    };

    let provider = create_provider(
        true,
        client(responses),
        case.get_loader(),
        case.get_logger(),
        &case.get_default_locale(),
        "localise.biz/api/",
        None,
        None,
    );

    case.translator_bag = Some(provider.read(&row.domains(), &row.locales()).unwrap());

    let responses = last_modified_responses(&row, 304, |locale, headers| {
        assert_eq!(
            headers,
            [
                format!("If-Modified-Since: {}", last_modified(locale)),
                "Accept: */*".to_owned()
            ]
        );
    });

    let provider = create_provider(
        true,
        client(responses),
        case.get_loader(),
        case.get_logger(),
        &case.get_default_locale(),
        "localise.biz/api/",
        Some(case.get_translator_bag() as Arc<dyn TranslatorBagInterface>),
        None,
    );

    let translator_bag = provider.read(&row.domains(), &row.locales()).unwrap();

    assert_catalogues(&row.expected, &translator_bag);
    assert_eq!(loader.calls(), count);
}

pub fn read_does_not_load_local_files(with_bag: bool) {
    let mut case = ProviderTestCase::default();
    let file = std::env::temp_dir().join(format!("sf_loco_{}_{with_bag}", std::process::id()));
    let local = catalogue("en", &[("messages", &[("a", "local")])]);
    std::fs::write(
        &file,
        case.get_xliff_file_dumper()
            .format_catalogue(&local, b"messages", &PhpArray::new())
            .unwrap(),
    )
    .unwrap();

    let provider = create_provider(
        with_bag,
        client(vec![FactoryItem::Response(MockResponse::new(
            file.to_string_lossy().into_owned(),
            PhpArray::new(),
        ))]),
        Arc::new(XliffFileLoader),
        case.get_logger(),
        &case.get_default_locale(),
        "localise.biz/api/",
        None,
        None,
    );

    let result = provider.read(
        &PhpArray::list([Value::from("messages")]),
        &PhpArray::list([Value::from("en")]),
    );
    std::fs::remove_file(&file).unwrap();

    assert_thrown(
        result,
        INVALID_RESOURCE,
        "Loco did not return XLIFF content for locale \"en\" and domain \"messages\".",
    );
}

/// A DELETE request of `$id`, answered with `$code`.
fn delete_request(id: &str, code: i64) -> FactoryItem {
    let url = format!("https://localise.biz/api/assets/{id}.json");
    callback(move |method, u, _| {
        assert_eq!(method, "DELETE");
        assert_eq!(u, url);
        response("", code)
    })
}

fn delete_provider(with_bag: bool, responses: Vec<FactoryItem>) -> LocoProvider {
    let mut case = ProviderTestCase::default();
    create_provider(
        with_bag,
        client(responses),
        case.get_loader(),
        case.get_logger(),
        &case.get_default_locale(),
        "localise.biz/api/",
        None,
        None,
    )
}

pub fn delete_process(with_bag: bool) {
    let translator_bag = bag(vec![
        catalogue(
            "en",
            &[
                ("messages", &[("a", "trans_en_a")]),
                ("validators", &[("post.num_comments", EN_PLURAL)]),
            ],
        ),
        catalogue(
            "fr",
            &[
                ("messages", &[("a", "trans_fr_a")]),
                ("validators", &[("post.num_comments", FR_PLURAL)]),
            ],
        ),
    ]);

    let provider = delete_provider(
        with_bag,
        vec![
            delete_request("messages__a", 200),
            delete_request("validators__post.num_comments", 200),
        ],
    );

    provider.delete(&translator_bag).unwrap();
}

pub fn delete_server_error(with_bag: bool) {
    let provider = delete_provider(with_bag, vec![delete_request("messages__a", 500)]);

    assert_thrown(
        provider.delete(&en_a_bag()),
        PROVIDER_EXCEPTION,
        "Unable to delete translation key \"messages__a\" to Loco.",
    );
}

/// A read of `$locale` whose request is checked against `$url` and
/// `$query`; the mocked loader answers an empty catalogue once.
fn read_once(
    with_bag: bool,
    locale: &str,
    domain: &str,
    url: &'static str,
    query: [(&'static str, &'static str); 2],
    restrict_to_status: Option<&str>,
) {
    let loader = MockLoader::new(|_, _, _| MessageCatalogue::new("fr", PhpArray::new()));
    let mut case = ProviderTestCase {
        loader: Some(Arc::clone(&loader) as Arc<dyn LoaderInterface>),
        ..ProviderTestCase::default()
    };

    let provider = create_provider(
        with_bag,
        client(vec![callback(move |method, u, options| {
            assert_eq!(method, "GET");
            assert_eq!(u, url);
            assert_query(options, &query);

            MockResponse::new(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
                PhpArray::new(),
            )
        })]),
        case.get_loader(),
        case.get_logger(),
        &case.get_default_locale(),
        "localise.biz/api/",
        None,
        restrict_to_status,
    );

    case.translator_bag = Some(
        provider
            .read(
                &PhpArray::list([Value::from(domain)]),
                &PhpArray::list([Value::from(locale)]),
            )
            .unwrap(),
    );
    assert_eq!(loader.calls(), 1);
}

pub fn read_for_all_domains(with_bag: bool) {
    read_once(
        with_bag,
        "fr",
        "*",
        "https://localise.biz/api/export/locale/fr.xlf?filter=&status=translated%2Cblank-translation",
        [("filter", ""), ("status", "translated,blank-translation")],
        None,
    );
}

pub fn read_with_restrict_to_status(with_bag: bool) {
    read_once(
        with_bag,
        "de",
        "messages",
        "https://localise.biz/api/export/locale/de.xlf?filter=messages&status=translated%2Cprovisional",
        [("filter", "messages"), ("status", "translated,provisional")],
        Some("translated,provisional"),
    );
}

#[rstest]
#[case::d0(0)]
#[case::d1(1)]
#[case::d2(2)]
fn testToString(#[case] row: usize) {
    to_string(true, row);
}

#[rstest]
fn testCompleteWriteProcess() {
    complete_write_process(true);
}

#[rstest]
fn testWriteCreateAssetServerError() {
    write_create_asset_server_error(true);
}

#[rstest]
fn testWriteCreateTagServerError() {
    write_create_tag_server_error(true);
}

#[rstest]
fn testWriteTagAssetsServerError() {
    write_tag_assets_server_error(true);
}

#[rstest]
fn testWriteTagAssetsServerErrorWithComma() {
    write_tag_assets_server_error_with_comma(true);
}

#[rstest]
fn testWriteCreateLocaleServerError() {
    write_create_locale_server_error(true);
}

#[rstest]
fn testWriteGetAssetsIdsServerError() {
    write_get_assets_ids_server_error(true);
}

#[rstest]
fn testWriteTranslateAssetsServerError() {
    write_translate_assets_server_error(true);
}

#[rstest]
#[case::d0(0)]
#[case::d1(1)]
fn testReadForOneLocaleAndOneDomain(#[case] row: usize) {
    read_for_one_locale_and_one_domain(true, row);
}

#[rstest]
fn testReadForManyLocalesAndManyDomains() {
    read_for_many_locales_and_many_domains(true);
}

#[rstest]
fn testReadWithLastModified() {
    read_with_last_modified_with_bag();
}

#[rstest]
fn testReadDoesNotLoadLocalFiles() {
    read_does_not_load_local_files(true);
}

#[rstest]
fn testDeleteProcess() {
    delete_process(true);
}

#[rstest]
fn testDeleteServerError() {
    delete_server_error(true);
}

#[rstest]
fn testReadForAllDomains() {
    read_for_all_domains(true);
}

#[rstest]
fn testReadWithRestrictToStatus() {
    read_with_restrict_to_status(true);
}
