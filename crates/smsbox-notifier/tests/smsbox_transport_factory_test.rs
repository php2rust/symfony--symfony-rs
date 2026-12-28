//! Upstream: symfony/smsbox-notifier Tests/SmsboxTransportFactoryTest.php

use php2rs_rustfony_smsbox_notifier::SmsboxTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> SmsboxTransportFactory {
    SmsboxTransportFactory::default()
}

#[rstest]
#[case::d0(
    "smsbox://host.test?mode=Standard&strategy=4",
    "smsbox://APIKEY@host.test?mode=Standard&strategy=4"
)]
#[case::d1(
    "smsbox://host.test?mode=Expert&strategy=4&sender=SENDER",
    "smsbox://APIKEY@host.test?mode=Expert&strategy=4&sender=SENDER"
)]
fn testCreate(factory: SmsboxTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(
    true,
    "smsbox://APIKEY@host.test?mode=MODE&strategy=STRATEGY&sender=SENDER"
)]
#[case::d1(
    false,
    "somethingElse://APIKEY@host.test?mode=MODE&strategy=STRATEGY&sender=SENDER"
)]
fn testSupports(factory: SmsboxTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0(
    "somethingElse://APIKEY@host.test?mode=MODE&strategy=STRATEGY&sender=SENDER",
    None
)]
#[case::d1("somethingElse://APIKEY@host.test", None)]
fn testUnsupportedSchemeException(
    factory: SmsboxTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::d0("smsbox://APIKEY@host.test?strategy=4&sender=SENDER", None)]
#[case::d1("smsbox://APIKEY@host.test?mode=Standard&sender=SENDER", None)]
fn testIncompleteDsnException(
    factory: SmsboxTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}

#[rstest]
#[case::d0("smsbox://apiKey@host.test?strategy=4", None)]
#[case::d1("smsbox://apiKey@host.test?mode=Standard", None)]
fn testMissingRequiredOptionException(
    factory: SmsboxTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}
