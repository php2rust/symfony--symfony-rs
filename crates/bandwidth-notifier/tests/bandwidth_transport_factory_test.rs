//! Upstream: symfony/bandwidth-notifier Tests/BandwidthTransportFactoryTest.php

use php2rs_rustfony_bandwidth_notifier::BandwidthTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> BandwidthTransportFactory {
    BandwidthTransportFactory::default()
}

#[rstest]
#[case::d0(
    "bandwidth://host.test?from=0611223344&account_id=account_id&application_id=application_id&priority=priority",
    "bandwidth://username:password@host.test?from=0611223344&account_id=account_id&application_id=application_id&priority=priority"
)]
#[case::d1(
    "bandwidth://host.test?from=0611223344&account_id=account_id&application_id=application_id",
    "bandwidth://username:password@host.test?from=0611223344&account_id=account_id&application_id=application_id"
)]
fn testCreate(factory: BandwidthTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::missing_password(
    "bandwidth://username@default?account_id=account_id&application_id=application_id&priority=priority"
)]
fn testIncompleteDsnException(factory: BandwidthTransportFactory, #[case] dsn: &str) {
    test_case::incomplete_dsn_exception(&factory, dsn, None);
}

#[rstest]
#[case::missing_option_from(
    "bandwidth://username:password@default?account_id=account_id&application_id=application_id&priority=priority"
)]
#[case::missing_option_account_id(
    "bandwidth://username:password@default?from=0611223344&application_id=application_id&priority=priority"
)]
#[case::missing_option_application_id(
    "bandwidth://username:password@default?from=0611223344&account_id=account_id&priority=priority"
)]
fn testMissingRequiredOptionException(factory: BandwidthTransportFactory, #[case] dsn: &str) {
    test_case::missing_required_option_exception(&factory, dsn, None);
}

#[rstest]
#[case::d0(
    true,
    "bandwidth://username:password@default?from=0611223344&account_id=account_id&application_id=application_id&priority=priority"
)]
#[case::d1(
    false,
    "somethingElse://username:password@default?from=0611223344&account_id=account_id&application_id=application_id&priority=priority"
)]
fn testSupports(factory: BandwidthTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0(
    "somethingElse://username:password@default?from=0611223344&account_id=account_id&application_id=application_id&priority=priority"
)]
#[case::d1(
    "somethingElse://username:password@default?account_id=account_id&application_id=application_id&priority=priority"
)]
fn testUnsupportedSchemeException(factory: BandwidthTransportFactory, #[case] dsn: &str) {
    test_case::unsupported_scheme_exception(&factory, dsn, None);
}
