//! Upstream: symfony/facebook-page-notifier Tests/FacebookPageTransportFactoryTest.php

use php2rs_rustfony_facebook_page_notifier::FacebookPageTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> FacebookPageTransportFactory {
    FacebookPageTransportFactory::default()
}

#[rstest]
#[case::d0(
    "facebook-page://graph.facebook.com?page_id=1895547427139786&api_version=v26.0",
    "facebook-page://token@default?page_id=1895547427139786"
)]
fn testCreate(factory: FacebookPageTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "facebook-page://token@host.test?page_id=1895547427139786")]
#[case::d1(false, "somethingElse://token@host.test?page_id=1895547427139786")]
fn testSupports(factory: FacebookPageTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://token@host.test?page_id=1895547427139786")]
fn testUnsupportedSchemeException(factory: FacebookPageTransportFactory, #[case] dsn: &str) {
    test_case::unsupported_scheme_exception(&factory, dsn, None);
}

#[rstest]
#[case::missing_token("facebook-page://host.test?page_id=1895547427139786")]
fn testIncompleteDsnException(factory: FacebookPageTransportFactory, #[case] dsn: &str) {
    test_case::incomplete_dsn_exception(&factory, dsn, None);
}

#[rstest]
#[case::missing_option("facebook-page://token@host.test")]
fn testMissingRequiredOptionException(factory: FacebookPageTransportFactory, #[case] dsn: &str) {
    test_case::missing_required_option_exception(&factory, dsn, None);
}
