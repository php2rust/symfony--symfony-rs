//! Upstream: symfony/twitter-notifier Tests/TwitterTransportFactoryTest.php

use php2rs_rustfony_twitter_notifier::TwitterTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> TwitterTransportFactory {
    TwitterTransportFactory::default()
}

#[rstest]
#[case::d0("twitter://host.test", "twitter://A:B:C:D@host.test")]
fn testCreate(factory: TwitterTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "twitter://default")]
#[case::d1(false, "somethingElse://default")]
fn testSupports(factory: TwitterTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://default", None)]
fn testUnsupportedSchemeException(
    factory: TwitterTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::d0(
    "twitter://A:B@default",
    Some("Invalid \"twitter://default\" notifier DSN: Access Token is missing")
)]
fn testIncompleteDsnException(
    factory: TwitterTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
