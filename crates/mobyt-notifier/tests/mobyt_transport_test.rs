//! Upstream: symfony/mobyt-notifier Tests/MobytTransportTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_mobyt_notifier::{MobytOptions, MobytTransport};
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{mock_client, mock_response, recording_client};
use symfony_notifier::test::messages::{chat, dummy, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{ConfigurableTransport, SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>, message_type: &str) -> MobytTransport {
    let transport = MobytTransport::new(
        "accountSid",
        "authToken",
        "from",
        Some(message_type),
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap();
    transport.set_host(Some("host.test"));
    transport
}

#[rstest]
#[case::d0(
    "mobyt://host.test?from=from&type_quality=LL",
    create_transport(None, MobytOptions::MESSAGE_TYPE_QUALITY_LOW)
)]
#[case::d1(
    "mobyt://host.test?from=from&type_quality=N",
    create_transport(None, MobytOptions::MESSAGE_TYPE_QUALITY_HIGH)
)]
fn testToString(#[case] expected: &str, #[case] transport: MobytTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(
    sms("0611223344", "Hello!"),
    create_transport(None, MobytOptions::MESSAGE_TYPE_QUALITY_LOW)
)]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: MobytTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(
    chat("Hello!"),
    create_transport(None, MobytOptions::MESSAGE_TYPE_QUALITY_LOW)
)]
#[case::d1(
    dummy(),
    create_transport(None, MobytOptions::MESSAGE_TYPE_QUALITY_LOW)
)]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: MobytTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(
    chat("Hello!"),
    create_transport(None, MobytOptions::MESSAGE_TYPE_QUALITY_LOW)
)]
#[case::d1(
    dummy(),
    create_transport(None, MobytOptions::MESSAGE_TYPE_QUALITY_LOW)
)]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: MobytTransport,
) {
    test_case::unsupported_messages_throw(&message, &transport);
}

#[test]
fn testCanSetCustomHost() {
    test_case::can_set_custom_host(&create_transport(
        None,
        MobytOptions::MESSAGE_TYPE_QUALITY_LOW,
    ));
}

#[test]
fn testCanSetCustomPort() {
    test_case::can_set_custom_port(&create_transport(
        None,
        MobytOptions::MESSAGE_TYPE_QUALITY_LOW,
    ));
}

#[test]
fn testCanSetCustomHostAndPort() {
    test_case::can_set_custom_host_and_port(&create_transport(
        None,
        MobytOptions::MESSAGE_TYPE_QUALITY_LOW,
    ));
}

#[test]
fn testSendMessageEqualToZero() {
    let (client, requests) = recording_client(|_, _, _| mock_response(r#"{"order_id":"1"}"#, 201));

    create_transport(Some(client), MobytOptions::MESSAGE_TYPE_QUALITY_LOW)
        .send(&sms("+33612345678", "0"))
        .unwrap();

    assert!(Value::from("0").identical(&requests.json("message")));
}
