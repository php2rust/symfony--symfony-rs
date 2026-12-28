//! Upstream: symfony/bluesky-notifier Tests/BlueskyTransportFactoryTest.php

use php2rs_rustfony_bluesky_notifier::BlueskyTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> BlueskyTransportFactory {
    BlueskyTransportFactory::default()
}

#[rstest]
#[case::d0("bluesky://bsky.social", "bluesky://user:pass@bsky.social")]
fn testCreate(factory: BlueskyTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "bluesky://foo:bar@bsky.social")]
#[case::d1(false, "somethingElse://foo:bar@bsky.social")]
fn testSupports(factory: BlueskyTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://foo:bar@default", None)]
fn testUnsupportedSchemeException(
    factory: BlueskyTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_user_and_password_token("bluesky://host", None)]
#[case::missing_password_token("bluesky://user@host", None)]
fn testIncompleteDsnException(
    factory: BlueskyTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
