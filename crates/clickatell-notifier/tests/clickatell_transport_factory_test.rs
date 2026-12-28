//! Upstream: symfony/clickatell-notifier Tests/ClickatellTransportFactoryTest.php

use php2rs_rustfony_clickatell_notifier::ClickatellTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> ClickatellTransportFactory {
    ClickatellTransportFactory::default()
}

#[rstest]
#[case::d0(
    "clickatell://host.test?from=0611223344",
    "clickatell://authtoken@host.test?from=0611223344"
)]
fn testCreate(factory: ClickatellTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "clickatell://authtoken@default?from=0611223344")]
#[case::d1(false, "somethingElse://authtoken@default?from=0611223344")]
fn testSupports(factory: ClickatellTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://authtoken@default?from=FROM", None)]
#[case::d1("somethingElse://authtoken@default", None)]
fn testUnsupportedSchemeException(
    factory: ClickatellTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_auth_token("clickatell://host?from=FROM", None)]
fn testIncompleteDsnException(
    factory: ClickatellTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
