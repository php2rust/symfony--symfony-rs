//! Upstream: symfony/sms-factor-notifier Tests/SmsFactorTransportFactoryTest.php

use php2rs_rustfony_sms_factor_notifier::SmsFactorTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> SmsFactorTransportFactory {
    SmsFactorTransportFactory::default()
}

#[rstest]
#[case::d0(
    "sms-factor://api.smsfactor.com?sender=MyCompany&push_type=alert",
    "sms-factor://TOKEN@default?push_type=alert&sender=MyCompany"
)]
#[case::d1(
    "sms-factor://host.test?sender=MyCompany&push_type=marketing",
    "sms-factor://TOKEN@host.test?push_type=marketing&sender=MyCompany"
)]
fn testCreate(factory: SmsFactorTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "sms-factor://TOKEN@default?sender=MyCompany&push_type=alert")]
#[case::d1(
    true,
    "sms-factor://TOKEN@default?sender=MyCompany&push_type=marketing"
)]
#[case::d2(true, "sms-factor://TOKEN@default?sender=MyCompany")]
#[case::d3(true, "sms-factor://TOKEN@default")]
#[case::d4(true, "sms-factor://TOKEN@api.example.com")]
#[case::d5(false, "somethingElse://TOKEN@default")]
fn testSupports(factory: SmsFactorTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://TOKEN@default", None)]
fn testUnsupportedSchemeException(
    factory: SmsFactorTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_token("sms-factor://default?sender=MyCompany&push_type=marketing", None)]
fn testIncompleteDsnException(
    factory: SmsFactorTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
