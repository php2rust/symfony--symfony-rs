//! Upstream: symfony/free-mobile-notifier Tests/FreeMobileTransportFactoryTest.php

use php2rs_rustfony_free_mobile_notifier::FreeMobileTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> FreeMobileTransportFactory {
    FreeMobileTransportFactory::default()
}

#[rstest]
#[case::d0(
    "freemobile://host.test?phone=0611223344",
    "freemobile://login:pass@host.test?phone=0611223344"
)]
fn testCreate(factory: FreeMobileTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "freemobile://login:pass@default?phone=0611223344")]
#[case::d1(false, "somethingElse://login:pass@default?phone=0611223344")]
fn testSupports(factory: FreeMobileTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://login:pass@default?phone=0611223344", None)]
#[case::d1("somethingElse://login:pass@default", None)]
fn testUnsupportedSchemeException(
    factory: FreeMobileTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::d0("freemobile://login@default?phone=0611223344", None)]
#[case::d1("freemobile://:pass@default?phone=0611223344", None)]
fn testIncompleteDsnException(
    factory: FreeMobileTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_option_phone("freemobile://login:pass@default", None)]
fn testMissingRequiredOptionException(
    factory: FreeMobileTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}
