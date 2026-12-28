//! Upstream: symfony/smsapi-notifier Tests/SmsapiTransportFactoryTest.php

use php2rs_rustfony_smsapi_notifier::SmsapiTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> SmsapiTransportFactory {
    SmsapiTransportFactory::default()
}

#[rstest]
#[case::d0("smsapi://host.test", "smsapi://token@host.test")]
#[case::d1(
    "smsapi://host.test?from=testFrom",
    "smsapi://token@host.test?from=testFrom"
)]
#[case::d2(
    "smsapi://host.test?from=testFrom",
    "smsapi://token@host.test?from=testFrom&test=0"
)]
#[case::d3(
    "smsapi://host.test?from=testFrom",
    "smsapi://token@host.test?from=testFrom&fast=0"
)]
#[case::d4(
    "smsapi://host.test?from=testFrom",
    "smsapi://token@host.test?from=testFrom&test=false"
)]
#[case::d5(
    "smsapi://host.test?from=testFrom",
    "smsapi://token@host.test?from=testFrom&fast=false"
)]
#[case::d6(
    "smsapi://host.test?from=testFrom&test=1",
    "smsapi://token@host.test?from=testFrom&test=1"
)]
#[case::d7(
    "smsapi://host.test?from=testFrom&fast=1",
    "smsapi://token@host.test?from=testFrom&fast=1"
)]
#[case::d8(
    "smsapi://host.test?from=testFrom&test=1",
    "smsapi://token@host.test?from=testFrom&test=true"
)]
#[case::d9(
    "smsapi://host.test?from=testFrom&fast=1",
    "smsapi://token@host.test?from=testFrom&fast=true"
)]
fn testCreate(factory: SmsapiTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "smsapi://host")]
#[case::d1(true, "smsapi://host?fast=1")]
#[case::d2(true, "smsapi://host?test=1")]
#[case::d3(true, "smsapi://host?from=testFrom")]
#[case::d4(true, "smsapi://host?from=testFrom&fast=1")]
#[case::d5(true, "smsapi://host?from=testFrom&test=1")]
#[case::d6(false, "somethingElse://host?from=testFrom")]
fn testSupports(factory: SmsapiTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://token@host?from=testFrom", None)]
fn testUnsupportedSchemeException(
    factory: SmsapiTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_token("smsapi://host.test?from=testFrom", None)]
fn testIncompleteDsnException(
    factory: SmsapiTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
