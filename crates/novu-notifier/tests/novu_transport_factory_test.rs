//! Upstream: symfony/novu-notifier Tests/NovuTransportFactoryTest.php

use php2rs_rustfony_novu_notifier::NovuTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> NovuTransportFactory {
    NovuTransportFactory::default()
}

#[rstest]
#[case::d0("novu://host.test", "novu://token@host.test")]
fn testCreate(factory: NovuTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "novu://host")]
#[case::d1(false, "somethingElse://host")]
fn testSupports(factory: NovuTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://token@host", None)]
fn testUnsupportedSchemeException(
    factory: NovuTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_key("novu://host.test", None)]
fn testIncompleteDsnException(
    factory: NovuTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
