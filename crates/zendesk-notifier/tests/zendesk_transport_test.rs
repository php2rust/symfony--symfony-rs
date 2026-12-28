//! Upstream: symfony/zendesk-notifier Tests/ZendeskTransportTest.php

use php2rs_rustfony_zendesk_notifier::{ZendeskOptions, ZendeskTransport};
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::mock_client;
use symfony_notifier::test::messages::{chat, chat_with, options, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{ConfigurableTransport, SharedHttpClient};

fn create_transport(client: Option<SharedHttpClient>) -> ZendeskTransport {
    let transport = ZendeskTransport::new(
        "testEmail",
        "testToken",
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap();
    transport.set_host(Some("test.zendesk.com"));
    transport
}

#[rstest]
#[case::d0("zendesk://test.zendesk.com", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: ZendeskTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(
    chat_with("Hello!", options(ZendeskOptions::new(Some("urgent")))),
    create_transport(None)
)]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: ZendeskTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: ZendeskTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: ZendeskTransport,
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
