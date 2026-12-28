//! LocoProviderTest.php. Each test is a function that takes the form of the
//! provider's constructor, so that `LocoProviderWithoutTranslatorBagTest`
//! and `LocoProviderWithDefaultLocaleTest` run the same bodies with their
//! own `createProvider()`. The mocked loaders count their calls, as
//! PHPUnit's `expects()` does.
//!
//! Upstream: symfony/loco-translation-provider Tests/LocoProviderTest.php

use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use php2rs_rustfony_loco_translation_provider::LocoProvider;
use psr_log::{LoggerInterface, NullLogger};
use rstest::rstest;
use symfony_http_client::mock_http_client::FactoryFn;
use symfony_http_client::{
    FactoryItem, HttpClientInterface, MockHttpClient, MockResponse, Response, ResponseFactory,
    Returned,
};
use symfony_translation::dumper::{FileDumper, XliffFileDumper};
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

/// The `createProvider()` of a test class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// `LocoProviderTest`: a bag (a new one when none is given).
    Bag,
    /// `LocoProviderWithoutTranslatorBagTest`: no bag.
    WithoutBag,
    /// `LocoProviderWithDefaultLocaleTest`: a bag, and the deprecated
    /// constructor.
    DefaultLocale,
}

/// `createProvider($client, $loader, $logger, $defaultLocale, $endpoint,
/// $translatorBag, $restrictToStatus)`.
#[expect(clippy::too_many_arguments, reason = "upstream's createProvider()")]
pub fn create_provider(
    form: Form,
    client: Arc<dyn HttpClientInterface>,
    loader: Arc<dyn LoaderInterface>,
    logger: Arc<dyn LoggerInterface>,
    default_locale: &str,
    endpoint: &str,
    translator_bag: Option<Arc<dyn TranslatorBagInterface>>,
    restrict_to_status: Option<&str>,
) -> LocoProvider {
    let bag =
        || {
            Some(translator_bag.unwrap_or_else(|| {
                Arc::new(TranslatorBag::new()) as Arc<dyn TranslatorBagInterface>
            }))
        };
    let dumper = Some(Arc::new(XliffFileDumper::default()) as Arc<dyn FileDumper>);
    match form {
        Form::Bag => LocoProvider::new(
            client,
            loader,
            logger,
            endpoint,
            bag(),
            restrict_to_status,
            dumper,
        ),
        Form::WithoutBag => LocoProvider::new(
            client,
            loader,
            logger,
            endpoint,
            None,
            restrict_to_status,
            dumper,
        ),
        Form::DefaultLocale => LocoProvider::with_default_locale(
            client,
            loader,
            logger,
            default_locale,
            endpoint,
            bag(),
            restrict_to_status,
            dumper,
        ),
    }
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

/// A callback that checks the method, the URL, the Authorization header and
/// the body (when given), and answers `$response_body` with `$code`.
fn authed(
    method: &'static str,
    url: &'static str,
    body: Option<&'static str>,
    response_body: &'static str,
    code: i64,
) -> FactoryItem {
    callback(move |m, u, options| {
        assert_eq!(m, method);
        assert_eq!(u, url);
        assert_eq!(authorization(options), EXPECTED_AUTH_HEADER);
        if let Some(expected) = body {
            assert_eq!(self::body(options), expected);
        }
        response(response_body, code)
    })
}

fn get_locales(json: &'static str) -> FactoryItem {
    authed("GET", "https://localise.biz/api/locales", None, json, 200)
}

fn create_locale(body: Option<&'static str>, code: i64) -> FactoryItem {
    authed("POST", "https://localise.biz/api/locales", body, "", code)
}

/// An import request of `$domain` in `$locale`, whose XLIFF body has
/// `$resname`.
fn import(
    locale: &'static str,
    domain: &'static str,
    resname: &'static str,
    code: i64,
) -> FactoryItem {
    callback(move |method, _, options| {
        assert_eq!(method, "POST");
        assert_eq!(authorization(options), EXPECTED_AUTH_HEADER);
        assert_query(options, &[("locale", locale), ("tag-new", domain)]);
        let body = body(options);
        for expected in [
            format!("source-language=\"{locale}\""),
            format!("target-language=\"{locale}\""),
            format!("resname=\"{resname}\""),
        ] {
            assert!(body.contains(&expected), "{expected} in {body}");
        }
        response("", code)
    })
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
    XliffFileLoader::default()
        .load(resource, locale, domain)
        .unwrap()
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

fn to_string_provider(form: Form) -> Vec<(LocoProvider, &'static str)> {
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
                form,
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
pub fn to_string(form: Form, row: usize) {
    let (provider, expected) = to_string_provider(form).swap_remove(row);
    assert_eq!(ProviderTestCase::to_string(&provider), expected);
}

/// A provider of the write tests: the scoped mock client, the test case's
/// loader, logger and default locale.
fn write_provider(form: Form, responses: Vec<FactoryItem>) -> LocoProvider {
    let mut case = ProviderTestCase::default();
    create_provider(
        form,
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

pub fn complete_write_process(form: Form) {
    let responses = vec![
        get_locales(r#"[{"code":"en"}]"#),
        create_locale(Some("code=fr"), 201),
        import("en", "messages", "messages__a", 200),
        import("en", "validators", "validators__post.num_comments", 200),
        import("fr", "messages", "messages__a", 200),
        import("fr", "validators", "validators__post.num_comments", 200),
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

    write_provider(form, responses)
        .write(&translator_bag)
        .unwrap();
}

fn en_a_bag() -> TranslatorBag {
    bag(vec![catalogue(
        "en",
        &[("messages", &[("a", "trans_en_a")])],
    )])
}

pub fn write_does_not_create_locales_loco_already_has(form: Form) {
    let responses = vec![
        get_locales(r#"[{"code":"fr-FR"}]"#),
        callback(|method, _, options| {
            assert_eq!(method, "POST");
            assert_query(options, &[("locale", "fr_FR"), ("tag-new", "messages")]);
            response("", 200)
        }),
    ];

    write_provider(form, responses)
        .write(&bag(vec![catalogue(
            "fr_FR",
            &[("messages", &[("a", "trans_fr_a")])],
        )]))
        .unwrap();
}

pub fn write_create_locale_server_error(form: Form) {
    let responses = vec![get_locales("[]"), create_locale(None, 500)];

    assert_thrown(
        write_provider(form, responses).write(&en_a_bag()),
        PROVIDER_EXCEPTION,
        "Unable to create locale \"en\" on Loco.",
    );
}

pub fn write_import_server_error(form: Form) {
    let responses = vec![
        get_locales(r#"[{"code": "en"}]"#),
        callback(|_, _, _| response("", 500)),
    ];

    assert_thrown(
        write_provider(form, responses).write(&en_a_bag()),
        PROVIDER_EXCEPTION,
        "Unable to import domain \"messages\" for locale \"en\" to Loco.",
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

pub fn read_for_one_locale_and_one_domain(form: Form, row: usize) {
    let (locale, domain, response_content, expected) = responses_for_one_locale_and_one_domain(row);
    let loaded = xliff_load(
        response_content.as_bytes(),
        locale.as_bytes(),
        domain.as_bytes(),
    );
    let mock = MockLoader::new(move |_, _, _| loaded.clone());

    let provider = create_provider(
        form,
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

pub fn read_for_many_locales_and_many_domains(form: Form) {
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
        form,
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
        String::from_utf8_lossy(&php2rs_compatibility_tools::value::url::rawurlencode(
            domain.as_bytes()
        ))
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

pub fn read_with_last_modified(form: Form) {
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
        form,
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
        form,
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

pub fn read_does_not_load_local_files(form: Form) {
    let mut case = ProviderTestCase::default();
    let file = std::env::temp_dir().join(format!("sf_loco_{}_{form:?}", std::process::id()));
    let local = catalogue("en", &[("messages", &[("a", "local")])]);
    std::fs::write(
        &file,
        case.get_xliff_file_dumper()
            .format_catalogue(&local, b"messages", &PhpArray::new())
            .unwrap(),
    )
    .unwrap();

    let provider = create_provider(
        form,
        client(vec![FactoryItem::Response(MockResponse::new(
            file.to_string_lossy().into_owned(),
            PhpArray::new(),
        ))]),
        Arc::new(XliffFileLoader::default()),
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

fn delete_provider(form: Form, responses: Vec<FactoryItem>) -> LocoProvider {
    let mut case = ProviderTestCase::default();
    create_provider(
        form,
        client(responses),
        case.get_loader(),
        case.get_logger(),
        &case.get_default_locale(),
        "localise.biz/api/",
        None,
        None,
    )
}

pub fn delete_process(form: Form) {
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
        form,
        vec![
            delete_request("messages__a", 200),
            delete_request("validators__post.num_comments", 200),
        ],
    );

    provider.delete(&translator_bag).unwrap();
}

pub fn delete_server_error(form: Form) {
    let provider = delete_provider(form, vec![delete_request("messages__a", 500)]);

    assert_thrown(
        provider.delete(&en_a_bag()),
        PROVIDER_EXCEPTION,
        "Unable to delete translation key \"messages__a\" to Loco.",
    );
}

/// A read of `$locale` whose request is checked against `$url` and
/// `$query`; the mocked loader answers an empty catalogue once.
fn read_once(
    form: Form,
    domains: &[&'static str],
    locale: &str,
    url: &'static str,
    query: [(&'static str, &'static str); 2],
    restrict_to_status: Option<&str>,
) {
    let loader = MockLoader::new(|_, _, _| MessageCatalogue::new("fr", PhpArray::new()));
    let mut case = ProviderTestCase::default();

    let provider = create_provider(
        form,
        client(vec![callback(move |method, u, options| {
            assert_eq!(method, "GET");
            assert_eq!(u, url);
            assert_query(options, &query);

            response("<?xml version=\"1.0\" encoding=\"UTF-8\"?>", 200)
        })]),
        Arc::clone(&loader) as Arc<dyn LoaderInterface>,
        case.get_logger(),
        &case.get_default_locale(),
        "localise.biz/api/",
        None,
        restrict_to_status,
    );

    provider.read(&list(domains), &list(&[locale])).unwrap();
    assert_eq!(loader.calls(), 1);
}

/// `[$value, ...]`.
fn list(values: &[&str]) -> PhpArray {
    PhpArray::list(values.iter().map(|value| Value::from(*value)))
}

pub fn read_for_all_domains(form: Form, domains: &[&'static str]) {
    let ((), deprecations) = symfony_deprecation_contracts::collect(|| {
        read_once(
            form,
            domains,
            "fr",
            "https://localise.biz/api/export/locale/fr.xlf?filter=&status=translated%2Cblank-translation",
            [("filter", ""), ("status", "translated,blank-translation")],
            None,
        );
    });
    let messages: Vec<String> = deprecations
        .iter()
        .map(|d| String::from_utf8_lossy(&d.message).into_owned())
        .collect();
    assert!(
        messages.contains(
            &"Since symfony/loco-translation-provider 8.2: Passing no domains or \"*\" to \"Symfony\\Component\\Translation\\Bridge\\Loco\\LocoProvider::read\" is deprecated, configure your loco provider domains as an associative array with an empty string key and \"*\" as value.".to_owned()
        ),
        "{messages:?}"
    );
}

pub fn read_with_restrict_to_status(form: Form) {
    read_once(
        form,
        &["messages"],
        "de",
        "https://localise.biz/api/export/locale/de.xlf?filter=messages&status=translated%2Cprovisional",
        [("filter", "messages"), ("status", "translated,provisional")],
        Some("translated,provisional"),
    );
}

/// A provider with the XLIFF loader and the test case's logger.
fn xliff_provider(form: Form, client: Arc<dyn HttpClientInterface>) -> LocoProvider {
    let mut case = ProviderTestCase::default();
    create_provider(
        form,
        client,
        Arc::new(XliffFileLoader::default()),
        case.get_logger(),
        &case.get_default_locale(),
        "localise.biz/api/",
        None,
        None,
    )
}

pub fn read_for_no_locales(form: Form) {
    let export = |locale: &'static str, target: &'static str| {
        callback(move |method, url, _| {
            assert_eq!(method, "GET");
            assert_eq!(url, export_url(locale, "messages"));
            let unit = ("5fd89b853ee27904dd6c5f67", "index.hello", target, false);
            response(&xliff(&[unit]), 200)
        })
    };
    let responses = vec![
        get_locales(r#"[{"code":"en"},{"code":"fr"}]"#),
        export("en", "Hello"),
        export("fr", "Bonjour"),
    ];

    let provider = xliff_provider(
        form,
        scoped_client(
            ResponseFactory::sequence(responses),
            "https://localise.biz/api/",
        ),
    );

    let locales: Vec<PhpString> = provider
        .read(&list(&["messages"]), &PhpArray::new())
        .unwrap()
        .get_catalogues()
        .iter()
        .map(MessageCatalogue::get_locale)
        .collect();
    assert_eq!(locales, ["en", "fr"]);
}

pub fn read_with_domain_mapping(form: Form) {
    let provider = xliff_provider(
        form,
        client(vec![callback(|_, _, options| {
            assert_eq!(filter(options), "foo");
            let unit = (
                "5fd89b853ee27904dd6c5f67",
                "foo__index.hello",
                "Hello",
                false,
            );
            response(&xliff(&[unit]), 200)
        })]),
    );

    let translator_bag = provider
        .read(&pairs(&[("foo", "bar")]), &list(&["en"]))
        .unwrap();
    let catalogue = translator_bag.get_catalogue(Some("en")).unwrap();
    assert_eq!(catalogue.get_domains(), list(&["bar"]));
    assert_eq!(
        catalogue.all(Some(b"bar")),
        pairs(&[("index.hello", "Hello")])
    );
}

/// `$options['query']['filter']`.
fn filter(options: &PhpArray) -> String {
    string(at(options, &[Key::from("query"), Key::from("filter")]))
}

pub fn read_with_domains_and_filters_mixed(form: Form) {
    let filters = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&filters);
    let answer: FactoryFn = Arc::new(move |_, _, options| {
        seen.lock().unwrap().push(filter(options));
        Ok(Returned::Response(response(&xliff(&[]), 200)))
    });
    let provider = xliff_provider(form, repeated(answer));

    let mut domains = list(&["messages"]);
    domains.insert("foo", Value::from("bar"));
    provider.read(&domains, &list(&["en"])).unwrap();

    assert_eq!(*filters.lock().unwrap(), ["messages", "foo"]);
}

/// `new MockHttpClient($callback, 'https://localise.biz/api/')`.
fn repeated(answer: FactoryFn) -> Arc<dyn HttpClientInterface> {
    Arc::new(MockHttpClient::new(
        ResponseFactory::Callback(answer),
        Some("https://localise.biz/api/"),
    ))
}

/// A mocked logger that keeps its warnings.
#[derive(Default)]
struct Warnings(Mutex<Vec<String>>);

impl LoggerInterface for Warnings {
    fn log(&self, level: psr_log::LogLevel, message: &str, _context: psr_log::Context) {
        if level == psr_log::LogLevel::Warning {
            self.0.lock().unwrap().push(message.to_owned());
        }
    }
}

pub fn read_for_locale_that_does_not_exist(form: Form) {
    let logger = Arc::new(Warnings::default());
    let mut case = ProviderTestCase::default();
    let provider = create_provider(
        form,
        repeated(Arc::new(|_, _, _| {
            Ok(Returned::Response(response("", 404)))
        })),
        case.get_loader(),
        Arc::clone(&logger) as Arc<dyn LoggerInterface>,
        &case.get_default_locale(),
        "localise.biz/api/",
        None,
        None,
    );

    let translator_bag = provider
        .read(&list(&["messages", "validators"]), &list(&["de"]))
        .unwrap();

    assert_eq!(translator_bag.get_catalogues().len(), 0);
    assert_eq!(
        *logger.0.lock().unwrap(),
        ["Locale \"de\" does not exist in your Loco project."]
    );
}

#[rstest]
#[case::d0(0)]
#[case::d1(1)]
#[case::d2(2)]
fn testToString(#[case] row: usize) {
    to_string(Form::Bag, row);
}

#[rstest]
#[case::d0(0)]
#[case::d1(1)]
fn testReadForOneLocaleAndOneDomain(#[case] row: usize) {
    read_for_one_locale_and_one_domain(Form::Bag, row);
}

#[rstest]
#[case::d0(&[])]
#[case::d1(&["*"])]
fn testReadForAllDomains(#[case] domains: &[&'static str]) {
    read_for_all_domains(Form::Bag, domains);
}

#[rstest]
fn testCompleteWriteProcess() {
    complete_write_process(Form::Bag);
}

#[rstest]
fn testWriteDoesNotCreateLocalesLocoAlreadyHas() {
    write_does_not_create_locales_loco_already_has(Form::Bag);
}

#[rstest]
fn testWriteCreateLocaleServerError() {
    write_create_locale_server_error(Form::Bag);
}

#[rstest]
fn testWriteImportServerError() {
    write_import_server_error(Form::Bag);
}

#[rstest]
fn testReadForManyLocalesAndManyDomains() {
    read_for_many_locales_and_many_domains(Form::Bag);
}

#[rstest]
fn testReadForNoLocales() {
    read_for_no_locales(Form::Bag);
}

#[rstest]
fn testReadWithLastModified() {
    read_with_last_modified(Form::Bag);
}

#[rstest]
fn testReadDoesNotLoadLocalFiles() {
    read_does_not_load_local_files(Form::Bag);
}

#[rstest]
fn testDeleteProcess() {
    delete_process(Form::Bag);
}

#[rstest]
fn testDeleteServerError() {
    delete_server_error(Form::Bag);
}

#[rstest]
fn testReadWithRestrictToStatus() {
    read_with_restrict_to_status(Form::Bag);
}

#[rstest]
fn testReadWithDomainMapping() {
    read_with_domain_mapping(Form::Bag);
}

#[rstest]
fn testReadWithDomainsAndFiltersMixed() {
    read_with_domains_and_filters_mixed(Form::Bag);
}

#[rstest]
fn testReadForLocaleThatDoesNotExistWarnsOnceAndReturnsAnEmptyBag() {
    read_for_locale_that_does_not_exist(Form::Bag);
}
