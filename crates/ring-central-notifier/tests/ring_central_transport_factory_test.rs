//! Upstream: symfony/ring-central-notifier Tests/RingCentralTransportFactoryTest.php

use php2rs_rustfony_ring_central_notifier::RingCentralTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> RingCentralTransportFactory {
    RingCentralTransportFactory::default()
}

#[rstest]
#[case::d0(
    "ringcentral://host.test?from=0611223344",
    "ringcentral://apiToken@host.test?from=0611223344"
)]
fn testCreate(factory: RingCentralTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "ringcentral://apiToken@default?from=0611223344")]
#[case::d1(false, "somethingElse://apiToken@default?from=0611223344")]
fn testSupports(factory: RingCentralTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://apiToken@default?from=0611223344", None)]
#[case::d1("somethingElse://apiToken@default", None)]
fn testUnsupportedSchemeException(
    factory: RingCentralTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_auth_token("ringcentral://@default?from=FROM", None)]
fn testIncompleteDsnException(
    factory: RingCentralTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_option_from("ringcentral://apiToken@default", None)]
fn testMissingRequiredOptionException(
    factory: RingCentralTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}
