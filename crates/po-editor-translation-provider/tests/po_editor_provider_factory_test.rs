//! PoEditorProviderFactoryTest.php: the shared factory tests.
//!
//! Upstream: symfony/po-editor-translation-provider Tests/PoEditorProviderFactoryTest.php

use std::sync::Arc;

use php2rs_rustfony_po_editor_translation_provider::PoEditorProviderFactory;
use psr_log::NullLogger;
use rstest::rstest;
use symfony_http_client::{MockHttpClient, ResponseFactory};
use symfony_translation::loader::ArrayLoader;
use symfony_translation::provider::ProviderFactoryInterface;
use symfony_translation::test::{AbstractProviderFactoryTestCase, IncompleteDsnTestTrait};

struct Case;

impl AbstractProviderFactoryTestCase for Case {
    fn create_factory(&self) -> Box<dyn ProviderFactoryInterface> {
        Box::new(PoEditorProviderFactory::new(
            Arc::new(MockHttpClient::new(ResponseFactory::None, None)),
            Arc::new(NullLogger),
            "en",
            Arc::new(ArrayLoader),
        ))
    }
}

#[rstest]
#[case::d0(true, "poeditor://PROJECT_ID:API_KEY@default")]
#[case::d1(false, "somethingElse://PROJECT_ID:API_KEY@default")]
fn testSupports(#[case] expected: bool, #[case] dsn: &str) {
    assert_eq!(Case.supports(dsn).unwrap(), expected);
}

#[rstest]
#[case::d0("poeditor://api.poeditor.com", "poeditor://PROJECT_ID:API_KEY@default")]
fn testCreate(#[case] expected: &str, #[case] dsn: &str) {
    assert_eq!(Case.create(dsn).unwrap(), expected);
}

#[rstest]
#[case::d0("somethingElse://PROJECT_ID:API_KEY@default")]
fn testUnsupportedSchemeException(#[case] dsn: &str) {
    assert!(Case.unsupported_scheme_exception(dsn).is_some());
}

#[rstest]
#[case::d0("poeditor://default")]
fn testIncompleteDsnException(#[case] dsn: &str) {
    assert!(Case.incomplete_dsn_exception(dsn).is_some());
}
