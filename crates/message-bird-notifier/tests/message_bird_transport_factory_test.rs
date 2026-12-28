//! Upstream: symfony/message-bird-notifier Tests/MessageBirdTransportFactoryTest.php

use php2rs_rustfony_message_bird_notifier::MessageBirdTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> MessageBirdTransportFactory {
    MessageBirdTransportFactory::default()
}

#[rstest]
#[case::d0(
    "messagebird://host.test?from=0611223344",
    "messagebird://token@host.test?from=0611223344"
)]
fn testCreate(factory: MessageBirdTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "messagebird://token@default?from=0611223344")]
#[case::d1(false, "somethingElse://token@default?from=0611223344")]
fn testSupports(factory: MessageBirdTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://token@default?from=0611223344", None)]
#[case::d1("somethingElse://token@default", None)]
fn testUnsupportedSchemeException(
    factory: MessageBirdTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::d0("messagebird://default?from=0611223344", None)]
fn testIncompleteDsnException(
    factory: MessageBirdTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_option_from("messagebird://token@default", None)]
fn testMissingRequiredOptionException(
    factory: MessageBirdTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}
