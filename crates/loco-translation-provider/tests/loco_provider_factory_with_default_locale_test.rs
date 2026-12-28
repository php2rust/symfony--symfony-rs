//! LocoProviderFactoryWithDefaultLocaleTest.php: the factory tests of
//! `LocoProviderFactoryTest`, with the deprecated constructor, which has a
//! `$defaultLocale`.
//!
//! Upstream: symfony/loco-translation-provider Tests/LocoProviderFactoryWithDefaultLocaleTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_loco_translation_provider::LocoProviderFactory;
use psr_log::NullLogger;
use rstest::rstest;
use symfony_http_client::{FactoryItem, MockHttpClient, ResponseFactory};
use symfony_translation::dumper::FileDumper;
use symfony_translation::exception::Error;
use symfony_translation::loader::ArrayLoader;
use symfony_translation::message_catalogue::MessageCatalogue;
use symfony_translation::provider::{Dsn, ProviderFactoryInterface};
use symfony_translation::test::{AbstractProviderFactoryTestCase, IncompleteDsnTestTrait};

use crate::loco_provider_test::{bag, callback, catalogue, response};

const DEPRECATION: &str = "Since symfony/loco-translation-provider 8.2: \"Symfony\\Component\\Translation\\Bridge\\Loco\\LocoProviderFactory\" constructor \"$defaultLocale\" parameter has no effect and will be removed in version 9.0.";

/// Creates a factory with the deprecated constructor, and checks its
/// deprecation.
fn deprecated_factory(
    client: MockHttpClient,
    dumper: Option<Arc<dyn FileDumper>>,
) -> LocoProviderFactory {
    let (factory, deprecations) = symfony_deprecation_contracts::collect(|| {
        LocoProviderFactory::with_default_locale(
            Arc::new(client),
            Arc::new(NullLogger),
            "en",
            Arc::new(ArrayLoader),
            None,
            dumper,
        )
    });
    assert_eq!(deprecations.len(), 1);
    assert_eq!(
        String::from_utf8_lossy(&deprecations[0].message),
        DEPRECATION
    );
    factory
}

struct Case;

impl AbstractProviderFactoryTestCase for Case {
    fn create_factory(&self) -> Box<dyn ProviderFactoryInterface> {
        Box::new(deprecated_factory(
            MockHttpClient::new(ResponseFactory::None, None),
            None,
        ))
    }
}

/// The anonymous `XliffFileDumper` of the test.
struct InjectedDumper;

impl FileDumper for InjectedDumper {
    fn format_catalogue(
        &self,
        _messages: &MessageCatalogue,
        _domain: &[u8],
        _options: &PhpArray,
    ) -> Result<Vec<u8>, Error> {
        Ok(b"dumped by the injected dumper".to_vec())
    }

    fn get_extension(&self) -> &'static str {
        "xlf"
    }

    fn relative_path_template(&self) -> &'static str {
        "%domain%.%locale%.%extension%"
    }
}

#[rstest]
fn testDumperIsPassedToTheProvider() {
    let responses: Vec<FactoryItem> = vec![
        callback(|_, _, _| response(r#"[{"code":"en"}]"#, 200)),
        callback(|_, _, options| {
            assert!(
                options
                    .get(&"body".into())
                    .unwrap()
                    .identical(&Value::from("dumped by the injected dumper"))
            );
            response("", 200)
        }),
    ];
    let factory = deprecated_factory(
        MockHttpClient::new(ResponseFactory::sequence(responses), None),
        Some(Arc::new(InjectedDumper)),
    );

    factory
        .create(&Dsn::new("loco://API_KEY@default").unwrap())
        .unwrap()
        .write(&bag(vec![catalogue(
            "en",
            &[("messages", &[("a", "trans_en_a")])],
        )]))
        .unwrap();
}

#[rstest]
#[case::d0(true, "loco://API_KEY@default")]
#[case::d1(false, "somethingElse://API_KEY@default")]
fn testSupports(#[case] expected: bool, #[case] dsn: &str) {
    assert_eq!(Case.supports(dsn).unwrap(), expected);
}

#[rstest]
#[case::d0("loco://localise.biz", "loco://API_KEY@default")]
#[case::d1(
    "loco://localise.biz?status=translated,provisional",
    "loco://API_KEY@default?status=translated,provisional"
)]
fn testCreate(#[case] expected: &str, #[case] dsn: &str) {
    assert_eq!(Case.create(dsn).unwrap(), expected);
}

#[rstest]
#[case::d0("somethingElse://API_KEY@default")]
fn testUnsupportedSchemeException(#[case] dsn: &str) {
    assert!(Case.unsupported_scheme_exception(dsn).is_some());
}

#[rstest]
#[case::d0("loco://default")]
fn testIncompleteDsnException(#[case] dsn: &str) {
    assert!(Case.incomplete_dsn_exception(dsn).is_some());
}
