//! Upstream: symfony/vonage-notifier Tests/VonageTransportFactoryTest.php

use php2rs_rustfony_vonage_notifier::VonageTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> VonageTransportFactory {
    VonageTransportFactory::default()
}

#[rstest]
#[case::d0(
    "vonage://host.test?from=0611223344",
    "vonage://apiKey:apiSecret@host.test?from=0611223344"
)]
fn testCreate(factory: VonageTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "vonage://apiKey:apiSecret@default?from=0611223344")]
#[case::d1(false, "somethingElse://apiKey:apiSecret@default?from=0611223344")]
fn testSupports(factory: VonageTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://apiKey:apiSecret@default?from=0611223344", None)]
#[case::d1("somethingElse://apiKey:apiSecret@default", None)]
fn testUnsupportedSchemeException(
    factory: VonageTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::d0("vonage://:apiSecret@default?from=0611223344", None)]
#[case::d1("vonage://apiKey:@default?from=0611223344", None)]
fn testIncompleteDsnException(
    factory: VonageTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_option_from("vonage://apiKey:apiSecret@default", None)]
fn testMissingRequiredOptionException(
    factory: VonageTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}
