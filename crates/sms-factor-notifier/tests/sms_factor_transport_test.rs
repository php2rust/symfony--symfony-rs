//! Upstream: symfony/sms-factor-notifier Tests/SmsFactorTransportTest.php

use php2rs_rustfony_sms_factor_notifier::{SmsFactorPushType, SmsFactorTransport};
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::mock_client;
use symfony_notifier::test::messages::{chat, dummy, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{ConfigurableTransport, SharedHttpClient};

fn create_transport(client: Option<SharedHttpClient>) -> SmsFactorTransport {
    {
        let transport = SmsFactorTransport::new(
            "TOKEN",
            Some("MY_COMPANY"),
            Some(SmsFactorPushType::Alert),
            Some(client.unwrap_or_else(mock_client)),
            None,
        )
        .unwrap();
        transport.set_host(Some("host.test"));
        transport
    }
}

#[rstest]
#[case::d0(
    "sms-factor://host.test?sender=MY_COMPANY&push_type=alert",
    create_transport(None)
)]
fn testToString(#[case] expected: &str, #[case] transport: SmsFactorTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("+33611223344", "Hello World!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: SmsFactorTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello World!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: SmsFactorTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello World!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: SmsFactorTransport,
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
