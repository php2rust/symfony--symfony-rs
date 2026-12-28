//! Upstream: symfony/expo-notifier Tests/ExpoTransportTest.php

use php2rs_rustfony_expo_notifier::ExpoTransport;
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::mock_client;
use symfony_notifier::test::messages::{dummy, push, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::SharedHttpClient;

fn create_transport(client: Option<SharedHttpClient>) -> ExpoTransport {
    ExpoTransport::new(
        Some("token"),
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

#[rstest]
#[case::d0("expo://exp.host/--/api/v2/push/send", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: ExpoTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(push("Hello!", "Symfony Notifier", None), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: ExpoTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0670802161", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: ExpoTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0670802161", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: ExpoTransport,
) {
    test_case::unsupported_messages_throw(&message, &transport);
}

#[test]
fn testCanSetCustomHost() {
    test_case::can_set_custom_host(&create_transport(None));
}

#[test]
fn testCanSetCustomPort() {
    test_case::can_set_custom_port(&create_transport(None));
}

#[test]
fn testCanSetCustomHostAndPort() {
    test_case::can_set_custom_host_and_port(&create_transport(None));
}
