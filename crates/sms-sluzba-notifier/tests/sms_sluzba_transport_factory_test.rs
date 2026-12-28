//! Upstream: symfony/sms-sluzba-notifier Tests/SmsSluzbaTransportFactoryTest.php

use php2rs_rustfony_sms_sluzba_notifier::SmsSluzbaTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> SmsSluzbaTransportFactory {
    SmsSluzbaTransportFactory::default()
}

#[rstest]
#[case::d0("sms-sluzba://host.test", "sms-sluzba://username:password@host.test")]
fn testCreate(factory: SmsSluzbaTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "sms-sluzba://username:password@default")]
#[case::d1(false, "somethingElse://username:password@default")]
fn testSupports(factory: SmsSluzbaTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://username:password@default", None)]
fn testUnsupportedSchemeException(
    factory: SmsSluzbaTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_username_and_password("sms-sluzba://host", None)]
#[case::missing_password("sms-sluzba://username@host", None)]
fn testIncompleteDsnException(
    factory: SmsSluzbaTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
