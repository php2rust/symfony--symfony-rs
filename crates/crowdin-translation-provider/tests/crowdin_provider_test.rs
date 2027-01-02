//! CrowdinProviderTest.php. The mocked loggers record their calls, as
//! PHPUnit's `expects()` checks them; `assertStringMatchesFormat()` is
//! [`assert_string_matches_format`] (`%s` only, as the tests use).
//!
//! Upstream: symfony/crowdin-translation-provider Tests/CrowdinProviderTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use php2rs_rustfony_crowdin_translation_provider::CrowdinProvider;
use psr_log::{Context, LogLevel, LoggerInterface, NullLogger};
use rstest::rstest;
use symfony_http_client::mock_http_client::FactoryFn;
use symfony_http_client::{
    FactoryItem, HttpClientInterface, JsonMockResponse, MockHttpClient, MockResponse, Response,
    ResponseFactory, Returned,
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
const BASE_URI: &str = "https://api.crowdin.com/api/v2/";
const PROJECT_URL: &str = "https://api.crowdin.com/api/v2/projects/1";
const FILES_URL: &str = "https://api.crowdin.com/api/v2/projects/1/files";
const STORAGES_URL: &str = "https://api.crowdin.com/api/v2/storages";
const EN_PLURAL: &str = "{count, plural, one {# comment} other {# comments}}";

/// The test case: `getLoader()` is an `XliffFileLoader` here.
fn test_case() -> ProviderTestCase {
    ProviderTestCase {
        loader: Some(Arc::new(XliffFileLoader::default())),
        ..ProviderTestCase::default()
    }
}

/// `createProvider($client, $loader, $logger, $defaultLocale, $endpoint,
/// '1')`.
fn create_provider(
    client: Arc<dyn HttpClientInterface>,
    loader: Arc<dyn LoaderInterface>,
    logger: Arc<dyn LoggerInterface>,
    default_locale: &str,
    endpoint: &str,
) -> CrowdinProvider {
    CrowdinProvider::new(
        client,
        loader,
        logger,
        XliffFileDumper::new("xlf"),
        default_locale,
        endpoint,
        "1",
    )
}

/// `(new MockHttpClient($responses))->withOptions(['base_uri' => $baseUri,
/// 'auth_bearer' => 'API_TOKEN'])`.
fn mock_client(responses: ResponseFactory, base_uri: &str) -> Arc<MockHttpClient> {
    let mut options = PhpArray::new();
    options.insert("base_uri", Value::from(base_uri));
    options.insert("auth_bearer", Value::from("API_TOKEN"));
    Arc::new(
        MockHttpClient::with_factory(responses)
            .with_options(options)
            .unwrap(),
    )
}

fn client(responses: Vec<FactoryItem>) -> Arc<dyn HttpClientInterface> {
    mock_client(ResponseFactory::sequence(responses), BASE_URI)
}

fn text(value: &Value) -> String {
    String::from_utf8_lossy(value.to_php_string().unwrap().as_bytes()).into_owned()
}

/// `$options[$a][$b]...`.
fn at<'a>(options: &'a PhpArray, path: &[Key]) -> &'a Value {
    let mut value = options.get(&path[0]).unwrap();
    for key in &path[1..] {
        value = value.as_array().unwrap().get(key).unwrap();
    }
    value
}

/// `$options['normalized_headers'][$name][0]`.
fn header(options: &PhpArray, name: &str) -> String {
    text(at(
        options,
        &[
            Key::from("normalized_headers"),
            Key::from(name),
            Key::Int(0),
        ],
    ))
}

/// `$options['body']`.
fn body(options: &PhpArray) -> String {
    text(at(options, &[Key::from("body")]))
}

/// `new JsonMockResponse($json, ['http_code' => $code])`.
fn json_response(json: &str, code: i64) -> Response {
    let body =
        php2rs_compatibility_tools::value::json::decode_assoc(json.as_bytes(), 512, false).unwrap();
    let mut info = PhpArray::new();
    info.insert("http_code", Value::Int(code));
    JsonMockResponse::new(&body, info).unwrap()
}

/// `new MockResponse($body, ['http_code' => $code])`.
fn response(body: &str, code: i64) -> Response {
    let mut info = PhpArray::new();
    info.insert("http_code", Value::Int(code));
    MockResponse::new(body, info)
}

/// A callback that checks the method and the URL, then the options with
/// `check`, and answers `response`.
fn call(
    method: &'static str,
    url: &str,
    check: impl Fn(&PhpArray) + Send + Sync + 'static,
    response: Response,
) -> FactoryItem {
    let url = url.to_owned();
    let f: FactoryFn = Arc::new(move |m, u, options| {
        assert_eq!(m, method);
        assert_eq!(String::from_utf8_lossy(u), url);
        check(options);
        Ok(Returned::Response(Arc::clone(&response)))
    });
    FactoryItem::Callback(f)
}

fn no_check(_: &PhpArray) {}

/// `$this->assertStringMatchesFormat($format, $string)`: `%s` is one or
/// more characters other than line ends; the string may end with one more
/// line end (`$` of PCRE).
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
    let format = format.replace("\r\n", "\n");
    let string = string.replace("\r\n", "\n");
    assert!(
        matches(format.as_bytes(), string.as_bytes()),
        "{string:?} does not match {format:?}"
    );
}

/// The XLIFF 1.2 document of Symfony's dumper: `(id, resname, target)`
/// units, with a final line end.
fn symfony_xliff(target_language: &str, units: &[(&str, &str, &str)]) -> String {
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<xliff xmlns=\"urn:oasis:names:tc:xliff:document:1.2\" version=\"1.2\">\n  <file source-language=\"en\" target-language=\"{target_language}\" datatype=\"plaintext\" original=\"file.ext\">\n    <header>\n      <tool tool-id=\"symfony\" tool-name=\"Symfony\"/>\n    </header>\n    <body>\n"
    );
    for (id, resname, target) in units {
        out.push_str("      <trans-unit id=\"");
        out.push_str(id);
        out.push_str("\" resname=\"");
        out.push_str(resname);
        out.push_str("\">\n        <source>");
        out.push_str(resname);
        out.push_str("</source>\n        <target>");
        out.push_str(target);
        out.push_str("</target>\n      </trans-unit>\n");
    }
    out.push_str("    </body>\n  </file>\n</xliff>\n");
    out
}

/// The XLIFF document Crowdin answers to a read.
fn crowdin_xliff(datatype: &str, target_language: &str, hello: &str, greetings: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<xliff xmlns=\"urn:oasis:names:tc:xliff:document:1.2\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" version=\"1.2\" xsi:schemaLocation=\"urn:oasis:names:tc:xliff:document:1.2 http://docs.oasis-open.org/xliff/v1.2/os/xliff-core-1.2-strict.xsd\">\n  <file source-language=\"en\" target-language=\"{target_language}\" datatype=\"{datatype}\" tool-id=\"crowdin\">\n    <header>\n      <tool tool-id=\"crowdin\" tool-name=\"Crowdin\" tool-version=\"1.0.25 20201211-1\" tool-company=\"Crowdin\"/>\n    </header>\n    <body>\n      <trans-unit id=\"crowdin:5fd89b853ee27904dd6c5f67\" resname=\"index.hello\" datatype=\"plaintext\">\n        <source>index.hello</source>\n        <target state=\"translated\">{hello}</target>\n      </trans-unit>\n      <trans-unit id=\"crowdin:5fd89b8542e5aa5cc27457e2\" resname=\"index.greetings\" datatype=\"plaintext\" extradata=\"crowdin:format=icu\">\n        <source>index.greetings</source>\n        <target state=\"translated\">{greetings}</target>\n      </trans-unit>\n    </body>\n  </file>\n</xliff>"
    )
}

fn list_files(json: &str, check_auth: bool) -> FactoryItem {
    call(
        "GET",
        FILES_URL,
        move |options| {
            if check_auth {
                assert_eq!(
                    header(options, "authorization"),
                    "Authorization: Bearer API_TOKEN"
                );
            }
        },
        json_response(json, 200),
    )
}

const NO_FILES: &str = r#"{"data": []}"#;
const MESSAGES_FILE: &str = r#"{"data": [{"data": {"id": 12, "name": "messages.xlf"}}]}"#;
/// A project with the source language `en`.
const NO_TARGET: &str =
    r#"{"data": {"sourceLanguageId": "en", "targetLanguageIds": [], "languageMapping": []}}"#;
const FR_TARGET: &str =
    r#"{"data": {"sourceLanguageId": "en", "targetLanguageIds": ["fr"], "languageMapping": []}}"#;
const MAPPED_TARGETS: &str = r#"{"data": {"sourceLanguageId": "en", "targetLanguageIds": ["fr", "uk", "en-GB"], "languageMapping": {"pt-PT": {"locale": "pt"}, "uk": {"locale": "uk-UA"}}}}"#;

fn get_project(json: &str) -> FactoryItem {
    call("GET", PROJECT_URL, no_check, json_response(json, 200))
}

/// `addStorage`: the storage request of `$fileName`, its body matched
/// against `$format` when one is given.
fn add_storage(
    file_name: &'static str,
    format: Option<String>,
    content_type: bool,
    id: i64,
) -> FactoryItem {
    call(
        "POST",
        STORAGES_URL,
        move |options| {
            if content_type {
                assert_eq!(
                    header(options, "content-type"),
                    "Content-Type: application/octet-stream"
                );
            }
            assert_eq!(
                header(options, "crowdin-api-filename"),
                format!("Crowdin-API-FileName: {file_name}")
            );
            if let Some(format) = &format {
                assert_string_matches_format(format, &body(options));
            }
        },
        json_response(&format!(r#"{{"data": {{"id": {id}}}}}"#), 201),
    )
}

fn body_is(expected: &str) -> impl Fn(&PhpArray) + Send + Sync + 'static {
    let expected = expected.to_owned();
    move |options| assert_eq!(body(options), expected)
}

fn add_file(expected_body: &str, response: Response) -> FactoryItem {
    call("POST", FILES_URL, body_is(expected_body), response)
}

fn download_source() -> FactoryItem {
    call(
        "GET",
        "https://api.crowdin.com/api/v2/projects/1/files/12/download",
        no_check,
        json_response(r#"{"data": {"url": "https://file.url"}}"#, 200),
    )
}

fn download_file(content: &str, code: i64) -> FactoryItem {
    call(
        "GET",
        "https://file.url/",
        no_check,
        response(content, code),
    )
}

fn update_file(response: Response) -> FactoryItem {
    call(
        "PUT",
        "https://api.crowdin.com/api/v2/projects/1/files/12",
        body_is(r#"{"storageId":19}"#),
        response,
    )
}

fn import_translations(expected_body: &str, response: Response) -> FactoryItem {
    call(
        "POST",
        "https://api.crowdin.com/api/v2/projects/1/translations/imports",
        body_is(expected_body),
        response,
    )
}

fn check_import(identifier: &str, status: &str) -> FactoryItem {
    call(
        "GET",
        &format!("https://api.crowdin.com/api/v2/projects/1/translations/imports/{identifier}"),
        no_check,
        json_response(&format!(r#"{{"data": {{"status": "{status}"}}}}"#), 200),
    )
}

fn export(check: impl Fn(&PhpArray) + Send + Sync + 'static, response: Response) -> FactoryItem {
    call(
        "POST",
        "https://api.crowdin.com/api/v2/projects/1/translations/exports",
        check,
        response,
    )
}

fn pairs(entries: &[(&str, &str)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(Key::from_bytes(key.as_bytes()), Value::from(*value));
    }
    array
}

/// `new MessageCatalogue($locale, [$domain => [$key => $message, ...]])`.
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

/// `$arrayLoader->load($messages, $locale, $domain)`.
fn array_load(messages: &[(&str, &str)], locale: &str, domain: &str) -> MessageCatalogue {
    ArrayLoader::load_array(&pairs(messages), locale.as_bytes(), domain.as_bytes())
}

fn assert_thrown<T: std::fmt::Debug>(result: Result<T, Thrown>, class: &str, message: &str) {
    let thrown = result.unwrap_err();
    assert_eq!(thrown.class, class);
    assert!(
        String::from_utf8_lossy(thrown.message.as_bytes()).contains(message),
        "{thrown:?}"
    );
}

/// `$this->assertEquals($expected->getCatalogues(),
/// $actual->getCatalogues())`.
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

/// `$this->createMock(LoggerInterface::class)`: the calls, by level.
#[derive(Default)]
struct RecordingLogger(Mutex<Vec<(LogLevel, String)>>);

impl RecordingLogger {
    fn messages(&self, level: LogLevel) -> Vec<String> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .filter(|(l, _)| *l == level)
            .map(|(_, m)| m.clone())
            .collect()
    }
}

impl LoggerInterface for RecordingLogger {
    fn log(&self, level: LogLevel, message: &str, _context: Context) {
        self.0.lock().unwrap().push((level, message.to_owned()));
    }
}

/// A mocked `load()`.
type LoadFn = dyn Fn(&[u8], &[u8], &[u8]) -> MessageCatalogue + Send + Sync;

/// `$this->createMock(LoaderInterface::class)` with `load()` answered by a
/// callback; `calls()` is what `expects()` checks.
struct MockLoader {
    calls: AtomicUsize,
    load: Box<LoadFn>,
}

impl MockLoader {
    fn new(
        load: impl Fn(&[u8], &[u8], &[u8]) -> MessageCatalogue + Send + Sync + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            calls: AtomicUsize::new(0),
            load: Box::new(load),
        })
    }

    fn calls(&self) -> usize {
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

/// The provider of most tests: the mock client, the test case's loader,
/// logger and default locale.
fn provider(responses: Vec<FactoryItem>, endpoint: &str) -> CrowdinProvider {
    let mut case = test_case();
    create_provider(
        client(responses),
        case.get_loader(),
        case.get_logger(),
        &case.get_default_locale(),
        endpoint,
    )
}

const ENDPOINT: &str = "api.crowdin.com";

fn to_string_provider(row: usize) -> (CrowdinProvider, &'static str) {
    let (base_uri, endpoint, expected) = [
        (BASE_URI, "api.crowdin.com", "crowdin://api.crowdin.com"),
        (
            "https://domain.api.crowdin.com/api/v2/",
            "domain.api.crowdin.com",
            "crowdin://domain.api.crowdin.com",
        ),
        (
            "https://api.crowdin.com:99/api/v2/",
            "api.crowdin.com:99",
            "crowdin://api.crowdin.com:99",
        ),
    ][row];
    (
        create_provider(
            mock_client(ResponseFactory::None, base_uri),
            Arc::new(ArrayLoader),
            Arc::new(NullLogger),
            "en",
            endpoint,
        ),
        expected,
    )
}

#[rstest]
#[case::d0(0)]
#[case::d1(1)]
#[case::d2(2)]
fn testToString(#[case] row: usize) {
    let (provider, expected) = to_string_provider(row);
    assert_eq!(ProviderTestCase::to_string(&provider), expected);
}

#[rstest]
fn testCompleteWriteProcessAddFiles() {
    let expected_messages_file_content = symfony_xliff("en", &[("%s", "a", "trans_en_a")]);
    let expected_validators_file_content =
        symfony_xliff("en", &[("%s", "post.num_comments", EN_PLURAL)]);

    let responses = vec![
        list_files(NO_FILES, true),
        get_project(NO_TARGET),
        add_storage(
            "messages.xlf",
            Some(expected_messages_file_content),
            true,
            19,
        ),
        add_file(
            r#"{"storageId":19,"name":"messages.xlf"}"#,
            json_response(r#"{"data": {"id": 199, "name": "messages.xlf"}}"#, 201),
        ),
        add_storage(
            "validators.xlf",
            Some(expected_validators_file_content),
            true,
            19,
        ),
        add_file(
            r#"{"storageId":19,"name":"validators.xlf"}"#,
            json_response(r#"{"data": {"id": 200, "name": "validators.xlf"}}"#, 201),
        ),
    ];

    let translator_bag = bag(vec![catalogue(
        "en",
        &[
            ("messages", &[("a", "trans_en_a")]),
            ("validators", &[("post.num_comments", EN_PLURAL)]),
        ],
    )]);

    provider(responses, ENDPOINT)
        .write(&translator_bag)
        .unwrap();
}

#[rstest]
fn testWriteAddFileServerError() {
    let expected_messages_file_content = symfony_xliff("en", &[("%s", "a", "trans_en_a")]);

    let responses = vec![
        list_files(NO_FILES, true),
        get_project(NO_TARGET),
        add_storage(
            "messages.xlf",
            Some(expected_messages_file_content),
            true,
            19,
        ),
        add_file(
            r#"{"storageId":19,"name":"messages.xlf"}"#,
            response("", 500),
        ),
    ];

    let translator_bag = bag(vec![catalogue(
        "en",
        &[
            ("messages", &[("a", "trans_en_a")]),
            ("validators", &[("post.num_comments", EN_PLURAL)]),
        ],
    )]);

    assert_thrown(
        provider(responses, ENDPOINT).write(&translator_bag),
        PROVIDER_EXCEPTION,
        "Unable to create a File in Crowdin for domain \"messages\".",
    );
}

#[rstest]
fn testWriteUpdateFileServerError() {
    let source_file_content = symfony_xliff("en", &[("%s", "a", "trans_en_a")]);
    let expected_messages_file_content = symfony_xliff(
        "en",
        &[("%s", "a", "trans_en_a"), ("%s", "b", "trans_en_b")],
    );

    let responses = vec![
        list_files(MESSAGES_FILE, true),
        get_project(NO_TARGET),
        download_source(),
        download_file(&source_file_content, 200),
        add_storage(
            "messages.xlf",
            Some(expected_messages_file_content),
            true,
            19,
        ),
        update_file(response("", 500)),
    ];

    let translator_bag = bag(vec![catalogue(
        "en",
        &[
            ("messages", &[("b", "trans_en_b")]),
            ("validators", &[("post.num_comments", EN_PLURAL)]),
        ],
    )]);

    assert_thrown(
        provider(responses, ENDPOINT).write(&translator_bag),
        PROVIDER_EXCEPTION,
        "Unable to update file in Crowdin for file ID \"12\" and domain \"messages\".",
    );
}

fn en_fr_a_bag() -> TranslatorBag {
    bag(vec![
        catalogue("en", &[("messages", &[("a", "trans_en_a")])]),
        catalogue("fr", &[("messages", &[("a", "trans_fr_a")])]),
    ])
}

/// The requests of a write that updates the messages file, up to the
/// translations' storage.
fn update_then_upload(mapping: &str, translations_format: String) -> Vec<FactoryItem> {
    let source_file_content = symfony_xliff("en", &[("%s", "a", "trans_en_a")]);
    let expected_messages_file_content = symfony_xliff("en", &[("%s", "a", "trans_en_a")]);
    vec![
        list_files(MESSAGES_FILE, false),
        get_project(mapping),
        download_source(),
        download_file(&source_file_content, 200),
        add_storage(
            "messages.xlf",
            Some(expected_messages_file_content),
            true,
            19,
        ),
        update_file(json_response(
            r#"{"data": {"id": 12, "name": "messages.xlf"}}"#,
            200,
        )),
        add_storage("messages.xlf", Some(translations_format), true, 19),
    ]
}

#[rstest]
fn testWriteUploadTranslationsServerError() {
    let mut responses =
        update_then_upload(FR_TARGET, symfony_xliff("fr", &[("%s", "a", "trans_fr_a")]));
    responses.push(import_translations(
        r#"{"storageId":19,"languageIds":["fr"],"fileId":12}"#,
        response("", 500),
    ));

    assert_thrown(
        provider(responses, ENDPOINT).write(&en_fr_a_bag()),
        PROVIDER_EXCEPTION,
        "Unable to upload translations to Crowdin.",
    );
}

#[rstest]
fn testWriteUploadTranslationsWithFail() {
    let identifier = "4d3adb0f-cea4-42a4-bb20-536c181da02c";
    let mut responses =
        update_then_upload(FR_TARGET, symfony_xliff("fr", &[("%s", "a", "trans_fr_a")]));
    responses.extend([
        import_translations(
            r#"{"storageId":19,"languageIds":["fr"],"fileId":12}"#,
            json_response(
                &format!(r#"{{"data": {{"identifier": "{identifier}"}}}}"#),
                202,
            ),
        ),
        check_import(identifier, "created"),
        check_import(identifier, "in_progress"),
        check_import(identifier, "failed"),
    ]);

    let logger = Arc::new(RecordingLogger::default());
    let mut case = test_case();
    let provider = create_provider(
        client(responses),
        case.get_loader(),
        Arc::clone(&logger) as Arc<dyn LoggerInterface>,
        &case.get_default_locale(),
        ENDPOINT,
    );

    provider.write(&en_fr_a_bag()).unwrap();
    assert_eq!(
        logger.messages(LogLevel::Error),
        ["Unable to upload translations to Crowdin."]
    );
}

#[rstest]
fn testCompleteWriteProcessUpdateFiles() {
    let source_file_content = symfony_xliff("en", &[("%s", "a", "trans_en_a")]);
    let expected_messages_file_content = symfony_xliff(
        "en",
        &[("%s", "a", "trans_en_a"), ("%s", "b", "trans_en_b")],
    );

    let responses = vec![
        list_files(MESSAGES_FILE, false),
        get_project(NO_TARGET),
        download_source(),
        download_file(&source_file_content, 200),
        add_storage(
            "messages.xlf",
            Some(expected_messages_file_content),
            true,
            19,
        ),
        update_file(json_response(
            r#"{"data": {"id": 199, "name": "messages.xlf"}}"#,
            200,
        )),
    ];

    let translator_bag = bag(vec![catalogue(
        "en",
        &[("messages", &[("a", "trans_en_a"), ("b", "trans_en_b")])],
    )]);

    provider(responses, ENDPOINT)
        .write(&translator_bag)
        .unwrap();
}

/// `getResponsesForProcessAddFileAndUploadTranslations()`.
fn responses_for_process_add_file_and_upload_translations(
    row: usize,
) -> (TranslatorBag, &'static str, String) {
    let (locale, message, expected_locale, target_language) = [
        ("fr", "trans_fr_a", "fr", "fr"),
        ("pt", "trans_pt_a", "pt-PT", "pt"),
        ("en_GB", "trans_en_gb_a", "en-GB", "en-GB"),
    ][row];
    let translator_bag = bag(vec![
        array_load(&[("a", "trans_en_a")], "en", "messages"),
        array_load(&[("a", message)], locale, "messages"),
    ]);
    (
        translator_bag,
        expected_locale,
        symfony_xliff(target_language, &[("%s", "a", message)]),
    )
}

#[rstest]
#[case::d0(0)]
#[case::d1(1)]
#[case::d2(2)]
fn testCompleteWriteProcessAddFileAndUploadTranslations(#[case] row: usize) {
    let (translator_bag, expected_locale, expected_messages_translations_content) =
        responses_for_process_add_file_and_upload_translations(row);
    let identifier = "4d3adb0f-cea4-42a4-bb20-536c181da02a";

    let mut responses = update_then_upload(MAPPED_TARGETS, expected_messages_translations_content);
    responses.extend([
        import_translations(
            &format!(r#"{{"storageId":19,"languageIds":["{expected_locale}"],"fileId":12}}"#),
            json_response(
                &format!(r#"{{"data": {{"identifier": "{identifier}"}}}}"#),
                202,
            ),
        ),
        check_import(identifier, "finished"),
    ]);

    let count = responses.len();

    let http_client = mock_client(ResponseFactory::sequence(responses), BASE_URI);
    let mut case = test_case();
    let provider = create_provider(
        Arc::clone(&http_client) as Arc<dyn HttpClientInterface>,
        case.get_loader(),
        case.get_logger(),
        &case.get_default_locale(),
        ENDPOINT,
    );

    provider.write(&translator_bag).unwrap();

    assert_requests_count(&http_client, count);
}

#[rstest]
fn testFilesAreAddedBeforeTranslations() {
    let translator_bag = bag(vec![
        array_load(&[("a", "trans_fr_a")], "fr", "messages"),
        array_load(&[("a", "trans_en_a")], "en", "messages"),
    ]);

    let mut expected_messages_file_content = symfony_xliff("en", &[("%s", "a", "trans_en_a")]);
    expected_messages_file_content.pop();
    let mut expected_messages_translations_content =
        symfony_xliff("fr", &[("%s", "a", "trans_fr_a")]);
    expected_messages_translations_content.pop();
    let identifier = "b8bfd653-2882-4b81-b74f-edae8b492b11";

    let responses = vec![
        list_files(NO_FILES, false),
        get_project(FR_TARGET),
        add_storage(
            "messages.xlf",
            Some(expected_messages_file_content),
            false,
            19,
        ),
        add_file(
            r#"{"storageId":19,"name":"messages.xlf"}"#,
            json_response(r#"{"data": {"id": 199, "name": "messages.xlf"}}"#, 201),
        ),
        add_storage(
            "messages.xlf",
            Some(expected_messages_translations_content),
            false,
            20,
        ),
        import_translations(
            r#"{"storageId":20,"languageIds":["fr"],"fileId":199}"#,
            json_response(
                &format!(r#"{{"data": {{"identifier": "{identifier}"}}}}"#),
                202,
            ),
        ),
        check_import(identifier, "finished"),
    ];
    let count = responses.len();

    let http_client = mock_client(ResponseFactory::sequence(responses), BASE_URI);

    let mut case = test_case();
    let provider = create_provider(
        Arc::clone(&http_client) as Arc<dyn HttpClientInterface>,
        Arc::new(XliffFileLoader::default()),
        case.get_logger(),
        &case.get_default_locale(),
        ENDPOINT,
    );

    provider.write(&translator_bag).unwrap();

    assert_requests_count(&http_client, count);
}

/// `$this->assertSame($count, $httpClient->getRequestsCount())`.
fn assert_requests_count(http_client: &MockHttpClient, count: usize) {
    assert_eq!(
        usize::try_from(http_client.get_requests_count()).unwrap(),
        count
    );
}

/// `supportedLanguagesResponse()`: an excerpt of the list Crowdin answers
/// on "GET /languages".
fn list_languages() -> FactoryItem {
    call(
        "GET",
        "https://api.crowdin.com/api/v2/languages?limit=500",
        no_check,
        json_response(
            r#"{"data": [
                {"data": {"id": "de", "locale": "de-DE"}},
                {"data": {"id": "en", "locale": "en-US"}},
                {"data": {"id": "en-US", "locale": "en-US"}},
                {"data": {"id": "fr", "locale": "fr-FR"}},
                {"data": {"id": "pt-BR", "locale": "pt-BR"}}
            ]}"#,
            200,
        ),
    )
}

/// The PATCH request that makes `$languages` the target languages.
fn add_language(languages: &str, response: Response) -> FactoryItem {
    call(
        "PATCH",
        PROJECT_URL,
        body_is(&format!(
            r#"[{{"op":"replace","path":"\/targetLanguageIds","value":{languages}}}]"#
        )),
        response,
    )
}

/// The requests that add the source file, `messages.xlf` as file 199.
fn add_messages_file() -> Vec<FactoryItem> {
    vec![
        add_storage("messages.xlf", None, false, 19),
        add_file(
            r#"{"storageId":19,"name":"messages.xlf"}"#,
            json_response(r#"{"data": {"id": 199, "name": "messages.xlf"}}"#, 201),
        ),
    ]
}

/// The requests that upload the messages of `$language` to file 199.
fn upload_messages(language: &str) -> Vec<FactoryItem> {
    let identifier = "b8bfd653-2882-4b81-b74f-edae8b492b11";
    vec![
        add_storage("messages.xlf", None, false, 20),
        import_translations(
            &format!(r#"{{"storageId":20,"languageIds":["{language}"],"fileId":199}}"#),
            json_response(
                &format!(r#"{{"data": {{"identifier": "{identifier}"}}}}"#),
                202,
            ),
        ),
        check_import(identifier, "finished"),
    ]
}

/// A bag with the message `a` in `en` and in the locales.
fn bag_with_locales(locales: &[&str]) -> TranslatorBag {
    let bag = bag(vec![array_load(&[("a", "trans_en_a")], "en", "messages")]);
    for locale in locales {
        bag.add_catalogue(array_load(&[("a", "trans_a")], locale, "messages"))
            .unwrap();
    }
    bag
}

/// Writes the bag, checks that every response was used, and gives what was
/// logged.
fn write_with_responses(
    responses: Vec<FactoryItem>,
    translator_bag: &TranslatorBag,
) -> (Result<(), Thrown>, Arc<RecordingLogger>) {
    let count = responses.len();
    let http_client = mock_client(ResponseFactory::sequence(responses), BASE_URI);
    let logger = Arc::new(RecordingLogger::default());
    let provider = create_provider(
        Arc::clone(&http_client) as Arc<dyn HttpClientInterface>,
        Arc::new(XliffFileLoader::default()),
        Arc::clone(&logger) as Arc<dyn LoggerInterface>,
        &test_case().get_default_locale(),
        ENDPOINT,
    );

    let result = provider.write(translator_bag);

    assert_requests_count(&http_client, count);
    (result, logger)
}

#[rstest]
fn testWriteAddsTheLocalesMissingFromTheProject() {
    let mut responses = vec![
        list_files(NO_FILES, false),
        get_project(
            r#"{"data": {"sourceLanguageId": "en", "targetLanguageIds": ["de"], "languageMapping": []}}"#,
        ),
        list_languages(),
        // the languages the project already has are kept, and "fr_FR" is spelled the way Crowdin does
        add_language(r#"["de","fr"]"#, json_response(FR_TARGET, 200)),
    ];
    responses.extend(add_messages_file());
    // the locale is uploaded under the language that was just added
    responses.extend(upload_messages("fr"));

    let (result, _) = write_with_responses(responses, &bag_with_locales(&["fr_FR"]));
    result.unwrap();
}

#[rstest]
fn testWriteAddsTheSupportedLocalesEvenWhenAnotherOneIsUnsupported() {
    let mut responses = vec![
        list_files(NO_FILES, false),
        get_project(NO_TARGET),
        list_languages(),
        // "xx_XX" is left out instead of making the whole request fail
        add_language(r#"["de"]"#, json_response(NO_TARGET, 200)),
    ];
    responses.extend(add_messages_file());
    responses.extend(upload_messages("de"));

    let (result, logger) = write_with_responses(responses, &bag_with_locales(&["de", "xx_XX"]));
    result.unwrap();
    assert_eq!(
        logger.messages(LogLevel::Warning),
        ["Ignored \"xx_XX\" locale because it is not configured or mapped in the project."]
    );
}

#[rstest]
fn testWriteDoesNotPatchTheProjectWhenTheMissingLocalesResolveToOneOfItsLanguages() {
    let mut responses = vec![
        list_files(NO_FILES, false),
        get_project(FR_TARGET),
        list_languages(),
    ];
    responses.extend(add_messages_file());
    // the project already has the language "fr_FR" resolves to, so it is used as is
    responses.extend(upload_messages("fr"));

    let (result, _) = write_with_responses(responses, &bag_with_locales(&["fr_FR"]));
    result.unwrap();
}

#[rstest]
fn testWriteLogsWhenTheMissingLocalesCannotBeAdded() {
    let mut responses = vec![
        list_files(NO_FILES, false),
        get_project(NO_TARGET),
        list_languages(),
        // a token without a read and write "project.settings" scope cannot edit the project
        add_language(
            r#"["de"]"#,
            json_response(r#"{"error": {"message": "Forbidden"}}"#, 403),
        ),
    ];
    responses.extend(add_messages_file());

    // the source file is still written, the locale is only skipped
    let (result, logger) = write_with_responses(responses, &bag_with_locales(&["de"]));
    result.unwrap();
    assert_eq!(
        logger.messages(LogLevel::Error),
        [
            r#"Unable to add the "de" locale(s) to the Crowdin project: "{"error":{"message":"Forbidden"}}"."#
        ]
    );
    assert_eq!(
        logger.messages(LogLevel::Warning),
        ["Ignored \"de\" locale because it is not configured or mapped in the project."]
    );
}

const SERVER_ERROR: &str = r#"{"error": {"message": "Internal Server Error"}}"#;

#[rstest]
fn testWriteThrowsWhenTheProjectCannotBePatched() {
    let responses = vec![
        list_files(NO_FILES, false),
        get_project(NO_TARGET),
        list_languages(),
        add_language(r#"["de"]"#, json_response(SERVER_ERROR, 500)),
    ];

    let (result, _) = write_with_responses(responses, &bag_with_locales(&["de"]));
    assert_thrown(
        result,
        PROVIDER_EXCEPTION,
        "Unable to add the missing locales to the Crowdin project.",
    );
}

#[rstest]
fn testWriteThrowsWhenTheSupportedLanguagesCannotBeListed() {
    let responses = vec![
        list_files(NO_FILES, false),
        get_project(NO_TARGET),
        FactoryItem::Response(json_response(SERVER_ERROR, 500)),
    ];

    let (result, _) = write_with_responses(responses, &bag_with_locales(&["de"]));
    assert_thrown(
        result,
        PROVIDER_EXCEPTION,
        "Unable to list the languages Crowdin supports.",
    );
}

/// `getResponsesForOneLocaleAndOneDomain()`.
fn responses_for_one_locale_and_one_domain(
    row: usize,
) -> (
    &'static str,
    &'static str,
    String,
    TranslatorBag,
    &'static str,
) {
    let (locale, hello, greetings, target_language_id) = [
        ("fr", "Bonjour", "Bienvenue, {firstname} !", "fr"),
        ("en_GB", "Hello", "Welcome, {firstname}!", "en-GB"),
    ][row];
    let expected = bag(vec![array_load(
        &[("index.hello", hello), ("index.greetings", greetings)],
        locale,
        "messages",
    )]);
    (
        locale,
        "messages",
        crowdin_xliff("database", locale, hello, greetings),
        expected,
        target_language_id,
    )
}

#[rstest]
#[case::d0(0)]
#[case::d1(1)]
fn testReadForOneLocaleAndOneDomain(#[case] row: usize) {
    let (locale, domain, response_content, expected_translator_bag, expected_target_language_id) =
        responses_for_one_locale_and_one_domain(row);

    let responses = vec![
        list_files(MESSAGES_FILE, false),
        get_project(&format!(
            r#"{{"data": {{"sourceLanguageId": "en", "targetLanguageIds": ["{}"], "languageMapping": []}}}}"#,
            locale.replace('_', "-")
        )),
        export(
            body_is(&format!(
                r#"{{"targetLanguageId":"{expected_target_language_id}","fileIds":[12]}}"#
            )),
            json_response(r#"{"data": {"url": "https://file.url"}}"#, 200),
        ),
        download_file(&response_content, 200),
    ];

    let loaded = expected_translator_bag.catalogue(Some(&locale.into()));
    let loader = MockLoader::new(move |_, _, _| loaded.clone());

    let mut case = test_case();
    let crowdin_provider = create_provider(
        client(responses),
        Arc::clone(&loader) as Arc<dyn LoaderInterface>,
        case.get_logger(),
        &case.get_default_locale(),
        ENDPOINT,
    );

    let translator_bag = crowdin_provider
        .read(&list(&[domain]), &list(&[locale]))
        .unwrap();

    assert_catalogues(&expected_translator_bag, &translator_bag);
    assert_eq!(loader.calls(), 1);
}

#[rstest]
fn testReadForDefaultLocaleAndOneDomain() {
    let (locale, domain) = ("en", "messages");
    let response_content = crowdin_xliff("plaintext", "fr", "Hello", "Welcome, {firstname} !");
    let expected_translator_bag = bag(vec![array_load(
        &[
            ("index.hello", "Hello"),
            ("index.greetings", "Welcome, {firstname} !"),
        ],
        "en",
        "messages",
    )]);

    let responses = vec![
        list_files(MESSAGES_FILE, false),
        get_project(NO_TARGET),
        download_source(),
        download_file(&response_content, 200),
    ];

    let loaded = expected_translator_bag.catalogue(Some(&locale.into()));
    let loader = MockLoader::new(move |_, _, _| loaded.clone());

    let mut case = test_case();
    let crowdin_provider = create_provider(
        client(responses),
        Arc::clone(&loader) as Arc<dyn LoaderInterface>,
        case.get_logger(),
        &case.get_default_locale(),
        ENDPOINT,
    );

    let translator_bag = crowdin_provider
        .read(&list(&[domain]), &list(&[locale]))
        .unwrap();

    assert_catalogues(&expected_translator_bag, &translator_bag);
    assert_eq!(loader.calls(), 1);
}

fn read_messages_fr(provider: &CrowdinProvider) -> Result<Arc<TranslatorBag>, Thrown> {
    provider.read(&list(&["messages"]), &list(&["fr"]))
}

/// `[$value, ...]`.
fn list(values: &[&str]) -> PhpArray {
    PhpArray::list(values.iter().map(|value| Value::from(*value)))
}

/// A JSON answer with the URL of an exported file.
fn exported(url: &str) -> Response {
    json_response(&format!(r#"{{"data": {{"url": "{url}"}}}}"#), 200)
}

/// An XLIFF document without units.
fn empty_xliff(source_language: &str, target_language: &str) -> Response {
    response(
        &format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<xliff xmlns=\"urn:oasis:names:tc:xliff:document:1.2\" version=\"1.2\">\n  <file source-language=\"{source_language}\" target-language=\"{target_language}\" datatype=\"plaintext\" original=\"file.ext\">\n    <body></body>\n  </file>\n</xliff>"
        ),
        200,
    )
}

/// The locales of the bag, sorted (`assertEqualsCanonicalizing()`).
fn sorted_locales(bag: &TranslatorBag) -> Vec<String> {
    let mut locales: Vec<String> = bag
        .get_catalogues()
        .iter()
        .map(|catalogue| catalogue.get_locale().to_string_lossy().into_owned())
        .collect();
    locales.sort();
    locales
}

#[rstest]
fn testReadWithoutDomains() {
    let crowdin_provider = plain_provider(vec![
        json_response(
            r#"{"data": [{"data": {"id": 12, "name": "messages.xlf"}}, {"data": {"id": 13, "name": "validators.xlf"}}]}"#,
            200,
        ),
        json_response(NO_TARGET, 200),
        exported("https://messages.en"),
        exported("https://validators.en"),
        response(&symfony_xliff("en", &[("1", "index.hello", "Hello")]), 200),
        response(
            &symfony_xliff("en", &[("%s", "post.num_comments", EN_PLURAL)]),
            200,
        ),
    ]);

    let translator_bag = crowdin_provider
        .read(&PhpArray::new(), &list(&["en"]))
        .unwrap();

    let mut domains: Vec<String> = translator_bag
        .get_catalogue(Some("en"))
        .unwrap()
        .get_domains()
        .values()
        .map(text)
        .collect();
    domains.sort();
    assert_eq!(domains, ["messages", "validators"]);
}

#[rstest]
fn testReadUnknownDomain() {
    let crowdin_provider = plain_provider(vec![
        json_response(MESSAGES_FILE, 200),
        json_response(NO_TARGET, 200),
    ]);

    let translator_bag = crowdin_provider
        .read(&list(&["unknown"]), &list(&["en"]))
        .unwrap();
    assert_eq!(translator_bag.get_catalogues().len(), 0);
}

#[rstest]
fn testReadWithoutLocales() {
    let crowdin_provider = plain_provider(vec![
        json_response(MESSAGES_FILE, 200),
        json_response(
            r#"{"data": {"sourceLanguageId": "en", "targetLanguageIds": ["fr-BE"], "languageMapping": []}}"#,
            200,
        ),
        exported("https://file.en"),
        exported("https://file.fr"),
        empty_xliff("en", "en"),
        empty_xliff("en", "fr-BE"),
    ]);

    let translator_bag = crowdin_provider
        .read(&list(&["messages"]), &PhpArray::new())
        .unwrap();
    assert_eq!(sorted_locales(&translator_bag), ["en", "fr_BE"]);
}

#[rstest]
fn testMappedLanguageIdCanStillBeRead() {
    let crowdin_provider = plain_provider(vec![
        json_response(MESSAGES_FILE, 200),
        json_response(
            r#"{"data": {"sourceLanguageId": "fr", "targetLanguageIds": [], "languageMapping": {"fr": {"locale": "fr_FR"}}}}"#,
            200,
        ),
        exported("https://file.fr"),
        empty_xliff("fr", "fr"),
    ]);

    let translator_bag = read_messages_fr(&crowdin_provider).unwrap();
    assert_eq!(sorted_locales(&translator_bag), ["fr"]);
}

const UK_MAPPING: &str = r#"{"data": {"sourceLanguageId": "en", "targetLanguageIds": ["uk"], "languageMapping": {"uk": {"locale": "uk-UA"}}}}"#;

#[rstest]
#[case::d0("uk")]
#[case::d1("uk_UA")]
fn testMappedLanguageCanBeReadUnderBothNames(#[case] locale: &str) {
    let responses = vec![
        FactoryItem::Response(json_response(MESSAGES_FILE, 200)),
        FactoryItem::Response(json_response(UK_MAPPING, 200)),
        export(
            body_is(r#"{"targetLanguageId":"uk","fileIds":[12]}"#),
            exported("https://file.uk"),
        ),
        FactoryItem::Response(empty_xliff("en", "uk-UA")),
    ];

    let translator_bag = provider(responses, ENDPOINT)
        .read(&list(&["messages"]), &list(&[locale]))
        .unwrap();
    assert_eq!(sorted_locales(&translator_bag), [locale]);
}

#[rstest]
fn testReadWithoutLocalesReadsMappedLanguagesOnce() {
    let crowdin_provider = plain_provider(vec![
        json_response(MESSAGES_FILE, 200),
        json_response(UK_MAPPING, 200),
        exported("https://file.en"),
        exported("https://file.uk"),
        empty_xliff("en", "en"),
        empty_xliff("en", "uk-UA"),
    ]);

    let translator_bag = crowdin_provider
        .read(&list(&["messages"]), &PhpArray::new())
        .unwrap();
    assert_eq!(sorted_locales(&translator_bag), ["en", "uk_UA"]);
}

#[rstest]
fn testSourceLanguageIsNeverExported() {
    let responses = vec![
        FactoryItem::Response(json_response(MESSAGES_FILE, 200)),
        FactoryItem::Response(json_response(NO_TARGET, 200)),
        download_source(),
        FactoryItem::Response(empty_xliff("en", "en")),
    ];

    // the project source language is not the application default locale
    let mut case = test_case();
    let crowdin_provider = create_provider(
        client(responses),
        case.get_loader(),
        case.get_logger(),
        "en_US",
        ENDPOINT,
    );

    let translator_bag = crowdin_provider
        .read(&list(&["messages"]), &PhpArray::new())
        .unwrap();
    assert_eq!(sorted_locales(&translator_bag), ["en"]);
}

/// Without a project id, the base URI of the client is the project's.
#[rstest]
fn a_provider_without_a_project_id_is_deprecated() {
    let project = "https://api.crowdin.com/api/v2/projects/1/";
    let responses = vec![
        list_files(NO_FILES, false),
        call("GET", project, no_check, json_response(NO_TARGET, 200)),
        list_languages(),
        call(
            "PATCH",
            project,
            no_check,
            json_response(r#"{"error": {"message": "Forbidden"}}"#, 403),
        ),
        add_storage("messages.xlf", None, false, 19),
        add_file(
            r#"{"storageId":19,"name":"messages.xlf"}"#,
            json_response(r#"{"data": {"id": 199, "name": "messages.xlf"}}"#, 201),
        ),
    ];
    let (provider, deprecations) = symfony_deprecation_contracts::collect(|| {
        CrowdinProvider::without_project_id(
            mock_client(ResponseFactory::sequence(responses), project),
            Arc::new(XliffFileLoader::default()),
            Arc::new(NullLogger),
            XliffFileDumper::new("xlf"),
            "en",
            ENDPOINT,
        )
    });
    assert_eq!(deprecations.len(), 1);
    assert_eq!(
        String::from_utf8_lossy(&deprecations[0].message),
        "Since symfony/crowdin-translation-provider 8.2: The \"Symfony\\Component\\Translation\\Bridge\\Crowdin\\CrowdinProvider::__construct()\" method will have a new \"string $projectId\" argument in version 9.0, not defining it is deprecated."
    );

    provider.write(&bag_with_locales(&["de"])).unwrap();
}

#[rstest]
fn testReadServerException() {
    let responses = vec![
        list_files(MESSAGES_FILE, false),
        get_project(FR_TARGET),
        export(no_check, response("", 500)),
    ];

    assert_thrown(
        read_messages_fr(&provider(responses, ENDPOINT)),
        PROVIDER_EXCEPTION,
        "Unable to export file.",
    );
}

#[rstest]
fn testReadDownloadServerException() {
    let responses = vec![
        list_files(MESSAGES_FILE, false),
        get_project(FR_TARGET),
        export(
            no_check,
            json_response(r#"{"data": {"url": "https://file.url"}}"#, 200),
        ),
        download_file("", 500),
    ];

    assert_thrown(
        read_messages_fr(&provider(responses, ENDPOINT)),
        PROVIDER_EXCEPTION,
        "Unable to download file content.",
    );
}

/// `tempnam()` with the dumped catalogue of `a` => `local`.
fn local_file(locale: &str, name: &str) -> std::path::PathBuf {
    let file = std::env::temp_dir().join(format!("sf_crowdin_{}_{name}", std::process::id()));
    let local = catalogue(locale, &[("messages", &[("a", "local")])]);
    std::fs::write(
        &file,
        XliffFileDumper::new("xlf")
            .format_catalogue(&local, b"messages", &PhpArray::new())
            .unwrap(),
    )
    .unwrap();
    file
}

/// A provider whose responses answer in order, without checks.
fn plain_provider(responses: Vec<Response>) -> CrowdinProvider {
    let mut case = test_case();
    create_provider(
        client(responses.into_iter().map(FactoryItem::Response).collect()),
        Arc::new(XliffFileLoader::default()),
        case.get_logger(),
        &case.get_default_locale(),
        ENDPOINT,
    )
}

fn path_response(file: &std::path::Path) -> Response {
    MockResponse::new(file.to_string_lossy().into_owned(), PhpArray::new())
}

#[rstest]
fn testReadDoesNotLoadLocalFiles() {
    let file = local_file("fr", "read");

    let crowdin_provider = plain_provider(vec![
        json_response(MESSAGES_FILE, 200),
        json_response(FR_TARGET, 200),
        json_response(r#"{"data": {"url": "https://file.url"}}"#, 200),
        path_response(&file),
    ]);

    let result = read_messages_fr(&crowdin_provider);
    std::fs::remove_file(&file).unwrap();

    assert_thrown(
        result,
        INVALID_RESOURCE,
        "Crowdin did not return XLIFF content for locale \"fr\" and domain \"messages\".",
    );
}

#[rstest]
fn testWriteDoesNotLoadLocalFiles() {
    let file = local_file("en", "write");

    let crowdin_provider = plain_provider(vec![
        json_response(MESSAGES_FILE, 200),
        json_response(FR_TARGET, 200),
        json_response(r#"{"data": {"url": "https://file.url"}}"#, 200),
        path_response(&file),
    ]);

    let translator_bag = bag(vec![catalogue("en", &[("messages", &[("b", "remote")])])]);

    let result = crowdin_provider.write(&translator_bag);
    std::fs::remove_file(&file).unwrap();

    assert_thrown(
        result,
        INVALID_RESOURCE,
        "Crowdin did not return XLIFF content for locale \"en\" and domain \"messages\".",
    );
}

#[rstest]
fn testDeleteDoesNotLoadLocalFiles() {
    let file = local_file("en", "delete");

    let crowdin_provider = plain_provider(vec![
        json_response(MESSAGES_FILE, 200),
        json_response(r#"{"data": {"url": "https://file.url"}}"#, 200),
        path_response(&file),
    ]);

    let translator_bag = bag(vec![catalogue("en", &[("messages", &[("b", "remote")])])]);

    let result = crowdin_provider.delete(&translator_bag);
    std::fs::remove_file(&file).unwrap();

    assert_thrown(
        result,
        INVALID_RESOURCE,
        "Crowdin did not return XLIFF content for locale \"en\" and domain \"messages\".",
    );
}

/// The requests of a delete, up to the storage of the remaining messages.
fn delete_requests() -> Vec<FactoryItem> {
    let source_file_content = symfony_xliff(
        "en",
        &[
            ("%1$s", "a", "trans_en_a"),
            ("%2$s", "b", "trans_en_a"),
            ("%3$s", "c", "trans_en_c"),
        ],
    );
    let storage_file_content = symfony_xliff("en", &[("%s", "a", "trans_en_a")]);
    vec![
        list_files(MESSAGES_FILE, false),
        download_source(),
        download_file(&source_file_content, 200),
        add_storage("messages.xlf", Some(storage_file_content), true, 19),
    ]
}

fn deleted_strings() -> TranslatorBag {
    bag(vec![catalogue(
        "en",
        &[("messages", &[("b", "trans_en_a"), ("c", "trans_en_c")])],
    )])
}

#[rstest]
fn testDelete() {
    let mut responses = delete_requests();
    responses.push(update_file(json_response(
        r#"{"data": {"id": 12, "name": "messages.xlf"}}"#,
        200,
    )));

    provider(responses, ENDPOINT)
        .delete(&deleted_strings())
        .unwrap();
}

#[rstest]
fn testDeleteUpdateFileReturnsNull() {
    let mut responses = delete_requests();
    responses.push(update_file(response("", 404)));

    let logger = Arc::new(RecordingLogger::default());
    let mut case = test_case();
    let provider = create_provider(
        client(responses),
        case.get_loader(),
        Arc::clone(&logger) as Arc<dyn LoggerInterface>,
        &case.get_default_locale(),
        ENDPOINT,
    );

    provider.delete(&deleted_strings()).unwrap();
    assert_eq!(
        logger.messages(LogLevel::Error),
        ["Unable to update file in Crowdin for file ID \"12\" and domain \"messages\": \"\"."]
    );
    assert_eq!(
        logger.messages(LogLevel::Warning),
        ["Unable to update file \"12\" and domain \"messages\"."]
    );
}

#[rstest]
fn testDeleteUpdateFileServerException() {
    let mut responses = delete_requests();
    responses.push(update_file(response("", 500)));

    assert_thrown(
        provider(responses, ENDPOINT).delete(&deleted_strings()),
        PROVIDER_EXCEPTION,
        "Unable to update file \"12\" and domain \"messages\": \"Unable to update file in Crowdin for file ID \"12\" and domain \"messages\".\"",
    );
}

#[rstest]
fn testWriteUpdateFileKeepsNumericKeys() {
    let remote_catalogue = catalogue(
        "en",
        &[("messages", &[("a", "trans_en_a"), ("404", "trans_en_404")])],
    );
    let local_catalogue = catalogue(
        "en",
        &[(
            "messages",
            &[("404", "trans_en_404"), ("500", "trans_en_500")],
        )],
    );
    let mut dump_options = PhpArray::new();
    dump_options.insert("default_locale", Value::from("en"));
    let remote_content = XliffFileDumper::new("xlf")
        .format_catalogue(&remote_catalogue, b"messages", &dump_options)
        .unwrap();
    let updated_content = Arc::new(Mutex::new(String::new()));
    let update = Arc::clone(&updated_content);

    let http_client = mock_client(
        ResponseFactory::sequence(vec![
            FactoryItem::Response(json_response(MESSAGES_FILE, 200)),
            FactoryItem::Response(json_response(NO_TARGET, 200)),
            FactoryItem::Response(json_response(
                r#"{"data": {"url": "https://file.url"}}"#,
                200,
            )),
            FactoryItem::Response(MockResponse::new(remote_content, PhpArray::new())),
            call(
                "POST",
                STORAGES_URL,
                move |options| *update.lock().unwrap() = body(options),
                json_response(r#"{"data": {"id": 19}}"#, 201),
            ),
            FactoryItem::Response(json_response(
                r#"{"data": {"id": 12, "name": "messages.xlf"}}"#,
                200,
            )),
        ]),
        BASE_URI,
    );

    create_provider(
        Arc::clone(&http_client) as Arc<dyn HttpClientInterface>,
        Arc::new(XliffFileLoader::default()),
        Arc::new(NullLogger),
        "en",
        ENDPOINT,
    )
    .write(&bag(vec![local_catalogue]))
    .unwrap();

    assert_eq!(http_client.get_requests_count(), 6);
    let updated = XliffFileLoader::default()
        .load(
            updated_content.lock().unwrap().as_bytes(),
            b"en",
            b"messages",
        )
        .unwrap()
        .all(Some(b"messages"));
    let expected = pairs(&[
        ("a", "trans_en_a"),
        ("404", "trans_en_404"),
        ("500", "trans_en_500"),
    ]);
    assert!(
        Value::Array(expected).identical(&Value::Array(updated.clone())),
        "{updated:?}"
    );
}

#[rstest]
fn testDeleteFindsDomainsOnLaterPages() {
    let responses = vec![
        list_files(
            r#"{"data": [{"data": {"id": 1, "name": "admin.xlf"}}], "pagination": {"offset": 0, "limit": 1}}"#,
            false,
        ),
        call(
            "GET",
            &format!("{FILES_URL}?limit=500&offset=1"),
            |options| {
                assert!(matches!(
                    at(options, &[Key::from("query"), Key::from("offset")]),
                    Value::Int(1)
                ));
            },
            json_response(
                r#"{"data": [{"data": {"id": 2, "name": "messages.xlf"}}], "pagination": {"offset": 1, "limit": 500}}"#,
                200,
            ),
        ),
        // the file of the second page is downloaded
        call(
            "GET",
            &format!("{FILES_URL}/2/download"),
            no_check,
            response("", 500),
        ),
    ];
    let http_client = mock_client(ResponseFactory::sequence(responses), BASE_URI);
    let mut case = test_case();
    let provider = create_provider(
        Arc::clone(&http_client) as Arc<dyn HttpClientInterface>,
        case.get_loader(),
        case.get_logger(),
        &case.get_default_locale(),
        ENDPOINT,
    );

    provider
        .delete(&bag(vec![catalogue(
            "en",
            &[("messages", &[("obsolete", "Old")])],
        )]))
        .unwrap_err();

    assert_eq!(http_client.get_requests_count(), 3);
}

#[rstest]
fn testRateLimitedFileCreationFails() {
    let provider = plain_provider(vec![
        json_response(NO_FILES, 200),
        json_response(NO_TARGET, 200),
        json_response(r#"{"data": {"id": 19}}"#, 201),
        response("", 429),
    ]);

    assert_thrown(
        provider.write(&bag(vec![catalogue(
            "en",
            &[("messages", &[("title", "Title")])],
        )])),
        PROVIDER_EXCEPTION,
        "Unable to create a File in Crowdin for domain \"messages\".",
    );
}
