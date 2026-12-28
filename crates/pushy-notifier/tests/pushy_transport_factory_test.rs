//! Upstream: symfony/pushy-notifier Tests/PushyTransportFactoryTest.php

use php2rs_rustfony_pushy_notifier::PushyTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> PushyTransportFactory {
    PushyTransportFactory::default()
}

#[rstest]
#[case::d0("pushy://api.pushy.me", "pushy://apiKey@api.pushy.me")]
fn testCreate(factory: PushyTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "pushy://apiKey")]
#[case::d1(false, "somethingElse://apiKey")]
fn testSupports(factory: PushyTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://apiKey", None)]
fn testUnsupportedSchemeException(
    factory: PushyTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}
