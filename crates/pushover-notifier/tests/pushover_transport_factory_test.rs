//! Upstream: symfony/pushover-notifier Tests/PushoverTransportFactoryTest.php

use php2rs_rustfony_pushover_notifier::PushoverTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> PushoverTransportFactory {
    PushoverTransportFactory::default()
}

#[rstest]
#[case::d0(
    "pushover://api.pushover.net",
    "pushover://userKey:appToken@api.pushover.net"
)]
fn testCreate(factory: PushoverTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "pushover://userKey@appToken")]
#[case::d1(false, "somethingElse://userKey@appToken")]
fn testSupports(factory: PushoverTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://userKey@appToken", None)]
fn testUnsupportedSchemeException(
    factory: PushoverTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}
