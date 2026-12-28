//! Upstream: symfony/slack-notifier Tests/SlackTransportFactoryTest.php

use php2rs_rustfony_slack_notifier::SlackTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> SlackTransportFactory {
    SlackTransportFactory::default()
}

#[rstest]
#[case::d0("slack://host.test", "slack://xoxb-TestToken@host.test")]
#[case::with_path(
    "slack://host.test?channel=testChannel",
    "slack://xoxb-TestToken@host.test/?channel=testChannel"
)]
#[case::without_path(
    "slack://host.test?channel=testChannel",
    "slack://xoxb-TestToken@host.test?channel=testChannel"
)]
fn testCreate(factory: SlackTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "slack://xoxb-TestToken@host?channel=testChannel")]
#[case::d1(false, "somethingElse://xoxb-TestToken@host?channel=testChannel")]
fn testSupports(factory: SlackTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://xoxb-TestToken@host?channel=testChannel", None)]
fn testUnsupportedSchemeException(
    factory: SlackTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_token("slack://host.test?channel=testChannel", None)]
fn testIncompleteDsnException(
    factory: SlackTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
