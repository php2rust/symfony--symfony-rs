//! Upstream: symfony/engagespot-notifier Tests/EngagespotTransportFactoryTest.php

use php2rs_rustfony_engagespot_notifier::EngagespotTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> EngagespotTransportFactory {
    EngagespotTransportFactory::default()
}

#[rstest]
#[case::d0(
    "engagespot://api.engagespot.co/2/campaigns?campaign_name=TEST",
    "engagespot://apiKey@default?campaign_name=TEST"
)]
fn testCreate(factory: EngagespotTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "engagespot://apiKey@default")]
#[case::d1(false, "somethingElse://username:password@default")]
fn testSupports(factory: EngagespotTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://username:password@default", None)]
fn testUnsupportedSchemeException(
    factory: EngagespotTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::d0("engagespot://default", None)]
fn testIncompleteDsnException(
    factory: EngagespotTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
