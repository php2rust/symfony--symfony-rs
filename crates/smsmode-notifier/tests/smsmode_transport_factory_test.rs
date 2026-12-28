//! Upstream: symfony/smsmode-notifier Tests/SmsmodeTransportFactoryTest.php

use php2rs_rustfony_smsmode_notifier::SmsmodeTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> SmsmodeTransportFactory {
    SmsmodeTransportFactory::default()
}

#[rstest]
#[case::d0(
    "smsmode://host.test?from=test",
    "smsmode://ApiKey@host.test?from=test"
)]
fn testCreate(factory: SmsmodeTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "smsmode://apiKey@default?from=test")]
#[case::d1(false, "somethingElse://apiKey@default?from=test")]
fn testSupports(factory: SmsmodeTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://apiKey@default?from=test", None)]
fn testUnsupportedSchemeException(
    factory: SmsmodeTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_api_key("smsmode://@default?from=test", None)]
fn testIncompleteDsnException(
    factory: SmsmodeTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_option_from("smsmode://apiKey@default", None)]
fn testMissingRequiredOptionException(
    factory: SmsmodeTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}
