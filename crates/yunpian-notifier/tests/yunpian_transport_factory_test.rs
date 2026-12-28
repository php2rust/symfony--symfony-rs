//! Upstream: symfony/yunpian-notifier Tests/YunpianTransportFactoryTest.php

use php2rs_rustfony_yunpian_notifier::YunpianTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> YunpianTransportFactory {
    YunpianTransportFactory::default()
}

#[rstest]
#[case::d0("yunpian://host.test", "yunpian://api_key@host.test")]
fn testCreate(factory: YunpianTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "yunpian://api_key@default")]
#[case::d1(false, "somethingElse://api_key@default")]
fn testSupports(factory: YunpianTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://api_key@default", None)]
fn testUnsupportedSchemeException(
    factory: YunpianTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::d0("yunpian://default", None)]
fn testIncompleteDsnException(
    factory: YunpianTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
