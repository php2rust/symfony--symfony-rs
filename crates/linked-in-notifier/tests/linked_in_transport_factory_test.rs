//! Upstream: symfony/linked-in-notifier Tests/LinkedInTransportFactoryTest.php

use rstest::{fixture, rstest};
use symfony_linked_in_notifier::LinkedInTransportFactory;
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> LinkedInTransportFactory {
    LinkedInTransportFactory::default()
}

#[rstest]
#[case::d0("linkedin://host.test", "linkedin://accessToken:UserId@host.test")]
fn testCreate(factory: LinkedInTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "linkedin://host")]
#[case::d1(false, "somethingElse://host")]
fn testSupports(factory: LinkedInTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://accessToken:UserId@default", None)]
fn testUnsupportedSchemeException(
    factory: LinkedInTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_account_or_user_id("linkedin://AccessTokenOrUserId@default", None)]
fn testIncompleteDsnException(
    factory: LinkedInTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
