//! Upstream: symfony/mattermost-notifier Tests/MattermostTransportFactoryTest.php

use php2rs_rustfony_mattermost_notifier::MattermostTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> MattermostTransportFactory {
    MattermostTransportFactory::default()
}

#[rstest]
#[case::d0(
    "mattermost://host.test?channel=testChannel",
    "mattermost://accessToken@host.test?channel=testChannel"
)]
#[case::d1(
    "mattermost://example.com/sub?channel=testChannel",
    "mattermost://accessToken@example.com/sub?channel=testChannel"
)]
#[case::d2(
    "mattermost://example.com/sub?channel=testChannel",
    "mattermost://accessToken@example.com/sub/?channel=testChannel"
)]
#[case::d3(
    "mattermost://example.com/sub/sub-2?channel=testChannel",
    "mattermost://accessToken@example.com/sub/sub-2?channel=testChannel"
)]
fn testCreate(factory: MattermostTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "mattermost://token@host?channel=testChannel")]
#[case::d1(false, "somethingElse://token@host?channel=testChannel")]
fn testSupports(factory: MattermostTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://token@host?channel=testChannel", None)]
#[case::d1("somethingElse://token@host", None)]
fn testUnsupportedSchemeException(
    factory: MattermostTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_token("mattermost://host.test?channel=testChannel", None)]
fn testIncompleteDsnException(
    factory: MattermostTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_option_channel("mattermost://token@host", None)]
fn testMissingRequiredOptionException(
    factory: MattermostTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}
