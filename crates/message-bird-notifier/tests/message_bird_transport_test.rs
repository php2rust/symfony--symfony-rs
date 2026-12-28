//! Upstream: symfony/message-bird-notifier Tests/MessageBirdTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_message_bird_notifier::{MessageBirdOptions, MessageBirdTransport};
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::mock_client;
use symfony_notifier::test::messages::{chat, dummy, options, sms, sms_with};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::SharedHttpClient;

fn create_transport(client: Option<SharedHttpClient>) -> MessageBirdTransport {
    MessageBirdTransport::new(
        "token",
        "from",
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

#[rstest]
#[case::d0("messagebird://rest.messagebird.com?from=from", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: MessageBirdTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(sms_with("0611223344", "Hello!", "from", Some(options(MessageBirdOptions::new(PhpArray::from_iter([("from", Value::from("foo"))]))))), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: MessageBirdTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(
    #[case] message: SharedMessage,
    #[case] transport: MessageBirdTransport,
) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: MessageBirdTransport,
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
