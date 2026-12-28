//! Upstream: symfony/yunpian-notifier Tests/YunpianTransportTest.php

use php2rs_rustfony_yunpian_notifier::YunpianTransport;
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::mock_client;
use symfony_notifier::test::messages::{chat, dummy, sms, sms_with};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> YunpianTransport {
    YunpianTransport::new("api_key", Some(client.unwrap_or_else(mock_client)), None).unwrap()
}

#[rstest]
#[case::d0("yunpian://sms.yunpian.com", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: YunpianTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("+0611223344", "Hello!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: YunpianTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: YunpianTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: YunpianTransport,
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
fn testSmsMessageWithFrom() {
    let transport = create_transport(None);

    let error = transport
        .send(&sms_with("0600000000", "test", "foo", None))
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException"));
    assert!(error.message().contains("The \"Symfony\\Component\\Notifier\\Bridge\\Yunpian\\YunpianTransport\" transport does not support \"from\" in \"Symfony\\Component\\Notifier\\Message\\SmsMessage\"."));
}
