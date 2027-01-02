//! Upstream: symfony/redlink-notifier Tests/RedlinkTransportTest.php

use php2rs_rustfony_redlink_notifier::{RedlinkOptions, RedlinkTransport};
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    assert_transport_exception, mock_client, mock_response, responses_client,
};
use symfony_notifier::test::messages::{chat, dummy, options, push, sms, sms_with};
use symfony_notifier::test::{TestOptions, transport_test_case as test_case};
use symfony_notifier::transport::{ConfigurableTransport, SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> RedlinkTransport {
    let transport = RedlinkTransport::new(
        "testApiToken",
        "testAppToken",
        Some("TEST"),
        Some("v2.1"),
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap();
    transport.set_host(Some("api.redlink.pl"));
    transport
}

#[rstest]
#[case::d0(
    "redlink://api.redlink.pl?from=TEST&version=v2.1",
    create_transport(None)
)]
fn testToString(#[case] expected: &str, #[case] transport: RedlinkTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("+48123123123", "Summary"), create_transport(None))]
#[case::d1(sms_with("+48123123123", "Summary", "", None), create_transport(None))]
#[case::d2(
    sms_with("+48123123123", "Summary", "customSender", None),
    create_transport(None)
)]
#[case::d3(sms_with("+48123123123", "Summary", "", Some(options(RedlinkOptions::default().external_id("aaa-aaa-aaa")))), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: RedlinkTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(push("Hi!", "Hello!", None), create_transport(None))]
#[case::d1(chat("Hello!"), create_transport(None))]
#[case::d2(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: RedlinkTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(push("Hi!", "Hello!", None), create_transport(None))]
#[case::d1(chat("Hello!"), create_transport(None))]
#[case::d2(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: RedlinkTransport,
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
fn testMessageWithForeignOptionsIsNotSupported() {
    let message = sms_with(
        "+48123123123",
        "Summary",
        "",
        Some(options(TestOptions::default())),
    );

    assert!(!create_transport(None).supports(&*message));
}

#[test]
fn testSendPreservesPercentSignsInProviderErrors() {
    let client = responses_client(vec![mock_response(
        r#"{"errors":[{"message":"Quota used: 100%"}]}"#,
        429,
    )]);

    assert_transport_exception(
        "Quota used: 100%",
        &create_transport(Some(client)),
        &sms("0611223344", "Hello!"),
    );
}
