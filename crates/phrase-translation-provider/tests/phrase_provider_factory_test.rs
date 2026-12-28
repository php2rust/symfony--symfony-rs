//! PhraseProviderFactoryTest.php: the shared factory tests, the required
//! `userAgent` option and the options given to the client's
//! `withOptions()`.
//!
//! Upstream: symfony/phrase-translation-provider Tests/PhraseProviderFactoryTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_phrase_translation_provider::PhraseProviderFactory;
use psr_log::NullLogger;
use rstest::rstest;
use symfony_cache::null_adapter::NullAdapter;
use symfony_http_client::{
    HttpClientInterface, MockHttpClient, Response, ResponseFactory, ResponseStream,
};
use symfony_translation::dumper::XliffFileDumper;
use symfony_translation::exception::Class;
use symfony_translation::loader::ArrayLoader;
use symfony_translation::provider::{Dsn, ProviderFactoryInterface};
use symfony_translation::test::{AbstractProviderFactoryTestCase, IncompleteDsnTestTrait};

struct Case;

/// `createFactory($httpClient)`.
fn create_factory(
    http_client: Option<Arc<dyn symfony_http_client::shared::ConfigurableClient>>,
) -> PhraseProviderFactory<NullAdapter> {
    PhraseProviderFactory::new(
        http_client.unwrap_or_else(|| Arc::new(MockHttpClient::new(ResponseFactory::None, None))),
        Arc::new(NullLogger),
        Arc::new(ArrayLoader),
        Arc::new(XliffFileDumper::new("xlf")),
        Arc::new(NullAdapter),
        "en_GB",
    )
}

impl AbstractProviderFactoryTestCase for Case {
    fn create_factory(&self) -> Box<dyn ProviderFactoryInterface> {
        Box::new(create_factory(None))
    }
}

fn message(error: &symfony_translation::exception::Error) -> String {
    String::from_utf8_lossy(error.get_message()).into_owned()
}

#[rstest]
fn testRequiredUserAgentOption() {
    let factory = create_factory(None);
    let dsn = Dsn::new("phrase://PROJECT_ID:API_TOKEN@default").unwrap();

    let error = factory.create(&dsn).err().unwrap();
    assert_eq!(*error.class(), Class::MissingRequiredOption);
    assert_eq!(
        message(&error),
        "The option \"userAgent\" is required but missing."
    );
}

/// `$this->createMock(HttpClientInterface::class)`: records the options of
/// `withOptions()`.
#[derive(Clone, Default)]
struct RecordingClient(Arc<Mutex<Vec<PhpArray>>>);

impl HttpClientInterface for RecordingClient {
    fn request(
        &self,
        _method: &str,
        _url: &[u8],
        _options: PhpArray,
    ) -> symfony_http_client::Result<Response> {
        panic!("request() is not expected");
    }

    fn stream(&self, _responses: Vec<Response>, _timeout: Option<f64>) -> ResponseStream {
        panic!("stream() is not expected");
    }

    fn with_options(&self, options: PhpArray) -> symfony_http_client::Result<Self> {
        self.0.lock().unwrap().push(options);
        Ok(self.clone())
    }
}

#[rstest]
fn testHttpClientConfig() {
    let http_client = RecordingClient::default();
    let dsn =
        Dsn::new("phrase://PROJECT_ID:API_TOKEN@api.us.app.phrase.com:8080?userAgent=myProject")
            .unwrap();

    create_factory(Some(Arc::new(http_client.clone())))
        .create(&dsn)
        .unwrap();

    let mut headers = PhpArray::new();
    headers.insert("Authorization", Value::from("token API_TOKEN"));
    headers.insert("User-Agent", Value::from("myProject"));
    let mut expected = PhpArray::new();
    expected.insert(
        "base_uri",
        Value::from("https://api.us.app.phrase.com:8080/v2/projects/PROJECT_ID/"),
    );
    expected.insert("headers", Value::Array(headers));

    let calls = http_client.0.lock().unwrap();
    assert_eq!(calls.len(), 1, "withOptions() is called once");
    assert!(Value::Array(expected).identical(&Value::Array(calls[0].clone())));
    assert!(calls[0].get(&Key::from("base_uri")).is_some());
}

#[rstest]
#[case::default_datacenter(
    "phrase://api.phrase.com",
    "phrase://PROJECT_ID:API_TOKEN@default?userAgent=myProject"
)]
#[case::us_datacenter(
    "phrase://api.us.app.phrase.com:8080",
    "phrase://PROJECT_ID:API_TOKEN@api.us.app.phrase.com:8080?userAgent=myProject"
)]
fn testCreate(#[case] expected: &str, #[case] dsn: &str) {
    assert_eq!(Case.create(dsn).unwrap(), expected);
}

#[rstest]
#[case::d0(
    "phrase://default",
    "Invalid \"phrase://default\" provider DSN: User is not set."
)]
fn testIncompleteDsnException(#[case] dsn: &str, #[case] expected_message: &str) {
    let error = Case.incomplete_dsn_exception(dsn).unwrap();
    assert_eq!(message(&error), expected_message);
}

#[rstest]
#[case::d0(
    "unsupported://API_TOKEN@default",
    "The \"unsupported\" scheme is not supported; supported schemes for translation provider \"phrase\" are: \"phrase\"."
)]
fn testUnsupportedSchemeException(#[case] dsn: &str, #[case] expected_message: &str) {
    let error = Case.unsupported_scheme_exception(dsn).unwrap();
    assert_eq!(message(&error), expected_message);
}

#[rstest]
#[case::supported(true, "phrase://PROJECT_ID:API_TOKEN@default?userAgent=myProject")]
#[case::not_supported(
    false,
    "unsupported://PROJECT_ID:API_TOKEN@default?userAgent=myProject"
)]
fn testSupports(#[case] expected: bool, #[case] dsn: &str) {
    assert_eq!(Case.supports(dsn).unwrap(), expected);
}
