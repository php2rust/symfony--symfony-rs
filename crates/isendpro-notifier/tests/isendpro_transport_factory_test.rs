//! Upstream: symfony/isendpro-notifier Tests/IsendproTransportFactoryTest.php

use php2rs_rustfony_isendpro_notifier::IsendproTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> IsendproTransportFactory {
    IsendproTransportFactory::default()
}

#[rstest]
#[case::d0(
    "isendpro://host.test?no_stop=0&sandbox=0",
    "isendpro://account_key_id@host.test"
)]
#[case::d1(
    "isendpro://host.test?from=FROM&no_stop=0&sandbox=0",
    "isendpro://account_key_id@host.test?from=FROM"
)]
#[case::d2(
    "isendpro://host.test?from=FROM&no_stop=0&sandbox=0",
    "isendpro://account_key_id@host.test?from=FROM&no_stop=0&sandbox=0"
)]
#[case::d3(
    "isendpro://host.test?from=FROM&no_stop=0&sandbox=0",
    "isendpro://account_key_id@host.test?from=FROM&no_stop=false&sandbox=0"
)]
#[case::d4(
    "isendpro://host.test?from=FROM&no_stop=1&sandbox=0",
    "isendpro://account_key_id@host.test?from=FROM&no_stop=1&sandbox=0"
)]
#[case::d5(
    "isendpro://host.test?from=FROM&no_stop=1&sandbox=1",
    "isendpro://account_key_id@host.test?from=FROM&no_stop=1&sandbox=true"
)]
fn testCreate(factory: IsendproTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "isendpro://account_key_id@host?from=FROM")]
#[case::d1(false, "somethingElse://account_key_id@default")]
fn testSupports(factory: IsendproTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://account_key_id@default", None)]
fn testUnsupportedSchemeException(
    factory: IsendproTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_credentials("isendpro://host?from=FROM", None)]
fn testIncompleteDsnException(
    factory: IsendproTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
