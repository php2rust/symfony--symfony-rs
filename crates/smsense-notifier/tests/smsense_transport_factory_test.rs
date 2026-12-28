//! Upstream: symfony/smsense-notifier Tests/SmsenseTransportFactoryTest.php

use php2rs_rustfony_smsense_notifier::SmsenseTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> SmsenseTransportFactory {
    SmsenseTransportFactory::default()
}

#[rstest]
#[case::d0(
    "smsense://host.test?from=Symfony",
    "smsense://api_token@host.test?from=Symfony"
)]
fn testCreate(factory: SmsenseTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "smsense://api_key@default")]
#[case::d1(false, "somethingElse://api_key@default")]
fn testSupports(factory: SmsenseTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://api_key@default", None)]
fn testUnsupportedSchemeException(
    factory: SmsenseTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::d0("smsense://default", None)]
fn testIncompleteDsnException(
    factory: SmsenseTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
