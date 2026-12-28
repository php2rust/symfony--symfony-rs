//! LocoProviderFactoryTest.php: the shared factory tests, with the
//! factory given a translator bag.
//!
//! Upstream: symfony/loco-translation-provider Tests/LocoProviderFactoryTest.php

use std::sync::Arc;

use php2rs_rustfony_loco_translation_provider::LocoProviderFactory;
use psr_log::NullLogger;
use rstest::rstest;
use symfony_http_client::{MockHttpClient, ResponseFactory};
use symfony_translation::loader::ArrayLoader;
use symfony_translation::provider::ProviderFactoryInterface;
use symfony_translation::test::{AbstractProviderFactoryTestCase, IncompleteDsnTestTrait};
use symfony_translation::translator_bag::{TranslatorBag, TranslatorBagInterface};

/// The test case; `with_bag` is false for
/// `LocoProviderFactoryWithoutTranslatorBagTest`.
pub struct Case {
    pub with_bag: bool,
}

impl AbstractProviderFactoryTestCase for Case {
    fn create_factory(&self) -> Box<dyn ProviderFactoryInterface> {
        let translator_bag: Option<Arc<dyn TranslatorBagInterface>> = if self.with_bag {
            Some(Arc::new(TranslatorBag::new()))
        } else {
            None
        };
        Box::new(LocoProviderFactory::new(
            Arc::new(MockHttpClient::new(ResponseFactory::None, None)),
            Arc::new(NullLogger),
            Arc::new(ArrayLoader),
            translator_bag,
            None,
        ))
    }
}

const CASE: Case = Case { with_bag: true };

/// `supportsProvider()`.
pub fn supports(case: &Case, expected: bool, dsn: &str) {
    assert_eq!(case.supports(dsn).unwrap(), expected);
}

/// `createProvider()`.
pub fn create(case: &Case, expected: &str, dsn: &str) {
    assert_eq!(case.create(dsn).unwrap(), expected);
}

/// `unsupportedSchemeProvider()`.
pub fn unsupported_scheme(case: &Case, dsn: &str) {
    assert!(case.unsupported_scheme_exception(dsn).is_some());
}

/// `incompleteDsnProvider()`.
pub fn incomplete_dsn(case: &Case, dsn: &str) {
    assert!(case.incomplete_dsn_exception(dsn).is_some());
}

#[rstest]
#[case::d0(true, "loco://API_KEY@default")]
#[case::d1(false, "somethingElse://API_KEY@default")]
fn testSupports(#[case] expected: bool, #[case] dsn: &str) {
    supports(&CASE, expected, dsn);
}

#[rstest]
#[case::d0("loco://localise.biz", "loco://API_KEY@default")]
#[case::d1(
    "loco://localise.biz?status=translated,provisional",
    "loco://API_KEY@default?status=translated,provisional"
)]
fn testCreate(#[case] expected: &str, #[case] dsn: &str) {
    create(&CASE, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://API_KEY@default")]
fn testUnsupportedSchemeException(#[case] dsn: &str) {
    unsupported_scheme(&CASE, dsn);
}

#[rstest]
#[case::d0("loco://default")]
fn testIncompleteDsnException(#[case] dsn: &str) {
    incomplete_dsn(&CASE, dsn);
}
