//! Upstream: symfony/infobip-notifier Tests/InfobipTransportFactoryTest.php

use php2rs_rustfony_infobip_notifier::InfobipTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> InfobipTransportFactory {
    InfobipTransportFactory::default()
}

#[rstest]
#[case::d0(
    "infobip://host.test?from=0611223344",
    "infobip://authtoken@host.test?from=0611223344"
)]
fn testCreate(factory: InfobipTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "infobip://authtoken@default?from=0611223344")]
#[case::d1(false, "somethingElse://authtoken@default?from=0611223344")]
fn testSupports(factory: InfobipTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://authtoken@default?from=FROM", None)]
#[case::d1("somethingElse://authtoken@default", None)]
fn testUnsupportedSchemeException(
    factory: InfobipTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::d0("infobip://default?from=0611223344", None)]
fn testIncompleteDsnException(
    factory: InfobipTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_option_from("infobip://authtoken@default", None)]
fn testMissingRequiredOptionException(
    factory: InfobipTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}
