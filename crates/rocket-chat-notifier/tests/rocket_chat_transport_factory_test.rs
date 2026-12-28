//! Upstream: symfony/rocket-chat-notifier Tests/RocketChatTransportFactoryTest.php

use php2rs_rustfony_rocket_chat_notifier::RocketChatTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> RocketChatTransportFactory {
    RocketChatTransportFactory::default()
}

#[rstest]
#[case::d0(
    "rocketchat://host.test?channel=testChannel",
    "rocketchat://accessToken@host.test?channel=testChannel"
)]
fn testCreate(factory: RocketChatTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "rocketchat://token@host?channel=testChannel")]
#[case::d1(false, "somethingElse://token@host?channel=testChannel")]
fn testSupports(factory: RocketChatTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://token@host?channel=testChannel", None)]
fn testUnsupportedSchemeException(
    factory: RocketChatTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_token("rocketchat://host.test?channel=testChannel", None)]
fn testIncompleteDsnException(
    factory: RocketChatTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
