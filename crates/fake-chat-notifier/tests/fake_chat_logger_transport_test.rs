//! Upstream: symfony/fake-chat-notifier Tests/FakeChatLoggerTransportTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_fake_chat_notifier::FakeChatLoggerTransport;
use psr_log::{LogLevel, LoggerInterface, NullLogger};
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::mock_client;
use symfony_notifier::test::messages::{chat, chat_with, dummy, options, sms};
use symfony_notifier::test::{TestOptions, transport_test_case as test_case};
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

use crate::test_logger::TestLogger;

fn create_transport_with(
    client: Option<SharedHttpClient>,
    logger: Option<Arc<dyn LoggerInterface>>,
) -> FakeChatLoggerTransport {
    FakeChatLoggerTransport::new(
        logger.unwrap_or_else(|| Arc::new(NullLogger)),
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

fn create_transport(client: Option<SharedHttpClient>) -> FakeChatLoggerTransport {
    create_transport_with(client, None)
}

#[rstest]
#[case::d0("fakechat+logger://default", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: FakeChatLoggerTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
fn testSupportedMessages(
    #[case] message: SharedMessage,
    #[case] transport: FakeChatLoggerTransport,
) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(
    #[case] message: SharedMessage,
    #[case] transport: FakeChatLoggerTransport,
) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: FakeChatLoggerTransport,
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

#[test]
fn testSendWithDefaultTransport() {
    let message1 = chat_with(
        "Hello subject1!",
        options(TestOptions::new(PhpArray::from_iter([(
            "recipient_id",
            Value::from("Oskar"),
        )]))),
    );
    let message2 = chat("Hello subject2!");

    let logger = Arc::new(TestLogger::default());

    let transport = create_transport_with(None, Some(logger.clone()));

    transport.send(&message1).unwrap();
    transport.send(&message2).unwrap();

    let logs = logger.logs.lock().unwrap();
    assert!(!logs.is_empty());

    let first = &logs[0];
    assert_eq!(
        "New Chat message for recipient: Oskar: Hello subject1!",
        first.message
    );
    assert_eq!(LogLevel::Info, first.level);

    let second = &logs[1];
    assert_eq!(
        "New Chat message without specified recipient!: Hello subject2!",
        second.message
    );
}
