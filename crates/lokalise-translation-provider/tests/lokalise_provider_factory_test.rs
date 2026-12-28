//! LokaliseProviderFactoryTest.php: the shared factory tests, the base URI
//! and the API token kept off the download URL.
//!
//! Upstream: symfony/lokalise-translation-provider Tests/LokaliseProviderFactoryTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_lokalise_translation_provider::LokaliseProviderFactory;
use psr_log::NullLogger;
use rstest::rstest;
use symfony_http_client::{
    FactoryItem, JsonMockResponse, MockHttpClient, MockResponse, ResponseFactory, Returned,
};
use symfony_translation::loader::{ArrayLoader, XliffFileLoader};
use symfony_translation::provider::{Dsn, ProviderFactoryInterface};
use symfony_translation::test::{AbstractProviderFactoryTestCase, IncompleteDsnTestTrait};

use crate::support::symfony_locale_zip;

struct Case;

/// `$apiTokens`: the `X-Api-Token` header line of each URL, in order.
type ApiTokens = Vec<(String, Option<String>)>;

impl AbstractProviderFactoryTestCase for Case {
    fn create_factory(&self) -> Box<dyn ProviderFactoryInterface> {
        Box::new(LokaliseProviderFactory::new(
            Arc::new(MockHttpClient::new(ResponseFactory::None, None)),
            Arc::new(NullLogger),
            "en",
            Arc::new(ArrayLoader),
        ))
    }
}

fn json(json: &str, code: i64) -> Arc<symfony_http_client::response::mock_response::MockResponse> {
    let body =
        php2rs_compatibility_tools::value::json::decode_assoc(json.as_bytes(), 512, false).unwrap();
    let mut info = PhpArray::new();
    info.insert("http_code", Value::Int(code));
    JsonMockResponse::new(&body, info).unwrap()
}

#[rstest]
#[case::d0(true, "lokalise://PROJECT_ID:API_KEY@default")]
#[case::d1(false, "somethingElse://PROJECT_ID:API_KEY@default")]
fn testSupports(#[case] expected: bool, #[case] dsn: &str) {
    assert_eq!(Case.supports(dsn).unwrap(), expected);
}

#[rstest]
#[case::d0("lokalise://api.lokalise.com", "lokalise://PROJECT_ID:API_KEY@default")]
fn testCreate(#[case] expected: &str, #[case] dsn: &str) {
    assert_eq!(Case.create(dsn).unwrap(), expected);
}

#[rstest]
#[case::d0("somethingElse://PROJECT_ID:API_KEY@default")]
fn testUnsupportedSchemeException(#[case] dsn: &str) {
    assert!(Case.unsupported_scheme_exception(dsn).is_some());
}

#[rstest]
#[case::d0("lokalise://default")]
fn testIncompleteDsnException(#[case] dsn: &str) {
    assert!(Case.incomplete_dsn_exception(dsn).is_some());
}

#[rstest]
fn testBaseUri() {
    let response = json(r#"{"files": []}"#, 200);
    let http_client =
        MockHttpClient::with_factory(ResponseFactory::sequence(vec![FactoryItem::Response(
            Arc::clone(&response) as _,
        )]));
    let factory = LokaliseProviderFactory::new(
        Arc::new(http_client),
        Arc::new(NullLogger),
        "en",
        Arc::new(ArrayLoader),
    );
    let provider = factory
        .create(&Dsn::new("lokalise://PROJECT_ID:API_KEY@default").unwrap())
        .unwrap();

    // Make a real HTTP request.
    provider
        .read(
            &PhpArray::list([Value::from("messages")]),
            &PhpArray::list([Value::from("en")]),
        )
        .unwrap();

    // assertMatchesRegularExpression('/https:\/\/api.lokalise.com\/api2\/projects\/PROJECT_ID\/*/', ...)
    let url = response.get_request_url().unwrap().to_string();
    assert!(
        url.starts_with("https://api.lokalise.com/api2/projects/PROJECT_ID"),
        "{url}"
    );
}

#[rstest]
fn testApiTokenIsNotSentToTheDownloadUrl() {
    let api_tokens: Arc<Mutex<ApiTokens>> = Arc::default();
    let recorded = Arc::clone(&api_tokens);
    let http_client = MockHttpClient::with_factory(ResponseFactory::callback(
        move |_method, url, options| {
            let url = String::from_utf8_lossy(url).into_owned();
            let token = options
                .get(&Key::from("normalized_headers"))
                .and_then(Value::as_array)
                .and_then(|headers| headers.get(&Key::from("x-api-token")))
                .and_then(Value::as_array)
                .and_then(|values| values.get(&Key::Int(0)))
                .map(|value| value.to_php_string().unwrap().to_string());
            recorded.lock().unwrap().push((url.clone(), token));

            let response: symfony_http_client::Response = match url.as_str() {
                "https://api.lokalise.com/api2/projects/PROJECT_ID/files/export" => {
                    json(r#"{"error": {"code": 413, "message": "test"}}"#, 413)
                }
                "https://api.lokalise.com/api2/projects/PROJECT_ID/files/async-download" => {
                    json(r#"{"process_id": 123}"#, 200)
                }
                "https://api.lokalise.com/api2/projects/PROJECT_ID/processes/123" => json(
                    r#"{"process": {"status": "finished", "details": {"download_url": "https://files.example.com/Symfony-locale.zip"}}}"#,
                    200,
                ),
                "https://files.example.com/Symfony-locale.zip" => {
                    MockResponse::new(symfony_locale_zip(), PhpArray::new())
                }
                other => panic!("UnhandledMatchError: {other}"),
            };
            Ok(Returned::Response(response))
        },
    ));
    let factory = LokaliseProviderFactory::new(
        Arc::new(http_client),
        Arc::new(NullLogger),
        "en",
        Arc::new(XliffFileLoader::default()),
    );

    factory
        .create(&Dsn::new("lokalise://PROJECT_ID:API_KEY@default").unwrap())
        .unwrap()
        .read(
            &PhpArray::list([Value::from("messages")]),
            &PhpArray::list([Value::from("en")]),
        )
        .unwrap();

    let token = Some("X-Api-Token: API_KEY".to_owned());
    assert_eq!(
        *api_tokens.lock().unwrap(),
        vec![
            (
                "https://api.lokalise.com/api2/projects/PROJECT_ID/files/export".to_owned(),
                token.clone()
            ),
            (
                "https://api.lokalise.com/api2/projects/PROJECT_ID/files/async-download".to_owned(),
                token.clone()
            ),
            (
                "https://api.lokalise.com/api2/projects/PROJECT_ID/processes/123".to_owned(),
                token
            ),
            (
                "https://files.example.com/Symfony-locale.zip".to_owned(),
                None
            ),
        ]
    );
}
