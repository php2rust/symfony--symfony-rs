//! Upstream: symfony/termii-notifier Tests/TermiiTransportFactoryTest.php

use php2rs_rustfony_termii_notifier::TermiiTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> TermiiTransportFactory {
    TermiiTransportFactory::default()
}

#[rstest]
#[case::d0(
    "termii://host.test?from=0611223344&channel=generic",
    "termii://apiKey@host.test?from=0611223344&channel=generic"
)]
fn testCreate(factory: TermiiTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "termii://apiKey@default?from=0611223344&channel=generic")]
#[case::d1(
    false,
    "somethingElse://apiKey@default?from=0611223344&channel=generic"
)]
fn testSupports(factory: TermiiTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://apiKey@default?from=0611223344&channel=generic", None)]
#[case::d1("somethingElse://apiKey@default", None)]
fn testUnsupportedSchemeException(
    factory: TermiiTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_auth_id("termii://@default?from=FROM", None)]
fn testIncompleteDsnException(
    factory: TermiiTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_option_from("termii://apiKey@default?channel=generic", None)]
#[case::missing_option_channel("termii://apiKey@default?from=0611223344", None)]
fn testMissingRequiredOptionException(
    factory: TermiiTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}
