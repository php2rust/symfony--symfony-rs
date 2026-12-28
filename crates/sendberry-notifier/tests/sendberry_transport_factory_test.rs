//! Upstream: symfony/sendberry-notifier Tests/SendberryTransportFactoryTest.php

use php2rs_rustfony_sendberry_notifier::SendberryTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> SendberryTransportFactory {
    SendberryTransportFactory::default()
}

#[rstest]
#[case::d0(
    "sendberry://host.test?from=+0611223344",
    "sendberry://user:password@host.test?auth_key=auth_key&from=%2B0611223344"
)]
fn testCreate(factory: SendberryTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "sendberry://api_key@default?from=%2B0611223344")]
#[case::d1(false, "somethingElse://api_key@default?from=0611223344")]
fn testSupports(factory: SendberryTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://api_key@default?from=+0611223344", None)]
#[case::d1("somethingElse://api_key@default", None)]
fn testUnsupportedSchemeException(
    factory: SendberryTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::d0("sendberry://default?from=%2B0611223344", None)]
fn testIncompleteDsnException(
    factory: SendberryTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_option_auth_key("sendberry://username:password@default?from=from", None)]
#[case::missing_option_from("sendberry://username:password@default?auth_key=auth_key", None)]
fn testMissingRequiredOptionException(
    factory: SendberryTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}
