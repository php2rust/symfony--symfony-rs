//! Upstream: symfony/expo-notifier Tests/ExpoTransportFactoryTest.php

use php2rs_rustfony_expo_notifier::ExpoTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> ExpoTransportFactory {
    ExpoTransportFactory::default()
}

#[rstest]
#[case::d0("expo://exp.host/--/api/v2/push/send", "expo://default")]
fn testCreate(factory: ExpoTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "expo://default?accessToken=test")]
#[case::d1(false, "somethingElse://username:password@default")]
fn testSupports(factory: ExpoTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://username:password@default", None)]
fn testUnsupportedSchemeException(
    factory: ExpoTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}
