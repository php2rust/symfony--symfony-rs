//! Upstream: symfony/mastodon-notifier Tests/MastodonTransportFactoryTest.php

use php2rs_rustfony_mastodon_notifier::MastodonTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> MastodonTransportFactory {
    MastodonTransportFactory::default()
}

#[rstest]
#[case::d0("mastodon://host.test", "mastodon://accessToken@host.test")]
#[case::d1("mastodon://example.com", "mastodon://accessToken@example.com")]
#[case::d2("mastodon://example.com", "mastodon://accessToken@example.com")]
#[case::d3("mastodon://example.com", "mastodon://accessToken@example.com")]
fn testCreate(factory: MastodonTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "mastodon://token@host")]
#[case::d1(false, "somethingElse://token@host")]
fn testSupports(factory: MastodonTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://token@host", None)]
fn testUnsupportedSchemeException(
    factory: MastodonTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_token("mastodon://host.test", None)]
fn testIncompleteDsnException(
    factory: MastodonTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
