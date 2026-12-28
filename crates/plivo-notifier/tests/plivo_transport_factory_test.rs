//! Upstream: symfony/plivo-notifier Tests/PlivoTransportFactoryTest.php

use php2rs_rustfony_plivo_notifier::PlivoTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> PlivoTransportFactory {
    PlivoTransportFactory::default()
}

#[rstest]
#[case::d0(
    "plivo://host.test?from=0611223344",
    "plivo://authId:authToken@host.test?from=0611223344"
)]
fn testCreate(factory: PlivoTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "plivo://authId:authToken@default?from=0611223344")]
#[case::d1(false, "somethingElse://authId:authToken@default?from=0611223344")]
fn testSupports(factory: PlivoTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://authId:authToken@default?from=0611223344", None)]
#[case::d1("somethingElse://authId:authToken@default", None)]
fn testUnsupportedSchemeException(
    factory: PlivoTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_auth_token("plivo://authId@default?from=FROM", None)]
fn testIncompleteDsnException(
    factory: PlivoTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_option_from("plivo://authId:authToken@default", None)]
fn testMissingRequiredOptionException(
    factory: PlivoTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}
