//! LokaliseProviderTest.php. `assertJsonStringEqualsJsonString()` compares
//! the decoded JSON documents; the mocked loader records its calls, as
//! PHPUnit's `expects()` checks them.
//!
//! Upstream: symfony/lokalise-translation-provider Tests/LokaliseProviderTest.php

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use php2rs_rustfony_lokalise_translation_provider::LokaliseProvider;
use psr_log::{LoggerInterface, NullLogger};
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

use crate::support::symfony_locale_zip;

const PROVIDER_EXCEPTION: &str = "Symfony\\Component\\Translation\\Exception\\ProviderException";
const INVALID_RESOURCE: &str =
    "Symfony\\Component\\Translation\\Exception\\InvalidResourceException";
const BASE_URI: &str = "https://api.lokalise.com/api2/projects/PROJECT_ID/";
const LANGUAGES_URL: &str = "https://api.lokalise.com/api2/projects/PROJECT_ID/languages";
const KEYS_URL: &str = "https://api.lokalise.com/api2/projects/PROJECT_ID/keys";
const EXPORT_URL: &str = "https://api.lokalise.com/api2/projects/PROJECT_ID/files/export";
const EN_PLURAL: &str = "{count, plural, one {# comment} other {# comments}}";
const FR_PLURAL: &str = "{count, plural, one {# commentaire} other {# commentaires}}";

/// `createProvider($client, $loader, $logger, $defaultLocale, $endpoint)`.
fn create_provider(
    client: Arc<dyn HttpClientInterface>,
    loader: Arc<dyn LoaderInterface>,
    logger: Arc<dyn LoggerInterface>,
    default_locale: &str,
    endpoint: &str,
) -> LokaliseProvider {
    LokaliseProvider::new(client, loader, logger, default_locale, endpoint)
}

/// `(new MockHttpClient($responses))->withOptions(['base_uri' => $baseUri,
/// 'headers' => ['X-Api-Token' => 'API_KEY']])`.
fn mock_client(responses: ResponseFactory, base_uri: &str) -> Arc<MockHttpClient> {
    let mut headers = PhpArray::new();
    headers.insert("X-Api-Token", Value::from("API_KEY"));
    let mut options = PhpArray::new();
    options.insert("base_uri", Value::from(base_uri));
    options.insert("headers", Value::Array(headers));
    Arc::new(
        MockHttpClient::with_factory(responses)
            .with_options(options)
            .unwrap(),
    )
}

fn client(responses: Vec<FactoryItem>) -> Arc<MockHttpClient> {
    mock_client(ResponseFactory::sequence(responses), BASE_URI)
}

/// `new MockHttpClient($responses, $baseUri)`.
fn client_with_base_uri(responses: Vec<FactoryItem>) -> Arc<MockHttpClient> {
    Arc::new(MockHttpClient::new(
        ResponseFactory::sequence(responses),
        Some(BASE_URI),
    ))
}

/// The provider of most tests: the test case's loader, logger and default
/// locale.
fn provider(client: Arc<MockHttpClient>) -> LokaliseProvider {
    let mut case = ProviderTestCase::default();
    create_provider(
        client,
        case.get_loader(),
        case.get_logger(),
        &case.get_default_locale(),
        "api.lokalise.com",
    )
}

/// The provider of the read tests: an `XliffFileLoader`.
fn xliff_provider(client: Arc<MockHttpClient>) -> LokaliseProvider {
    let mut case = ProviderTestCase::default();
    create_provider(
        client,
        Arc::new(XliffFileLoader::default()),
        case.get_logger(),
        &case.get_default_locale(),
        "api.lokalise.com",
    )
}

fn text(value: &Value) -> String {
    String::from_utf8_lossy(value.to_php_string().unwrap().as_bytes()).into_owned()
}

fn option<'a>(options: &'a PhpArray, name: &str) -> &'a Value {
    options.get(&Key::from(name)).unwrap()
}

/// `json_decode($options['body'], true)`.
fn body(options: &PhpArray) -> Value {
    decode(&text(option(options, "body")))
}

fn decode(json: &str) -> Value {
    php2rs_compatibility_tools::value::json::decode_assoc(json.as_bytes(), 512, false).unwrap()
}

/// `$this->assertJsonStringEqualsJsonString($expected, $options['body'])`.
fn assert_json_body(expected: &str, options: &PhpArray) {
    let (expected, actual) = (decode(expected), body(options));
    assert!(
        phpunit_equals(&expected, &actual),
        "expected {expected:?}, got {actual:?}"
    );
}

/// `$this->assertSame($expected, $actual)` of decoded JSON values.
fn assert_same_json(expected: &str, actual: &Value) {
    let expected = decode(expected);
    assert!(
        expected.identical(actual),
        "expected {expected:?}, got {actual:?}"
    );
}

/// `$value[$key]`.
fn at<'a>(value: &'a Value, key: &str) -> &'a Value {
    value.as_array().unwrap().get(&Key::from(key)).unwrap()
}

/// `array_column($array, $column)`.
fn column(array: &Value, name: &str) -> Value {
    Value::Array(PhpArray::list(
        array
            .as_array()
            .unwrap()
            .values()
            .map(|row| at(row, name).clone()),
    ))
}

/// `new JsonMockResponse($json, ['http_code' => $code])`.
fn json_response(json: &str, code: i64) -> Response {
    let mut info = PhpArray::new();
    info.insert("http_code", Value::Int(code));
    JsonMockResponse::new(&decode(json), info).unwrap()
}

/// `new MockResponse($body, ['http_code' => $code])`.
fn response(body: &str, code: i64) -> Response {
    let mut info = PhpArray::new();
    info.insert("http_code", Value::Int(code));
    MockResponse::new(body, info)
}

/// A callback that checks the method and the URL (when one is given),
/// then the options with `check`, and answers `response`.
fn call(
    method: &'static str,
    url: Option<&str>,
    check: impl Fn(&PhpArray) + Send + Sync + 'static,
    response: Response,
) -> FactoryItem {
    let url = url.map(str::to_owned);
    let f: FactoryFn = Arc::new(move |m, u, options| {
        assert_eq!(m, method);
        if let Some(url) = &url {
            assert_eq!(String::from_utf8_lossy(u), *url);
        }
        check(options);
        Ok(Returned::Response(Arc::clone(&response)))
    });
    FactoryItem::Callback(f)
}

fn no_check(_: &PhpArray) {}

fn get_languages(json: &str) -> FactoryItem {
    call(
        "GET",
        Some(LANGUAGES_URL),
        no_check,
        json_response(json, 200),
    )
}

fn create_languages(expected_body: &'static str, response: Response) -> FactoryItem {
    call(
        "POST",
        Some(LANGUAGES_URL),
        move |options| assert_json_body(expected_body, options),
        response,
    )
}

/// The `GET keys` request of `getKeysIds()`: its URL and its `query`.
fn get_keys_ids(filter_keys: &str, filename: &str, response: Response) -> FactoryItem {
    let expected_query = format!(
        r#"{{"filter_keys": "{filter_keys}", "filter_filenames": "{filename}", "limit": 5000, "page": 1}}"#
    );
    let url = format!(
        "{KEYS_URL}?filter_keys={filter_keys}&filter_filenames={filename}&limit=5000&page=1"
    );
    call(
        "GET",
        Some(&url),
        move |options| assert_same_json(&expected_query, option(options, "query")),
        response,
    )
}

/// The JSON of `createKeys()` for one key.
fn create_key_body(key_name: &str, filename: &str) -> String {
    format!(
        r#"{{"keys": [{{"key_name": "{key_name}", "platforms": ["web"], "filenames": {{"web": "{filename}", "ios": null, "android": null, "other": null}}}}]}}"#
    )
}

fn create_keys(expected_body: String, response: Response) -> FactoryItem {
    call(
        "POST",
        None,
        move |options| assert_json_body(&expected_body, options),
        response,
    )
}

fn created(key_name: &str, key_id: i64) -> Response {
    json_response(
        &format!(r#"{{"keys": [{{"key_name": {{"web": "{key_name}"}}, "key_id": {key_id}}}]}}"#),
        200,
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

fn list(values: &[&str]) -> PhpArray {
    PhpArray::list(values.iter().map(|v| Value::from(*v)))
}

/// `[1 => $value]`, as `FilteringProvider` passes narrowed arrays.
fn at_one(value: &str) -> PhpArray {
    let mut array = PhpArray::new();
    array.insert(Key::Int(1), Value::from(value));
    array
}

/// A response for `PUT keys` that records the call.
fn update(
    updated: &Arc<AtomicBool>,
    check: impl Fn(&PhpArray) + Send + Sync + 'static,
) -> FactoryItem {
    let updated = Arc::clone(updated);
    call(
        "PUT",
        None,
        move |options| {
            updated.store(true, Ordering::SeqCst);
            check(options);
        },
        response("", 200),
    )
}

fn to_string_provider(row: usize) -> (LokaliseProvider, &'static str) {
    let (base_uri, endpoint, expected) = [
        (BASE_URI, "api.lokalise.com", "lokalise://api.lokalise.com"),
        (
            "https://example.com",
            "example.com",
            "lokalise://example.com",
        ),
        (
            "https://example.com:99",
            "example.com:99",
            "lokalise://example.com:99",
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
fn testCompleteWriteProcess() {
    let update_processed = Arc::new(AtomicBool::new(false));
    let expected_update = format!(
        r#"{{"keys": [
            {{"key_id": 29, "platforms": ["web"], "filenames": {{"web": "messages.xliff", "ios": null, "android": null, "other": null}},
              "translations": [{{"language_iso": "en", "translation": "puppy"}}, {{"language_iso": "fr", "translation": "chiot"}}]}},
            {{"key_id": 92, "platforms": ["web"], "filenames": {{"web": "validators.xliff", "ios": null, "android": null, "other": null}},
              "translations": [{{"language_iso": "en", "translation": "{EN_PLURAL}"}}, {{"language_iso": "fr", "translation": "{FR_PLURAL}"}}]}}
        ]}}"#
    );

    let provider = provider(client(vec![
        get_languages(r#"{"languages": []}"#),
        create_languages(
            r#"{"languages": [{"lang_iso": "en"}, {"lang_iso": "fr"}]}"#,
            response("", 200),
        ),
        get_keys_ids("", "messages.xliff", json_response(r#"{"keys": []}"#, 200)),
        get_keys_ids(
            "",
            "validators.xliff",
            json_response(r#"{"keys": []}"#, 200),
        ),
        create_keys(
            create_key_body("young_dog", "messages.xliff"),
            created("young_dog", 29),
        ),
        create_keys(
            create_key_body("post.num_comments", "validators.xliff"),
            created("post.num_comments", 92),
        ),
        update(&update_processed, move |options| {
            assert_json_body(&expected_update, options);
        }),
    ]));

    let translator_bag = bag(vec![
        catalogue(
            "en",
            &[
                ("messages", &[("young_dog", "puppy")]),
                ("validators", &[("post.num_comments", EN_PLURAL)]),
            ],
        ),
        catalogue(
            "fr",
            &[
                ("messages", &[("young_dog", "chiot")]),
                ("validators", &[("post.num_comments", FR_PLURAL)]),
            ],
        ),
    ]);

    provider.write(&translator_bag).unwrap();
    assert!(
        update_processed.load(Ordering::SeqCst),
        "Translations update was not called."
    );
}

#[rstest]
fn testWriteSendsNumericKeysAsStrings() {
    let update_processed = Arc::new(AtomicBool::new(false));
    let provider = provider(client(vec![
        get_languages(r#"{"languages": [{"lang_iso": "en"}, {"lang_iso": "fr"}]}"#),
        call(
            "GET",
            None,
            |options| {
                assert_same_json(
                    r#"{"filter_keys": "", "filter_filenames": "messages.xliff", "limit": 5000, "page": 1}"#,
                    option(options, "query"),
                );
            },
            json_response(r#"{"keys": []}"#, 200),
        ),
        call(
            "POST",
            None,
            |options| {
                assert_same_json(
                    r#"["0", "young_dog"]"#,
                    &column(at(&body(options), "keys"), "key_name"),
                );
            },
            json_response(
                r#"{"keys": [{"key_name": {"web": "0"}, "key_id": 7}, {"key_name": {"web": "young_dog"}, "key_id": 29}]}"#,
                200,
            ),
        ),
        update(&update_processed, |options| {
            let keys = at(&body(options), "keys").clone();
            assert_same_json("[7, 29]", &column(&keys, "key_id"));
            assert_same_json(
                r#"[
                    [{"language_iso": "en", "translation": "zero"}, {"language_iso": "fr", "translation": "zéro"}],
                    [{"language_iso": "en", "translation": "puppy"}, {"language_iso": "fr", "translation": "chiot"}]
                ]"#,
                &column(&keys, "translations"),
            );
        }),
    ]));

    let translator_bag = bag(vec![
        catalogue(
            "en",
            &[("messages", &[("0", "zero"), ("young_dog", "puppy")])],
        ),
        catalogue(
            "fr",
            &[("messages", &[("0", "zéro"), ("young_dog", "chiot")])],
        ),
    ]);

    provider.write(&translator_bag).unwrap();
    assert!(
        update_processed.load(Ordering::SeqCst),
        "Translations update was not called."
    );
}

#[rstest]
fn testWriteDoesNotCreateKeysAlreadyExistingOnLokalise() {
    let update_processed = Arc::new(AtomicBool::new(false));
    let provider = provider(client(vec![
        get_languages(r#"{"languages": [{"lang_iso": "en"}, {"lang_iso": "fr"}]}"#),
        call(
            "GET",
            None,
            |options| {
                assert_same_json(
                    r#"{"filter_keys": "", "filter_filenames": "messages.xliff", "limit": 5000, "page": 1}"#,
                    option(options, "query"),
                );
            },
            json_response(
                r#"{"keys": [{"key_name": {"web": "11"}, "key_id": 42}]}"#,
                200,
            ),
        ),
        call(
            "POST",
            None,
            |options| {
                assert_same_json(
                    r#"["10", "12"]"#,
                    &column(at(&body(options), "keys"), "key_name"),
                );
            },
            json_response(
                r#"{"keys": [{"key_name": {"web": "10"}, "key_id": 7}, {"key_name": {"web": "12"}, "key_id": 8}]}"#,
                200,
            ),
        ),
        update(&update_processed, |options| {
            let keys = at(&body(options), "keys").clone();
            assert_same_json("[7, 8, 42]", &column(&keys, "key_id"));
            assert_same_json(
                r#"[
                    [{"language_iso": "en", "translation": "ten"}, {"language_iso": "fr", "translation": "dix"}],
                    [{"language_iso": "en", "translation": "twelve"}],
                    [{"language_iso": "en", "translation": "eleven"}, {"language_iso": "fr", "translation": "onze"}]
                ]"#,
                &column(&keys, "translations"),
            );
        }),
    ]));

    let translator_bag = bag(vec![
        catalogue(
            "en",
            &[(
                "messages",
                &[("10", "ten"), ("11", "eleven"), ("12", "twelve")],
            )],
        ),
        catalogue("fr", &[("messages", &[("10", "dix"), ("11", "onze")])]),
    ]);

    provider.write(&translator_bag).unwrap();
    assert!(
        update_processed.load(Ordering::SeqCst),
        "Translations update was not called."
    );
}

#[rstest]
fn testUpdateProcessWhenLocalTranslationsMatchLokaliseTranslations() {
    let fail_on_put_request: FactoryFn = Arc::new(|method, url, options| {
        assert_eq!(method, "PUT");
        assert_eq!(String::from_utf8_lossy(url), KEYS_URL);
        assert_eq!(text(option(options, "body")), r#"{"keys":[]}"#);

        panic!(
            "PUT request is invalid: an empty `keys` array was provided, resulting in a Lokalise API error"
        );
    });

    let mock_http_client = client(vec![
        call(
            "GET",
            Some(LANGUAGES_URL),
            no_check,
            response(
                r#"{"languages":[{"lang_iso":"en"},{"lang_iso":"fr"}]}"#,
                200,
            ),
        ),
        FactoryItem::Callback(fail_on_put_request),
    ]);

    let provider = provider(Arc::clone(&mock_http_client));

    // TranslatorBag with catalogues that do not store any message to mimic
    // the behaviour of TranslationPushCommand when local translations and
    // Lokalise translations match without any changes in both translation
    // sets.
    let translator_bag = bag(vec![catalogue("en", &[]), catalogue("fr", &[])]);

    provider.write(&translator_bag).unwrap();

    assert_eq!(mock_http_client.get_requests_count(), 1);
}

#[rstest]
fn testWriteGetLanguageServerError() {
    let provider = provider(client(vec![call(
        "GET",
        Some(LANGUAGES_URL),
        no_check,
        response("", 500),
    )]));

    let translator_bag = bag(vec![catalogue(
        "en",
        &[("messages", &[("young_dog", "puppy")])],
    )]);

    assert_thrown(
        provider.write(&translator_bag),
        PROVIDER_EXCEPTION,
        "Unable to get languages from Lokalise.",
    );
}

#[rstest]
fn testWriteCreateLanguageServerError() {
    let provider = provider(client(vec![
        get_languages(r#"{"languages": []}"#),
        create_languages(r#"{"languages": [{"lang_iso": "en"}]}"#, response("", 500)),
    ]));

    let translator_bag = bag(vec![catalogue(
        "en",
        &[("messages", &[("young_dog", "puppy")])],
    )]);

    assert_thrown(
        provider.write(&translator_bag),
        PROVIDER_EXCEPTION,
        "Unable to create languages on Lokalise.",
    );
}

#[rstest]
fn testWriteGetKeysIdsServerError() {
    let provider = provider(client(vec![
        get_languages(r#"{"languages": []}"#),
        create_languages(
            r#"{"languages": [{"lang_iso": "en"}]}"#,
            json_response(r#"{"keys": []}"#, 200),
        ),
        get_keys_ids("", "messages.xliff", response("", 500)),
    ]));

    let translator_bag = bag(vec![catalogue(
        "en",
        &[("messages", &[("young_dog", "puppy")])],
    )]);

    assert_thrown(
        provider.write(&translator_bag),
        PROVIDER_EXCEPTION,
        "Unable to get keys ids from Lokalise.",
    );
}

#[rstest]
fn testWriteCreateKeysServerError() {
    let provider = provider(client(vec![
        get_languages(r#"{"languages": []}"#),
        create_languages(
            r#"{"languages": [{"lang_iso": "en"}]}"#,
            json_response(r#"{"keys": []}"#, 200),
        ),
        get_keys_ids("", "messages.xliff", json_response(r#"{"keys": []}"#, 200)),
        create_keys(
            create_key_body("young_dog", "messages.xliff"),
            response("", 500),
        ),
    ]));

    let translator_bag = bag(vec![catalogue(
        "en",
        &[("messages", &[("young_dog", "puppy")])],
    )]);

    assert_thrown(
        provider.write(&translator_bag),
        PROVIDER_EXCEPTION,
        "Unable to create keys to Lokalise.",
    );
}

#[rstest]
fn testWriteUploadTranslationsServerError() {
    let provider = provider(client(vec![
        get_languages(r#"{"languages": []}"#),
        create_languages(
            r#"{"languages": [{"lang_iso": "en"}]}"#,
            json_response(r#"{"keys": []}"#, 200),
        ),
        get_keys_ids("", "messages.xliff", json_response(r#"{"keys": []}"#, 200)),
        create_keys(
            create_key_body("young_dog", "messages.xliff"),
            created("young_dog", 29),
        ),
        call("PUT", None, no_check, response("", 500)),
    ]));

    let translator_bag = bag(vec![catalogue(
        "en",
        &[("messages", &[("young_dog", "puppy")])],
    )]);

    assert_thrown(
        provider.write(&translator_bag),
        PROVIDER_EXCEPTION,
        "Unable to create/update translations to Lokalise.",
    );
}

/// The XLIFF document Lokalise answers to an export.
fn lokalise_xliff(target_language: &str, units: &[(&str, &str)]) -> String {
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<xliff xmlns=\"urn:oasis:names:tc:xliff:document:1.2\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" version=\"1.2\" xsi:schemaLocation=\"urn:oasis:names:tc:xliff:document:1.2 http://docs.oasis-open.org/xliff/v1.2/os/xliff-core-1.2-strict.xsd\">\n  <file original=\"\" datatype=\"plaintext\" xml:space=\"preserve\" source-language=\"en\" target-language=\"{target_language}\">\n    <header>\n      <tool tool-id=\"lokalise.com\" tool-name=\"Lokalise\"/>\n    </header>\n    <body>\n"
    );
    for (id, target) in units {
        out.push_str("      <trans-unit id=\"");
        out.push_str(id);
        out.push_str("\" resname=\"");
        out.push_str(id);
        out.push_str("\">\n        <source>");
        out.push_str(id);
        out.push_str("</source>\n        <target>");
        out.push_str(target);
        out.push_str("</target>\n      </trans-unit>\n");
    }
    out.push_str("    </body>\n  </file>\n</xliff>");
    out
}

/// `getResponsesForOneLocaleAndOneDomain()`.
fn responses_for_one_locale_and_one_domain(
    row: usize,
) -> (&'static str, &'static str, String, TranslatorBag) {
    let (locale, target_language, hello, greetings) = [
        ("en", "en", "Hello", "Welcome, {firstname}!"),
        ("en_US", "en-US", "Hello", "Welcome, {firstname}!"),
        ("fr", "fr", "Bonjour", "Bienvenue, {firstname} !"),
    ][row];
    (
        locale,
        "messages",
        lokalise_xliff(
            target_language,
            &[("index.greetings", greetings), ("index.hello", hello)],
        ),
        bag(vec![array_load(
            &[("index.hello", hello), ("index.greetings", greetings)],
            locale,
            "messages",
        )]),
    )
}

#[rstest]
#[case::d0(0)]
#[case::d1(1)]
#[case::d2(2)]
fn testReadForOneLocaleAndOneDomain(#[case] row: usize) {
    let (locale, domain, response_content, expected_translator_bag) =
        responses_for_one_locale_and_one_domain(row);

    let expected_body = format!(
        r#"{{"format": "symfony_xliff", "original_filenames": true, "filter_langs": ["{locale}"], "filter_filenames": ["{domain}.xliff"], "export_empty_as": "skip", "replace_breaks": false}}"#
    );
    let mut file = PhpArray::new();
    file.insert("content", Value::from(response_content.as_str()));
    let mut files = PhpArray::new();
    files.insert(
        Key::from_bytes(format!("{domain}.xliff").as_bytes()),
        Value::Array(file),
    );
    let mut by_locale = PhpArray::new();
    by_locale.insert(Key::from_bytes(locale.as_bytes()), Value::Array(files));
    let mut answer = PhpArray::new();
    answer.insert("files", Value::Array(by_locale));
    let answer = JsonMockResponse::new(&Value::Array(answer), PhpArray::new()).unwrap();

    let provider = xliff_provider(client(vec![call(
        "POST",
        Some(EXPORT_URL),
        move |options| assert_json_body(&expected_body, options),
        answer,
    )]));
    let translator_bag = provider.read(&list(&[domain]), &list(&[locale])).unwrap();

    assert_catalogues(&expected_translator_bag, &translator_bag);
}

/// A loader whose `load()` checks each call's arguments against the next
/// expected ones and answers the next catalogue.
struct ConsecutiveLoader {
    expected: Mutex<Vec<(String, String, String, MessageCatalogue)>>,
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
        let (resource_e, locale_e, domain_e, catalogue) = expected.remove(0);
        assert_eq!(
            (
                String::from_utf8_lossy(resource).into_owned(),
                String::from_utf8_lossy(locale).into_owned(),
                String::from_utf8_lossy(domain).into_owned()
            ),
            (resource_e, locale_e, domain_e)
        );
        Ok(catalogue)
    }
}

#[rstest]
#[case::d0(0)]
fn testReadForManyLocalesAndManyDomains(#[case] row: usize) {
    assert_eq!(row, 0);
    let locales = ["en", "fr"];
    let domains = ["messages", "validators"];
    let response_contents = |locale: &str, domain: &str| match (locale, domain) {
        ("en", "messages") => lokalise_xliff(
            "en",
            &[
                ("index.greetings", "Welcome, {firstname}!"),
                ("index.hello", "Hello"),
            ],
        ),
        ("en", "validators") => lokalise_xliff(
            "en",
            &[
                ("lastname.error", "Lastname must contains only letters."),
                ("firstname.error", "Firstname must contains only letters."),
            ],
        ),
        ("fr", "messages") => lokalise_xliff(
            "fr",
            &[
                ("index.greetings", "Bienvenue, {firstname} !"),
                ("index.hello", "Bonjour"),
            ],
        ),
        _ => lokalise_xliff(
            "fr",
            &[
                (
                    "lastname.error",
                    "Le nom de famille ne peut contenir que des lettres.",
                ),
                (
                    "firstname.error",
                    "Le prénom ne peut contenir que des lettres.",
                ),
            ],
        ),
    };
    let expected_translator_bag = bag(vec![
        array_load(
            &[
                ("index.hello", "Hello"),
                ("index.greetings", "Welcome, {firstname}!"),
            ],
            "en",
            "messages",
        ),
        array_load(
            &[
                ("index.hello", "Bonjour"),
                ("index.greetings", "Bienvenue, {firstname} !"),
            ],
            "fr",
            "messages",
        ),
        array_load(
            &[
                ("firstname.error", "Firstname must contains only letters."),
                ("lastname.error", "Lastname must contains only letters."),
            ],
            "en",
            "validators",
        ),
        array_load(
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
        ),
    ]);

    let mut consecutive = Vec::new();
    let mut files = PhpArray::new();
    for locale in locales {
        let mut by_domain = PhpArray::new();
        for domain in domains {
            let content = response_contents(locale, domain);
            let mut file = PhpArray::new();
            file.insert("content", Value::from(content.as_str()));
            by_domain.insert(
                Key::from_bytes(format!("{domain}.xliff").as_bytes()),
                Value::Array(file),
            );
            let loaded = XliffFileLoader::default()
                .load(content.as_bytes(), locale.as_bytes(), domain.as_bytes())
                .unwrap();
            consecutive.push((content, locale.to_owned(), domain.to_owned(), loaded));
        }
        files.insert(Key::from_bytes(locale.as_bytes()), Value::Array(by_domain));
    }
    let mut answer = PhpArray::new();
    answer.insert("files", Value::Array(files));
    let answer = JsonMockResponse::new(&Value::Array(answer), PhpArray::new()).unwrap();

    let loader = Arc::new(ConsecutiveLoader {
        expected: Mutex::new(consecutive),
    });
    let mut case = ProviderTestCase::default();
    let provider = create_provider(
        client(vec![FactoryItem::Response(answer)]),
        Arc::clone(&loader) as Arc<dyn LoaderInterface>,
        case.get_logger(),
        &case.get_default_locale(),
        "api.lokalise.com",
    );

    let translator_bag = provider.read(&list(&domains), &list(&locales)).unwrap();
    // $loader->expects($this->exactly(4))
    assert!(loader.expected.lock().unwrap().is_empty());
    for catalogue in translator_bag.get_catalogues() {
        catalogue.delete_metadata(b"", b"");
    }

    for locale in locales {
        for domain in domains {
            let expected = expected_translator_bag
                .get_catalogue(Some(locale))
                .unwrap()
                .all(Some(domain.as_bytes()));
            let actual = translator_bag
                .get_catalogue(Some(locale))
                .unwrap()
                .all(Some(domain.as_bytes()));
            assert!(
                phpunit_equals(
                    &Value::Array(expected.clone()),
                    &Value::Array(actual.clone())
                ),
                "expected {expected:?}, got {actual:?}"
            );
        }
    }
}

#[rstest]
#[case::d0(&[], &["en"])]
#[case::d1(&["messages"], &[])]
#[case::d2(&[], &[])]
fn testReadWithoutDomainsOrLocalesReadsEverything(
    #[case] domains: &[&'static str],
    #[case] locales: &[&'static str],
) {
    let or = |values: &[&'static str], all: &[&'static str]| -> Vec<&'static str> {
        if values.is_empty() { all } else { values }.to_vec()
    };
    let expected_domains = or(domains, &["messages", "validators"]);
    // Lokalise returns language codes with a "-" separator
    let expected_languages = or(locales, &["en", "pt-BR"]);
    let expected_locales: Vec<String> = expected_languages
        .iter()
        .map(|language| language.replace('-', "_"))
        .collect();

    let mut files = PhpArray::new();
    for language in expected_languages {
        let locale = language.replace('-', "_");
        let mut language_files = PhpArray::new();
        for domain in &expected_domains {
            let content = lokalise_xliff(language, &[("a", &format!("{domain}_{locale}_a"))]);
            language_files.insert(
                format!("{domain}.xliff"),
                Value::Array(pairs(&[("content", &content)])),
            );
        }
        files.insert(language, Value::Array(language_files));
    }
    let mut answer = PhpArray::new();
    answer.insert("files", Value::Array(files));

    // an empty filter is no filter at all for Lokalise
    let filter_langs = Value::Array(list(locales));
    let filter_filenames: Vec<String> = domains
        .iter()
        .map(|domain| format!("{domain}.xliff"))
        .collect();
    let filter_filenames = Value::Array(PhpArray::list(
        filter_filenames
            .iter()
            .map(|name| Value::from(name.as_str())),
    ));

    let provider = xliff_provider(client(vec![call(
        "POST",
        Some(EXPORT_URL),
        move |options| {
            let body = body(options);
            assert!(filter_langs.identical(at(&body, "filter_langs")));
            assert!(filter_filenames.identical(at(&body, "filter_filenames")));
        },
        JsonMockResponse::new(&Value::Array(answer), PhpArray::new()).unwrap(),
    )]));

    let translator_bag = provider.read(&list(domains), &list(locales)).unwrap();

    let actual: Vec<String> = translator_bag
        .get_catalogues()
        .iter()
        .map(|catalogue| catalogue.get_locale().to_string_lossy().into_owned())
        .collect();
    assert_eq!(actual, expected_locales);
    for locale in &expected_locales {
        let catalogue = translator_bag.get_catalogue(Some(locale)).unwrap();
        let mut actual: Vec<String> = catalogue.get_domains().values().map(text).collect();
        actual.sort();
        assert_eq!(actual, expected_domains);
        let domain = expected_domains[0];
        assert_eq!(
            catalogue.all(Some(domain.as_bytes())),
            pairs(&[("a", &format!("{domain}_{locale}_a"))])
        );
    }
}

#[rstest]
fn testReadReturnsEmptyBagWhenLokaliseHasNoKeys() {
    let provider = xliff_provider(client(vec![FactoryItem::Response(json_response(
        r#"{"error": {"code": 406, "message": "No keys for export with current export settings"}}"#,
        406,
    ))]));

    let translator_bag = provider.read(&list(&["messages"]), &list(&["en"])).unwrap();

    assert!(translator_bag.get_catalogues().is_empty());
}

#[rstest]
fn testReadSendsFilterFilenamesAsJsonArray() {
    let provider = xliff_provider(client(vec![call(
        "POST",
        Some(EXPORT_URL),
        |options| {
            let body = body(options);
            assert_same_json(r#"["validators.xliff"]"#, at(&body, "filter_filenames"));
            assert_same_json(r#"["en"]"#, at(&body, "filter_langs"));
        },
        json_response(r#"{"files": []}"#, 200),
    )]));

    // FilteringProvider narrows domains and locales with array_intersect(),
    // which preserves the original keys.
    provider.read(&at_one("validators"), &at_one("en")).unwrap();
}

#[rstest]
fn testReadWithExportAsync() {
    let provider = xliff_provider(client(vec![
        FactoryItem::Response(json_response(
            r#"{"error": {"code": 413, "message": "test"}}"#,
            413,
        )),
        call(
            "POST",
            Some("https://api.lokalise.com/api2/projects/PROJECT_ID/files/async-download"),
            |options| {
                let body = body(options);
                assert_same_json(r#"["foo.xliff"]"#, at(&body, "filter_filenames"));
                assert_same_json(r#"["baz"]"#, at(&body, "filter_langs"));
            },
            json_response(r#"{"process_id": 123}"#, 200),
        ),
        FactoryItem::Response(json_response(
            r#"{"process": {"status": "finished", "details": {"download_url": "https://api.lokalise.com/Symfony-locale.zip"}}}"#,
            200,
        )),
        call(
            "GET",
            Some("https://api.lokalise.com/Symfony-locale.zip"),
            |options| assert!(matches!(option(options, "buffer"), Value::Bool(false))),
            MockResponse::new(symfony_locale_zip(), PhpArray::new()),
        ),
    ]));
    // FilteringProvider narrows domains and locales with array_intersect(),
    // which preserves the original keys.
    let translator_bag = provider.read(&at_one("foo"), &at_one("baz")).unwrap();

    let expected_translator_bag = bag(vec![
        array_load(
            &[
                ("how are you", "How are you?"),
                ("welcome_header", "Hello world!"),
            ],
            "en",
            "no_filename",
        ),
        array_load(
            &[
                ("how are you", "Como estas?"),
                ("welcome_header", "Hola mundo!"),
            ],
            "es",
            "no_filename",
        ),
    ]);
    assert_catalogues(&expected_translator_bag, &translator_bag);
}

#[rstest]
fn testReadWithExportAsyncFailedProcess() {
    let provider = xliff_provider(client(vec![
        FactoryItem::Response(json_response(
            r#"{"error": {"code": 413, "message": "test"}}"#,
            413,
        )),
        FactoryItem::Response(json_response(r#"{"process_id": 123}"#, 200)),
        FactoryItem::Response(json_response(r#"{"process": {"status": "failed"}}"#, 200)),
    ]));

    assert_thrown(
        provider.read(&list(&["foo"]), &list(&["baz"])),
        PROVIDER_EXCEPTION,
        "",
    );
}

#[rstest]
fn testReadDoesNotLoadLocalFiles() {
    let file = std::env::temp_dir().join(format!("sf_lokalise_{}", std::process::id()));
    let content = XliffFileDumper::new("xlf")
        .format_catalogue(
            &catalogue("en", &[("messages", &[("a", "local")])]),
            b"messages",
            &PhpArray::new(),
        )
        .unwrap();
    std::fs::write(&file, &content).unwrap();
    let path = file.to_string_lossy().into_owned();

    let mut answer = PhpArray::new();
    let mut entry = PhpArray::new();
    entry.insert("content", Value::from(path.as_str()));
    let mut files = PhpArray::new();
    files.insert("messages.xliff", Value::Array(entry));
    let mut by_locale = PhpArray::new();
    by_locale.insert("en", Value::Array(files));
    answer.insert("files", Value::Array(by_locale));
    let body = php2rs_compatibility_tools::value::json::encode(&Value::Array(answer), 0, 512)
        .ok()
        .and_then(|e| e.json)
        .unwrap();

    let provider = xliff_provider(client_with_base_uri(vec![FactoryItem::Response(
        MockResponse::new(body, PhpArray::new()),
    )]));

    let result = provider.read(&list(&["messages"]), &list(&["en"]));
    std::fs::remove_file(&file).unwrap();
    assert_thrown(
        result,
        INVALID_RESOURCE,
        "Lokalise did not return XLIFF content for locale \"en\" and file \"messages.xliff\".",
    );
}

#[rstest]
fn testDeleteProcess() {
    let translator_bag = bag(vec![
        catalogue(
            "en",
            &[
                ("messages", &[("a", "trans_en_a")]),
                ("validators", &[("post.num_comments", EN_PLURAL)]),
                ("domain_without_missing_messages", &[]),
            ],
        ),
        catalogue(
            "fr",
            &[
                ("messages", &[("a", "trans_fr_a")]),
                ("validators", &[("post.num_comments", FR_PLURAL)]),
                ("domain_without_missing_messages", &[]),
            ],
        ),
    ]);

    let provider = provider(client_with_base_uri(vec![
        get_keys_ids("a", "messages.xliff", created("a", 29)),
        get_keys_ids(
            "post.num_comments",
            "validators.xliff",
            created("post.num_comments", 92),
        ),
        call(
            "DELETE",
            None,
            |options| assert_eq!(text(option(options, "body")), r#"{"keys":[29,92]}"#),
            response("", 200),
        ),
    ]));

    provider.delete(&translator_bag).unwrap();
}

#[rstest]
fn testDeleteProcessWhenLocalTranslationsMatchLokaliseTranslations() {
    let fail_on_delete_request: FactoryFn = Arc::new(|method, url, options| {
        assert_eq!(method, "DELETE");
        assert_eq!(String::from_utf8_lossy(url), KEYS_URL);
        assert_eq!(text(option(options, "body")), r#"{"keys":[]}"#);

        panic!(
            "DELETE request is invalid: an empty `keys` array was provided, resulting in a Lokalise API error"
        );
    });

    // TranslatorBag with catalogues that do not store any message to mimic
    // the behaviour of TranslationPushCommand when local translations and
    // Lokalise translations match without any changes in both translation
    // sets.
    let translator_bag = bag(vec![catalogue("en", &[]), catalogue("fr", &[])]);

    let mock_http_client =
        client_with_base_uri(vec![FactoryItem::Callback(fail_on_delete_request)]);

    let provider = provider(Arc::clone(&mock_http_client));

    provider.delete(&translator_bag).unwrap();

    assert_eq!(mock_http_client.get_requests_count(), 0);
}

/// A `DELETE` whose body must be `expected`.
fn delete_keys(expected: &'static str) -> FactoryItem {
    call(
        "DELETE",
        Some(KEYS_URL),
        move |options| assert_eq!(text(option(options, "body")), expected),
        response("", 200),
    )
}

#[rstest]
fn testDeleteTreatsACommaAsPartOfTheKey() {
    let find_keys: FactoryFn = Arc::new(|_, _, options| {
        // without a filter, the key with a comma is in the answer
        let has_filter = !text(at(option(options, "query"), "filter_keys")).is_empty();
        Ok(Returned::Response(json_response(
            if has_filter {
                r#"{"keys": [{"key_name": {"web": "city"}, "key_id": 1}, {"key_name": {"web": "state"}, "key_id": 2}]}"#
            } else {
                r#"{"keys": [{"key_name": {"web": "city"}, "key_id": 1}, {"key_name": {"web": "state"}, "key_id": 2}, {"key_name": {"web": "city,state"}, "key_id": 3}]}"#
            },
            200,
        )))
    });
    let http_client = client_with_base_uri(vec![
        FactoryItem::Callback(find_keys),
        delete_keys(r#"{"keys":[3]}"#),
    ]);

    provider(Arc::clone(&http_client))
        .delete(&bag(vec![catalogue(
            "en",
            &[("messages", &[("city,state", "Location")])],
        )]))
        .unwrap();

    assert_eq!(http_client.get_requests_count(), 2);
}

#[rstest]
fn testDeleteKeysWithTheSameNameInSeveralDomains() {
    let http_client = client_with_base_uri(vec![
        FactoryItem::Response(created("title", 29)),
        FactoryItem::Response(created("title", 92)),
        delete_keys(r#"{"keys":[29,92]}"#),
    ]);

    provider(Arc::clone(&http_client))
        .delete(&bag(vec![catalogue(
            "en",
            &[
                ("messages", &[("title", "Home")]),
                ("admin", &[("title", "Admin")]),
            ],
        )]))
        .unwrap();

    assert_eq!(http_client.get_requests_count(), 3);
}

#[rstest]
fn testRateLimitedBulkUpdateFails() {
    let provider = provider(client_with_base_uri(vec![
        FactoryItem::Response(json_response(r#"{"languages": [{"lang_iso": "en"}]}"#, 200)),
        FactoryItem::Response(created("title", 29)),
        FactoryItem::Response(json_response(r#"{"error": {"code": 429}}"#, 429)),
    ]));

    assert_thrown(
        provider.write(&bag(vec![catalogue(
            "en",
            &[("messages", &[("title", "Title")])],
        )])),
        PROVIDER_EXCEPTION,
        "Unable to create/update translations to Lokalise.",
    );
}

#[rstest]
fn testNumericKeysAreKeptWhenLokaliseReturnsSeveralPages() {
    let page = |key_name: &str, key_id: i64| {
        let mut headers = PhpArray::new();
        headers.insert("x-pagination-total-count", Value::from("5001"));
        let mut info = PhpArray::new();
        info.insert("response_headers", Value::Array(headers));
        let keys =
            format!(r#"{{"keys": [{{"key_name": {{"web": "{key_name}"}}, "key_id": {key_id}}}]}}"#);
        FactoryItem::Response(JsonMockResponse::new(&decode(&keys), info).unwrap())
    };
    let http_client = client_with_base_uri(vec![
        FactoryItem::Response(json_response(r#"{"languages": [{"lang_iso": "en"}]}"#, 200)),
        page("404", 29),
        page("500", 92),
        call(
            "PUT",
            Some(KEYS_URL),
            |options| {
                let body = body(options);
                let ids: Vec<String> = at(&body, "keys")
                    .as_array()
                    .unwrap()
                    .values()
                    .map(|key| text(at(key, "key_id")))
                    .collect();
                assert_eq!(ids, ["29", "92"]);
            },
            response("", 200),
        ),
    ]);

    provider(Arc::clone(&http_client))
        .write(&bag(vec![catalogue(
            "en",
            &[("messages", &[("404", "Not found"), ("500", "Server error")])],
        )]))
        .unwrap();

    assert_eq!(http_client.get_requests_count(), 4);
}
