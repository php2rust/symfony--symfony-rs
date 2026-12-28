//! Upstream: symfony/fake-sms-notifier Tests/FakeSmsLoggerTransportTest.php

use std::sync::Arc;

use php2rs_rustfony_fake_sms_notifier::FakeSmsLoggerTransport;
use psr_log::{LogLevel, LoggerInterface, NullLogger};
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::mock_client;
use symfony_notifier::test::messages::{chat, dummy, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

use crate::test_logger::TestLogger;

fn create_transport_with(
    client: Option<SharedHttpClient>,
    logger: Option<Arc<dyn LoggerInterface>>,
) -> FakeSmsLoggerTransport {
    FakeSmsLoggerTransport::new(
        logger.unwrap_or_else(|| Arc::new(NullLogger)),
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

fn create_transport(client: Option<SharedHttpClient>) -> FakeSmsLoggerTransport {
    create_transport_with(client, None)
}

#[rstest]
#[case::d0("fakesms+logger://default", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: FakeSmsLoggerTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(sms("+33611223344", "Hello!"), create_transport(None))]
fn testSupportedMessages(
    #[case] message: SharedMessage,
    #[case] transport: FakeSmsLoggerTransport,
) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(
    #[case] message: SharedMessage,
    #[case] transport: FakeSmsLoggerTransport,
) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: FakeSmsLoggerTransport,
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
    let message = sms("0611223344", "Hello!");

    let logger = Arc::new(TestLogger::default());

    let transport = create_transport_with(None, Some(logger.clone()));

    transport.send(&message).unwrap();

    let logs = logger.logs.lock().unwrap();
    assert!(!logs.is_empty());

    let log = &logs[0];
    assert_eq!("New SMS on phone number: 0611223344", log.message);
    assert_eq!(LogLevel::Info, log.level);
}
