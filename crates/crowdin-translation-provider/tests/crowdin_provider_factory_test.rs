//! CrowdinProviderFactoryTest.php: the shared factory tests.
//!
//! Upstream: symfony/crowdin-translation-provider Tests/CrowdinProviderFactoryTest.php

use std::sync::Arc;

use php2rs_rustfony_crowdin_translation_provider::CrowdinProviderFactory;
use psr_log::NullLogger;
use rstest::rstest;
use symfony_http_client::{MockHttpClient, ResponseFactory};
use symfony_translation::dumper::XliffFileDumper;
use symfony_translation::loader::ArrayLoader;
use symfony_translation::provider::ProviderFactoryInterface;
use symfony_translation::test::{AbstractProviderFactoryTestCase, IncompleteDsnTestTrait};

struct Case;

impl AbstractProviderFactoryTestCase for Case {
    fn create_factory(&self) -> Box<dyn ProviderFactoryInterface> {
        Box::new(CrowdinProviderFactory::new(
            Arc::new(MockHttpClient::new(ResponseFactory::None, None)),
            Arc::new(NullLogger),
            "en",
            Arc::new(ArrayLoader),
            XliffFileDumper::new("xlf"),
        ))
    }
}

#[rstest]
#[case::d0(true, "crowdin://PROJECT_ID:API_TOKEN@default")]
#[case::d1(false, "somethingElse://PROJECT_ID:API_TOKEN@default")]
fn testSupports(#[case] expected: bool, #[case] dsn: &str) {
    assert_eq!(Case.supports(dsn).unwrap(), expected);
}

#[rstest]
#[case::d0("crowdin://api.crowdin.com", "crowdin://PROJECT_ID:API_TOKEN@default")]
#[case::d1(
    "crowdin://ORGANIZATION_DOMAIN.api.crowdin.com",
    "crowdin://PROJECT_ID:API_TOKEN@ORGANIZATION_DOMAIN.default"
)]
fn testCreate(#[case] expected: &str, #[case] dsn: &str) {
    assert_eq!(Case.create(dsn).unwrap(), expected);
}

#[rstest]
#[case::d0("somethingElse://API_TOKEN@default")]
fn testUnsupportedSchemeException(#[case] dsn: &str) {
    assert!(Case.unsupported_scheme_exception(dsn).is_some());
}

#[rstest]
#[case::d0("crowdin://default")]
fn testIncompleteDsnException(#[case] dsn: &str) {
    assert!(Case.incomplete_dsn_exception(dsn).is_some());
}
