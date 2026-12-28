//! Upstream: symfony/one-signal-notifier Tests/OneSignalTransportFactoryTest.php

use php2rs_rustfony_one_signal_notifier::OneSignalTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> OneSignalTransportFactory {
    OneSignalTransportFactory::default()
}

#[rstest]
#[case::d0("onesignal://app_id@host.test", "onesignal://app_id:api_key@host.test")]
fn testCreate(factory: OneSignalTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "onesignal://token@host")]
#[case::d1(false, "somethingElse://token@host")]
fn testSupports(factory: OneSignalTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://token@host", None)]
fn testUnsupportedSchemeException(
    factory: OneSignalTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_app_id("onesignal://:api_key@host.test", None)]
#[case::missing_api_key("onesignal://app_id:@host.test", None)]
fn testIncompleteDsnException(
    factory: OneSignalTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
