//! PoEditorProviderTest.php. The provider's client is a mock one with the
//! credentials that `PoEditorHttpClient` adds; the callbacks compare the
//! encoded body as upstream's do.
//!
//! Upstream: symfony/po-editor-translation-provider Tests/PoEditorProviderTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_po_editor_translation_provider::{PoEditorHttpClient, PoEditorProvider};
use psr_log::{Context, LogLevel, LoggerInterface, NullLogger};
use rstest::rstest;
use symfony_http_client::{
    FactoryItem, JsonMockResponse, MockHttpClient, MockResponse, Response, ResponseFactory,
    Returned,
};
use symfony_translation::dumper::{FileDumper, XliffFileDumper};
use symfony_translation::exception::Error;
use symfony_translation::loader::{ArrayLoader, LoaderInterface, XliffFileLoader};
use symfony_translation::message_catalogue::MessageCatalogue;
use symfony_translation::provider::ProviderInterface;
use symfony_translation::test::ProviderTestCase;
use symfony_translation::translator_bag::{TranslatorBag, TranslatorBagInterface};

const BASE_URI: &str = "https://api.poeditor.com/v2/";
const DOWNLOAD_URL: &str =
    "https://api.poeditor.com/v2/download/file/xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";
const EN_PLURAL: &str = "{count, plural, one {# comment} other {# comments}}";
const FR_PLURAL: &str = "{count, plural, one {# commentaire} other {# commentaires}}";

/// `createProvider($client, $loader, $logger, $defaultLocale, $endpoint)`.
fn create_provider(
    client: Arc<MockHttpClient>,
    loader: Arc<dyn LoaderInterface>,
    logger: Arc<dyn LoggerInterface>,
    endpoint: &str,
) -> PoEditorProvider {
    let client = PoEditorHttpClient::create(
        client,
        &format!("https://{endpoint}/v2/"),
        b"API_KEY",
        b"PROJECT_ID",
    )
    .unwrap();
    let default_locale = ProviderTestCase::default().get_default_locale();
    PoEditorProvider::new(Arc::new(client), loader, logger, &default_locale, endpoint)
}

/// `new MockHttpClient($responses, 'https://api.poeditor.com/v2/')`.
fn mock_client(responses: ResponseFactory) -> Arc<MockHttpClient> {
    Arc::new(MockHttpClient::new(responses, Some(BASE_URI)))
}

/// The provider of most tests, with an `ArrayLoader`.
fn provider(client: &Arc<MockHttpClient>) -> PoEditorProvider {
    create_provider(
        Arc::clone(client),
        Arc::new(ArrayLoader),
        Arc::new(NullLogger),
        "api.poeditor.com",
    )
}

/// The provider of the read tests, with an `XliffFileLoader`.
fn xliff_provider(client: &Arc<MockHttpClient>) -> PoEditorProvider {
    create_provider(
        Arc::clone(client),
        Arc::new(XliffFileLoader::default()),
        Arc::new(NullLogger),
        "api.poeditor.com",
    )
}

/// The `error()` messages of the mocked logger.
#[derive(Default)]
struct RecordingLogger(Mutex<Vec<String>>);

impl LoggerInterface for RecordingLogger {
    fn log(&self, level: LogLevel, message: &str, _context: Context) {
        assert!(matches!(level, LogLevel::Error));
        self.0.lock().unwrap().push(message.to_owned());
    }
}

fn decode(json: &str) -> Value {
    php2rs_compatibility_tools::value::json::decode_assoc(json.as_bytes(), 512, false).unwrap()
}

fn json(json: &str) -> Response {
    JsonMockResponse::new(&decode(json), PhpArray::new()).unwrap()
}

/// `createSuccessResponse($result)`.
fn success(result: Option<&str>) -> Response {
    let result = result.map_or_else(String::new, |result| format!(r#", "result": {result}"#));
    json(&format!(
        r#"{{"response": {{"status": "success", "code": "200", "message": "OK"}}{result}}}"#
    ))
}

fn exported(file: &str) -> Response {
    success(Some(&format!(
        r#"{{"url": "https://api.poeditor.com/v2/download/file/{file}"}}"#
    )))
}

/// `createXliffResponse($locale, $id, $translation)`.
fn xliff_response(locale: &str, id: &str, translation: &str) -> Response {
    MockResponse::new(xliff(locale, &[(id, translation)]), PhpArray::new())
}

fn xliff(target_language: &str, units: &[(&str, &str)]) -> String {
    let units: Vec<String> = units
        .iter()
        .map(|(id, target)| {
            format!(
                "      <trans-unit id=\"{id}\" resname=\"{id}\">\n        <source>{id}</source>\n        <target>{target}</target>\n      </trans-unit>\n"
            )
        })
        .collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<xliff version=\"1.2\" xmlns=\"urn:oasis:names:tc:xliff:document:1.2\">\n  <file source-language=\"en\" target-language=\"{target_language}\" datatype=\"plaintext\" original=\"ng2.template\">\n    <body>\n{}    </body>\n  </file>\n</xliff>",
        units.concat()
    )
}

fn text(value: &Value) -> String {
    value
        .to_php_string()
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

/// `$options['body']`.
fn body(options: &PhpArray) -> String {
    text(options.get(&Key::from("body")).unwrap())
}

/// A callback that checks a `POST` to `$endpoint` and gives its body to
/// `check`.
fn call(
    endpoint: &'static str,
    check: impl Fn(&str) + Send + Sync + 'static,
    response: Response,
) -> FactoryItem {
    FactoryItem::Callback(Arc::new(move |method, url, options| {
        assert_eq!(method, "POST");
        assert_eq!(
            String::from_utf8_lossy(url),
            format!("{BASE_URI}{endpoint}")
        );
        check(&body(options));
        Ok(Returned::Response(Arc::clone(&response)))
    }))
}

/// `http_build_query(['api_token' => 'API_KEY', 'id' => 'PROJECT_ID',
/// ...$entries])`.
fn query(entries: &[(&str, Value)]) -> String {
    let mut data = PhpArray::new();
    data.insert("api_token", Value::from("API_KEY"));
    data.insert("id", Value::from("PROJECT_ID"));
    for (key, value) in entries {
        data.insert(*key, value.clone());
    }
    String::from_utf8(
        php2rs_compatibility_tools::value::url::http_build_query(&data, b"&").unwrap(),
    )
    .unwrap()
}

/// A callback that checks the whole body.
fn call_with(endpoint: &'static str, entries: &[(&str, Value)], response: Response) -> FactoryItem {
    let expected = query(entries);
    call(endpoint, move |body| assert_eq!(body, expected), response)
}

/// `json_encode()` of the document.
fn encoded(json: &str) -> Value {
    let encoded = php2rs_compatibility_tools::value::json::encode(&decode(json), 0, 512).unwrap();
    Value::from(encoded.json.unwrap())
}

fn list(values: &[&str]) -> PhpArray {
    PhpArray::list(values.iter().map(|v| Value::from(*v)))
}

fn pairs(entries: &[(&str, &str)]) -> PhpArray {
    entries
        .iter()
        .map(|(key, value)| (Key::from(*key), Value::from(*value)))
        .collect()
}

fn catalogue(locale: &str, domains: &[(&str, &[(&str, &str)])]) -> MessageCatalogue {
    let messages = domains
        .iter()
        .map(|(domain, messages)| (Key::from(*domain), Value::Array(pairs(messages))))
        .collect();
    MessageCatalogue::new(locale, messages)
}

fn bag(catalogues: Vec<MessageCatalogue>) -> TranslatorBag {
    let bag = TranslatorBag::new();
    for catalogue in catalogues {
        bag.add_catalogue(catalogue).unwrap();
    }
    bag
}

/// `$arrayLoader->load($messages, $locale, $domain)`.
fn array_load(messages: &[(&str, &str)], locale: &str, domain: &str) -> MessageCatalogue {
    ArrayLoader::load_array(&pairs(messages), locale.as_bytes(), domain.as_bytes())
}

/// The bag of the write and delete tests.
fn two_locales() -> TranslatorBag {
    bag(vec![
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
    ])
}

fn assert_count(expected: usize, client: &MockHttpClient) {
    assert_eq!(
        usize::try_from(client.get_requests_count()).unwrap(),
        expected
    );
}

/// Deletes the read catalogues' metadata, then `$this->assertEquals(
/// $expected->getCatalogues(), $actual->getCatalogues())`.
fn assert_catalogues(expected: &TranslatorBag, actual: &TranslatorBag) {
    let expected = expected.get_catalogues();
    let actual = actual.get_catalogues();
    for catalogue in &actual {
        catalogue.delete_metadata(b"", b"");
    }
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

fn locales_of(bag: &TranslatorBag) -> Vec<String> {
    bag.get_catalogues()
        .iter()
        .map(|catalogue| catalogue.get_locale().to_string_lossy().into_owned())
        .collect()
}

/// `$this->assertSame(['index.hello' => $message],
/// $bag->getCatalogue($locale)->all('messages'))`.
fn assert_hello(bag: &TranslatorBag, locale: &str, message: &str) {
    assert_eq!(
        bag.get_catalogue(Some(locale))
            .unwrap()
            .all(Some(b"messages")),
        pairs(&[("index.hello", message)])
    );
}

/// `$this->assertEqualsCanonicalizing(['messages', 'validators'],
/// $bag->getCatalogue('en')->getDomains())`.
fn assert_both_domains(bag: &TranslatorBag) {
    let domains = bag.get_catalogue(Some("en")).unwrap().get_domains();
    let mut domains: Vec<String> = domains.values().map(text).collect();
    domains.sort();
    assert_eq!(domains, ["messages", "validators"]);
}

#[rstest]
#[case::d0("api.poeditor.com", "poeditor://api.poeditor.com")]
#[case::d1("example.com", "poeditor://example.com")]
#[case::d2("example.com:99", "poeditor://example.com:99")]
fn testToString(#[case] endpoint: &str, #[case] expected: &str) {
    let provider = create_provider(
        Arc::new(MockHttpClient::new(ResponseFactory::None, None)),
        Arc::new(ArrayLoader),
        Arc::new(NullLogger),
        endpoint,
    );
    assert_eq!(ProviderTestCase::to_string(&provider), expected);
}

#[rstest]
fn testCompleteWriteProcess() {
    let translations = |language: &str, a: &str, comments: &str| {
        call_with(
            "translations/add",
            &[
                ("language", Value::from(language)),
                (
                    "data",
                    encoded(&format!(
                        r#"[
                            {{"term": "a", "context": "messages", "translation": {{"content": "{a}"}}}},
                            {{"term": "post.num_comments", "context": "validators", "translation": {{"content": "{comments}"}}}}
                        ]"#
                    )),
                ),
            ],
            success(None),
        )
    };
    let client = mock_client(ResponseFactory::sequence(vec![
        call_with(
            "languages/list",
            &[],
            success(Some(r#"{"languages": [{"code": "en"}, {"code": "fr"}]}"#)),
        ),
        call_with(
            "terms/add",
            &[(
                "data",
                encoded(
                    r#"[
                        {"term": "a", "reference": "a", "tags": ["messages"], "context": "messages"},
                        {"term": "post.num_comments", "reference": "post.num_comments", "tags": ["validators"], "context": "validators"}
                    ]"#,
                ),
            )],
            success(None),
        ),
        translations("en", "trans_en_a", EN_PLURAL),
        translations("fr", "trans_fr_a", FR_PLURAL),
    ]));

    provider(&client).write(&two_locales()).unwrap();

    assert_count(4, &client);
}

/// A bag with the message `a` for each locale.
fn bag_of(locales: &[&str]) -> TranslatorBag {
    bag(locales
        .iter()
        .map(|locale| {
            catalogue(
                locale,
                &[("messages", &[("a", &format!("trans_{locale}_a"))])],
            )
        })
        .collect())
}

#[rstest]
fn testWriteAddsMissingLanguages() {
    let add_language = |language: &str| {
        call_with(
            "languages/add",
            &[("language", Value::from(language))],
            success(None),
        )
    };
    let client = mock_client(ResponseFactory::sequence(vec![
        FactoryItem::Response(success(Some(r#"{"languages": [{"code": "en"}]}"#))),
        add_language("fr"),
        add_language("de"),
        call("terms/add", |_| {}, success(None)),
        call("translations/add", |_| {}, success(None)),
        call("translations/add", |_| {}, success(None)),
        call("translations/add", |_| {}, success(None)),
    ]));

    provider(&client)
        .write(&bag_of(&["en", "fr", "de"]))
        .unwrap();

    assert_count(7, &client);
}

#[rstest]
fn testWriteLogsLanguageThatCannotBeAdded() {
    let client = mock_client(ResponseFactory::sequence(vec![
        FactoryItem::Response(success(Some(r#"{"languages": [{"code": "en"}]}"#))),
        FactoryItem::Response(json(
            r#"{"response": {"status": "fail", "code": "4043", "message": "Wrong language code"}}"#,
        )),
        FactoryItem::Response(success(None)),
        FactoryItem::Response(success(None)),
        FactoryItem::Response(success(None)),
    ]));
    let logger = Arc::new(RecordingLogger::default());

    let provider = create_provider(
        Arc::clone(&client),
        Arc::new(ArrayLoader),
        Arc::clone(&logger) as Arc<dyn LoggerInterface>,
        "api.poeditor.com",
    );
    provider.write(&bag_of(&["en", "fr"])).unwrap();

    let errors = logger.0.lock().unwrap();
    assert_eq!(errors.len(), 1);
    assert!(
        errors[0].starts_with("Unable to add the \"fr\" language to POEditor: "),
        "{}",
        errors[0]
    );
    drop(errors);
    assert_count(5, &client);
}

/// `rtrim($endpoint.' '.($body['language'] ?? ''))`.
fn endpoint_and_language(endpoint: &str, options: &PhpArray) -> String {
    let body = php2rs_compatibility_tools::value::vars::parse_str(body(options).as_bytes());
    let language = body
        .get(&Key::from("language"))
        .map_or_else(String::new, text);
    format!("{endpoint} {language}").trim_end().to_owned()
}

#[rstest]
fn testWriteUsesThePoEditorLanguageCodes() {
    let requests: Arc<Mutex<Vec<String>>> = Arc::default();
    let recorded = Arc::clone(&requests);
    let client = mock_client(ResponseFactory::callback(move |_method, url, options| {
        let url = String::from_utf8_lossy(url);
        recorded.lock().unwrap().push(endpoint_and_language(
            url.strip_prefix(BASE_URI).unwrap(),
            options,
        ));

        Ok(Returned::Response(success(Some(
            r#"{"languages": [{"code": "en"}, {"code": "pt-br"}, {"code": "zh-Hans"}]}"#,
        ))))
    }));

    provider(&client)
        .write(&bag_of(&["en", "pt_BR", "zh_Hans", "de_AT"]))
        .unwrap();

    assert_eq!(
        *requests.lock().unwrap(),
        [
            "languages/list",
            "languages/add de-at",
            "terms/add",
            "translations/add en",
            "translations/add pt-br",
            "translations/add zh-Hans",
            "translations/add de-at",
        ]
    );
}

/// A loader whose `load()` checks each call's arguments against the next
/// expected ones and answers the `XliffFileLoader`'s catalogue.
struct ConsecutiveLoader {
    expected: Mutex<Vec<(String, String, String)>>,
}

impl LoaderInterface for ConsecutiveLoader {
    fn load(
        &self,
        resource: &[u8],
        locale: &[u8],
        domain: &[u8],
    ) -> Result<MessageCatalogue, Error> {
        let mut expected = self.expected.lock().unwrap();
        assert!(!expected.is_empty(), "load() called too often");
        let arguments = [resource, locale, domain].map(|a| String::from_utf8_lossy(a).into_owned());
        assert_eq!(<[String; 3]>::from(expected.remove(0)), arguments);
        XliffFileLoader::default().load(resource, locale, domain)
    }
}

/// Reads each domain of each locale, with the loader calls checked.
fn read_with_checked_loader(
    locales: &[&str],
    domains: &[&str],
    content: impl Fn(&str, &str) -> String,
    expected: &TranslatorBag,
) {
    let languages: Vec<String> = locales
        .iter()
        .map(|locale| format!(r#"{{"code": "{locale}"}}"#))
        .collect();
    let mut responses = vec![FactoryItem::Response(success(Some(&format!(
        r#"{{"languages": [{}]}}"#,
        languages.join(", ")
    ))))];
    let mut downloads = Vec::new();
    let mut arguments = Vec::new();
    for locale in locales {
        for domain in domains {
            responses.push(FactoryItem::Response(success(Some(&format!(
                r#"{{"url": "{DOWNLOAD_URL}"}}"#
            )))));
            let content = content(locale, domain);
            downloads.push(FactoryItem::Response(MockResponse::new(
                content.clone(),
                PhpArray::new(),
            )));
            arguments.push((content, (*locale).to_owned(), (*domain).to_owned()));
        }
    }
    responses.extend(downloads);

    let loader = Arc::new(ConsecutiveLoader {
        expected: Mutex::new(arguments),
    });
    let provider = create_provider(
        mock_client(ResponseFactory::sequence(responses)),
        Arc::clone(&loader) as Arc<dyn LoaderInterface>,
        Arc::new(NullLogger),
        "api.poeditor.com",
    );

    let translator_bag = provider.read(&list(domains), &list(locales)).unwrap();

    // $loader->expects($this->exactly(...))
    assert!(loader.expected.lock().unwrap().is_empty());
    assert_catalogues(expected, &translator_bag);
}

#[rstest]
#[case::d0("en", "Hello", "Welcome, {firstname}!")]
#[case::d1("fr", "Bonjour", "Bienvenue, {firstname} !")]
fn testReadForOneLocaleAndOneDomain(
    #[case] locale: &str,
    #[case] hello: &str,
    #[case] greetings: &str,
) {
    let messages = [("index.hello", hello), ("index.greetings", greetings)];
    let expected = bag(vec![array_load(&messages, locale, "messages")]);

    read_with_checked_loader(
        &[locale],
        &["messages"],
        |locale, _| xliff(locale, &messages),
        &expected,
    );
}

#[rstest]
fn testReadDoesNotLoadLocalFiles() {
    let file = std::env::temp_dir().join(format!("sf_poeditor_{}", std::process::id()));
    let content = XliffFileDumper::new("xlf")
        .format_catalogue(
            &catalogue("en", &[("messages", &[("a", "local")])]),
            b"messages",
            &PhpArray::new(),
        )
        .unwrap();
    std::fs::write(&file, &content).unwrap();

    let client = mock_client(ResponseFactory::sequence(vec![
        FactoryItem::Response(success(Some(r#"{"languages": [{"code": "en"}]}"#))),
        FactoryItem::Response(success(Some(&format!(r#"{{"url": "{DOWNLOAD_URL}"}}"#)))),
        FactoryItem::Response(MockResponse::new(
            file.to_string_lossy().into_owned(),
            PhpArray::new(),
        )),
    ]));

    let result = xliff_provider(&client).read(&list(&["messages"]), &list(&["en"]));
    std::fs::remove_file(&file).unwrap();

    let thrown = result.unwrap_err();
    assert_eq!(
        thrown.class,
        "Symfony\\Component\\Translation\\Exception\\InvalidResourceException"
    );
    assert_eq!(
        thrown.message.to_string_lossy(),
        "POEditor did not return XLIFF content for locale \"en\" and domain \"messages\"."
    );
}

#[rstest]
#[case::d0(&["en", "fr"], &["messages", "validators"])]
fn testReadForManyLocalesAndManyDomains(#[case] locales: &[&str], #[case] domains: &[&str]) {
    let messages = |locale: &str, domain: &str| match (locale, domain) {
        ("en", "messages") => [
            ("index.hello", "Hello"),
            ("index.greetings", "Welcome, {firstname}!"),
        ],
        ("en", _) => [
            ("firstname.error", "Firstname must contains only letters."),
            ("lastname.error", "Lastname must contains only letters."),
        ],
        (_, "messages") => [
            ("index.hello", "Bonjour"),
            ("index.greetings", "Bienvenue, {firstname} !"),
        ],
        _ => [
            (
                "firstname.error",
                "Le prénom ne peut contenir que des lettres.",
            ),
            (
                "lastname.error",
                "Le nom de famille ne peut contenir que des lettres.",
            ),
        ],
    };
    let mut catalogues = Vec::new();
    for domain in domains {
        for locale in locales {
            catalogues.push(array_load(&messages(locale, domain), locale, domain));
        }
    }

    read_with_checked_loader(
        locales,
        domains,
        |locale, domain| xliff(locale, &messages(locale, domain)),
        &bag(catalogues),
    );
}

#[rstest]
fn testReadWithoutLocales() {
    let export = |locale: &str| {
        call_with(
            "projects/export",
            &[
                ("language", Value::from(locale)),
                ("type", Value::from("xlf")),
                ("filters", encoded(r#"["translated"]"#)),
                ("tags", encoded(r#"["messages"]"#)),
            ],
            exported(locale),
        )
    };
    let client = mock_client(ResponseFactory::sequence(vec![
        call(
            "languages/list",
            |_| {},
            success(Some(r#"{"languages": [{"code": "en"}, {"code": "fr"}]}"#)),
        ),
        export("en"),
        export("fr"),
        FactoryItem::Response(xliff_response("en", "index.hello", "Hello")),
        FactoryItem::Response(xliff_response("fr", "index.hello", "Bonjour")),
    ]));

    let translator_bag = xliff_provider(&client)
        .read(&list(&["messages"]), &PhpArray::new())
        .unwrap();

    assert_eq!(locales_of(&translator_bag), ["en", "fr"]);
    assert_hello(&translator_bag, "fr", "Bonjour");
    assert_count(5, &client);
}

#[rstest]
fn testReadWithoutLocalesNamesTheCataloguesAfterTheSymfonyLocales() {
    let export = |language: &'static str| {
        call(
            "projects/export",
            move |body| assert!(body.contains(&format!("&language={language}&")), "{body}"),
            exported(language),
        )
    };
    let client = mock_client(ResponseFactory::sequence(vec![
        FactoryItem::Response(success(Some(
            r#"{"languages": [{"code": "pt-br"}, {"code": "zh-Hans"}, {"code": "sr-cyrl"}]}"#,
        ))),
        export("pt-br"),
        export("zh-Hans"),
        export("sr-cyrl"),
        FactoryItem::Response(xliff_response("pt-br", "index.hello", "Ola")),
        FactoryItem::Response(xliff_response("zh-Hans", "index.hello", "Nihao")),
        FactoryItem::Response(xliff_response("sr-cyrl", "index.hello", "Zdravo")),
    ]));

    let translator_bag = xliff_provider(&client)
        .read(&list(&["messages"]), &PhpArray::new())
        .unwrap();

    assert_eq!(locales_of(&translator_bag), ["pt_BR", "zh_Hans", "sr_Cyrl"]);
    assert_hello(&translator_bag, "pt_BR", "Ola");
    assert_count(7, &client);
}

#[rstest]
fn testReadSendsThePoEditorLanguageCodeAndKeepsTheRequestedLocale() {
    let requests: Arc<Mutex<Vec<String>>> = Arc::default();
    let recorded = Arc::clone(&requests);
    let client = mock_client(ResponseFactory::callback(move |_method, url, options| {
        let url = String::from_utf8_lossy(url);
        let endpoint = url.strip_prefix(BASE_URI).unwrap();

        if endpoint.starts_with("download/") {
            return Ok(Returned::Response(xliff_response(
                "pt-br",
                "index.hello",
                "Ola",
            )));
        }

        recorded
            .lock()
            .unwrap()
            .push(endpoint_and_language(endpoint, options));

        Ok(Returned::Response(if endpoint == "languages/list" {
            success(Some(
                r#"{"languages": [{"code": "en"}, {"code": "pt-br"}]}"#,
            ))
        } else {
            exported("pt-br")
        }))
    }));

    let translator_bag = xliff_provider(&client)
        .read(&list(&["messages"]), &list(&["pt_BR"]))
        .unwrap();

    assert_eq!(
        *requests.lock().unwrap(),
        ["languages/list", "projects/export pt-br"]
    );
    assert_hello(&translator_bag, "pt_BR", "Ola");
}

/// The responses of a read of the domains `messages` and `validators` of
/// `en`, after `terms/list`.
fn read_both_domains(list_terms: FactoryItem) {
    let export = |domain: &'static str| {
        call(
            "projects/export",
            move |body| {
                // '&tags='.urlencode(json_encode([$domain]))
                assert!(
                    body.ends_with(&format!("&tags=%5B%22{domain}%22%5D")),
                    "{body}"
                );
            },
            exported(domain),
        )
    };
    let client = mock_client(ResponseFactory::sequence(vec![
        list_terms,
        FactoryItem::Response(success(Some(r#"{"languages": [{"code": "en"}]}"#))),
        export("messages"),
        export("validators"),
        FactoryItem::Response(xliff_response("en", "index.hello", "Hello")),
        FactoryItem::Response(xliff_response(
            "en",
            "firstname.error",
            "Firstname must contains only letters.",
        )),
    ]));

    let translator_bag = xliff_provider(&client)
        .read(&PhpArray::new(), &list(&["en"]))
        .unwrap();

    assert_both_domains(&translator_bag);
    assert_count(6, &client);
}

#[rstest]
fn testReadWithoutDomains() {
    read_both_domains(call_with(
        "terms/list",
        &[],
        success(Some(
            r#"{"terms": [
                {"term": "index.hello", "context": "messages", "tags": ["messages"]},
                {"term": "firstname.error", "context": "validators", "tags": ["validators"]},
                {"term": "index.greetings", "context": "messages", "tags": ["messages"]},
                {"term": "no.tag", "context": "messages", "tags": []}
            ]}"#,
        )),
    ));
}

#[rstest]
fn testReadWithoutDomainsUsesTheTagsOfTheTerms() {
    read_both_domains(FactoryItem::Response(success(Some(
        r#"{"terms": [
            {"term": "index.hello", "context": "", "tags": ["messages"]},
            {"term": "firstname.error", "context": "", "tags": ["validators", "messages"]},
            {"term": "no.tag", "context": "", "tags": []}
        ]}"#,
    ))));
}

#[rstest]
fn testReadWithoutDomainsAndLocalesFromAnEmptyProject() {
    let client = mock_client(ResponseFactory::sequence(vec![
        FactoryItem::Response(success(Some(r#"{"terms": []}"#))),
        FactoryItem::Response(success(Some(r#"{"languages": []}"#))),
    ]));

    let translator_bag = provider(&client)
        .read(&PhpArray::new(), &PhpArray::new())
        .unwrap();

    assert_eq!(translator_bag.get_catalogues().len(), 0);
    assert_count(2, &client);
}

#[rstest]
#[case::d0("terms/list", "Unable to list the translation keys on POEditor: ")]
#[case::d1("languages/list", "Unable to list the languages on POEditor: ")]
fn testReadWithoutDomainsAndLocalesThrowsWhenTheProjectCannotBeListed(
    #[case] failing_endpoint: &'static str,
    #[case] expected_message: &str,
) {
    let client = mock_client(ResponseFactory::callback(move |_method, url, _options| {
        Ok(Returned::Response(
            if url.ends_with(failing_endpoint.as_bytes()) {
                json(
                    r#"{"response": {"status": "fail", "code": "4011", "message": "Invalid API Token"}}"#,
                )
            } else {
                success(Some(r#"{"terms": [{"term": "a", "tags": ["messages"]}]}"#))
            },
        ))
    }));

    let thrown = provider(&client)
        .read(&PhpArray::new(), &PhpArray::new())
        .unwrap_err();

    assert_eq!(
        thrown.class,
        "Symfony\\Component\\Translation\\Exception\\ProviderException"
    );
    let message = thrown.message.to_string_lossy();
    assert!(message.contains(expected_message), "{message}");
}

#[rstest]
fn testDeleteProcess() {
    let client = mock_client(ResponseFactory::sequence(vec![call_with(
        "terms/delete",
        &[(
            "data",
            encoded(
                r#"[
                    {"term": "a", "context": "messages"},
                    {"term": "post.num_comments", "context": "validators"}
                ]"#,
            ),
        )],
        success(None),
    )]));

    provider(&client).delete(&two_locales()).unwrap();

    assert_count(1, &client);
}
