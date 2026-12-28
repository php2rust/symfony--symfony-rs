//! Upstream: symfony/discord-notifier Tests/DiscordTransportFactoryTest.php

use php2rs_rustfony_discord_notifier::DiscordTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> DiscordTransportFactory {
    DiscordTransportFactory::default()
}

#[rstest]
#[case::d0(
    "discord://host.test?webhook_id=testWebhookId",
    "discord://token@host.test?webhook_id=testWebhookId"
)]
#[case::d1("discord+bot://host.test", "discord+bot://token@host.test")]
fn testCreate(factory: DiscordTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "discord://host?webhook_id=testWebhookId")]
#[case::d1(true, "discord+bot://token@host")]
#[case::d2(false, "somethingElse://host?webhook_id=testWebhookId")]
fn testSupports(factory: DiscordTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://token@host?webhook_id=testWebhookId", None)]
#[case::d1("somethingElse://token@host", None)]
fn testUnsupportedSchemeException(
    factory: DiscordTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_token("discord://host.test?webhook_id=testWebhookId", None)]
#[case::missing_bot_token(
    "discord+bot://host.test",
    Some("Invalid \"discord+bot://host.test\" notifier DSN: User is not set.")
)]
fn testIncompleteDsnException(
    factory: DiscordTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_option_webhook_id("discord://token@host", None)]
fn testMissingRequiredOptionException(
    factory: DiscordTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}
