//! Upstream: symfony/sinch-notifier Tests/SinchTransportFactoryTest.php

use php2rs_rustfony_sinch_notifier::SinchTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> SinchTransportFactory {
    SinchTransportFactory::default()
}

#[rstest]
#[case::d0(
    "sinch://host.test?from=0611223344",
    "sinch://accountSid:authToken@host.test?from=0611223344"
)]
fn testCreate(factory: SinchTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "sinch://accountSid:authToken@default?from=0611223344")]
#[case::d1(false, "somethingElse://accountSid:authToken@default?from=0611223344")]
fn testSupports(factory: SinchTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://accountSid:authToken@default?from=0611223344", None)]
#[case::d1("somethingElse://accountSid:authToken@default", None)]
fn testUnsupportedSchemeException(
    factory: SinchTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::d0("sinch://accountSid@default?from=0611223344", None)]
#[case::d1("sinch://:authToken@default?from=0611223344", None)]
fn testIncompleteDsnException(
    factory: SinchTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_option_from("sinch://accountSid:authToken@default", None)]
fn testMissingRequiredOptionException(
    factory: SinchTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}
