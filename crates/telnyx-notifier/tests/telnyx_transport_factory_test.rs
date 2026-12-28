//! Upstream: symfony/telnyx-notifier Tests/TelnyxTransportFactoryTest.php

use php2rs_rustfony_telnyx_notifier::TelnyxTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> TelnyxTransportFactory {
    TelnyxTransportFactory::default()
}

#[rstest]
#[case::d0(
    "telnyx://host.test?from=+0611223344",
    "telnyx://api_key@host.test?from=%2B0611223344"
)]
#[case::d1(
    "telnyx://host.test?from=+0611223344&messaging_profile_id=messaging_profile_id",
    "telnyx://api_key@host.test?from=%2B0611223344&messaging_profile_id=messaging_profile_id"
)]
fn testCreate(factory: TelnyxTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "telnyx://api_key@default?from=%2B0611223344")]
#[case::d1(false, "somethingElse://api_key@default?from=0611223344")]
fn testSupports(factory: TelnyxTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://api_key@default?from=+0611223344", None)]
#[case::d1("somethingElse://api_key@default", None)]
fn testUnsupportedSchemeException(
    factory: TelnyxTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::d0("telnyx://default?from=%2B0611223344", None)]
fn testIncompleteDsnException(
    factory: TelnyxTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_option_from("telnyx://api_key@default", None)]
fn testMissingRequiredOptionException(
    factory: TelnyxTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}
