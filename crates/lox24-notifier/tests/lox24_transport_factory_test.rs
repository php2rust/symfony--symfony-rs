//! Upstream: symfony/lox24-notifier Tests/Lox24TransportFactoryTest.php

use php2rs_rustfony_lox24_notifier::Lox24TransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> Lox24TransportFactory {
    Lox24TransportFactory::default()
}

#[rstest]
#[case::d0(
    "lox24://api.lox24.eu?from=0611223344",
    "lox24://USERID:TOKEN@default?from=0611223344"
)]
#[case::d1(
    "lox24://host.test?from=0611223344",
    "lox24://USERID:TOKEN@host.test?from=0611223344"
)]
fn testCreate(factory: Lox24TransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(
    true,
    "lox24://123456:aaaabbbbbbccccccdddddeeee@default?from=0611223344"
)]
#[case::d1(false, "somethingElse://accountSid:authToken@default?from=0611223344")]
fn testSupports(factory: Lox24TransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::missing_token("invalid://default?from=0611223344", None)]
fn testUnsupportedSchemeException(
    factory: Lox24TransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_token("lox24://default?from=0611223344", None)]
fn testIncompleteDsnException(
    factory: Lox24TransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_option_from("lox24://accountSid:authToken@default", None)]
fn testMissingRequiredOptionException(
    factory: Lox24TransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}
