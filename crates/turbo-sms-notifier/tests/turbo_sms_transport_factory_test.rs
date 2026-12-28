//! Upstream: symfony/turbo-sms-notifier Tests/TurboSmsTransportFactoryTest.php

use php2rs_rustfony_turbo_sms_notifier::TurboSmsTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> TurboSmsTransportFactory {
    TurboSmsTransportFactory::default()
}

#[rstest]
#[case::d0(
    "turbosms://host.test?from=acme",
    "turbosms://accountSid:authToken@host.test?from=acme"
)]
#[case::d1(
    "turbosms://host.test?from=Symfony+Community",
    "turbosms://accountSid:authToken@host.test?from=Symfony Community"
)]
fn testCreate(factory: TurboSmsTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "turbosms://authToken@default?from=acme")]
#[case::d1(false, "somethingElse://authToken@default?from=acme")]
fn testSupports(factory: TurboSmsTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://authToken@default?from=acme", None)]
#[case::d1("somethingElse://authToken@default", None)]
fn testUnsupportedSchemeException(
    factory: TurboSmsTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::d0("turbosms://default?from=acme", None)]
fn testIncompleteDsnException(
    factory: TurboSmsTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_option_from("turbosms://authToken@default", None)]
fn testMissingRequiredOptionException(
    factory: TurboSmsTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}
