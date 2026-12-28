//! Upstream: symfony/spot-hit-notifier Tests/SpotHitTransportFactoryTest.php

use php2rs_rustfony_spot_hit_notifier::SpotHitTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> SpotHitTransportFactory {
    SpotHitTransportFactory::default()
}

#[rstest]
#[case::d0("spothit://spot-hit.fr", "spothit://api_token@default")]
#[case::d1(
    "spothit://spot-hit.fr?from=MyCompany",
    "spothit://api_token@default?from=MyCompany"
)]
#[case::d2(
    "spothit://spot-hit.fr?from=MyCompany&smslongnbr=3",
    "spothit://api_token@default?from=MyCompany&smslongnbr=3"
)]
#[case::d3(
    "spothit://spot-hit.fr?from=MyCompany&smslong=1",
    "spothit://api_token@default?from=MyCompany&smslong=1"
)]
#[case::d4(
    "spothit://spot-hit.fr?from=MyCompany&smslong=0",
    "spothit://api_token@default?from=MyCompany&smslong=false"
)]
fn testCreate(factory: SpotHitTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "spothit://api_token@default?from=MyCompany")]
#[case::d1(true, "spothit://api_token@default?from=MyCompany&smslong=1")]
#[case::d2(true, "spothit://api_token@default?from=MyCompany&smslongnbr=1")]
#[case::d3(false, "somethingElse://api_token@default?from=MyCompany")]
fn testSupports(factory: SpotHitTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("foobar://api_token@default?from=MyCompany", None)]
#[case::d1("foobar://api_token@default", None)]
fn testUnsupportedSchemeException(
    factory: SpotHitTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::d0("spothit://default?from=MyCompany", None)]
fn testIncompleteDsnException(
    factory: SpotHitTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
