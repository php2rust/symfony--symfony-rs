//! Upstream: symfony/message-media-notifier Tests/MessageMediaTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_message_media_notifier::{MessageMediaOptions, MessageMediaTransport};
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    get, mock_client, mock_response, recording_client, responses_client,
};
use symfony_notifier::test::messages::{chat, dummy, options, sms, sms_with};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>, from: Option<&str>) -> MessageMediaTransport {
    MessageMediaTransport::new(
        "apiKey",
        "apiSecret",
        from,
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

#[rstest]
#[case::d0("messagemedia://api.messagemedia.com", create_transport(None, None))]
#[case::d1(
    "messagemedia://api.messagemedia.com?from=TEST",
    create_transport(None, Some("TEST"))
)]
fn testToString(#[case] expected: &str, #[case] transport: MessageMediaTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("0491570156", "Hello!"), create_transport(None, None))]
#[case::d1(sms_with("0491570156", "Hello!", "from", Some(options(MessageMediaOptions::new(PhpArray::from_iter([("from", Value::from("foo"))]))))), create_transport(None, None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: MessageMediaTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None, None))]
#[case::d1(dummy(), create_transport(None, None))]
fn testUnsupportedMessages(
    #[case] message: SharedMessage,
    #[case] transport: MessageMediaTransport,
) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None, None))]
#[case::d1(dummy(), create_transport(None, None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: MessageMediaTransport,
) {
    test_case::unsupported_messages_throw(&message, &transport);
}

#[test]
fn testCanSetCustomHost() {
    test_case::can_set_custom_host(&create_transport(None, None));
}

#[test]
fn testCanSetCustomPort() {
    test_case::can_set_custom_port(&create_transport(None, None));
}

#[test]
fn testCanSetCustomHostAndPort() {
    test_case::can_set_custom_host_and_port(&create_transport(None, None));
}

#[rstest]
#[case::d0(503, "", "Unable to send the SMS: \"Unknown reason\".")]
#[case::d1(
    500,
    r#"{"details": ["Something went wrong."]}"#,
    "Unable to send the SMS: \"Something went wrong.\"."
)]
#[case::d2(
    403,
    r#"{"message": "Forbidden."}"#,
    "Unable to send the SMS: \"Forbidden."
)]
#[case::d3(
    401,
    r#"{"Unauthenticated"}"#,
    "Unable to send the SMS: \"Unknown reason\"."
)]
fn testExceptionIsThrownWhenHttpSendFailed(
    #[case] status_code: i64,
    #[case] content: &str,
    #[case] expected_exception_message: &str,
) {
    let client = responses_client(vec![mock_response(content, status_code)]);
    let transport =
        MessageMediaTransport::new("apiKey", "apiSecret", None, Some(client), None).unwrap();

    let error = transport.send(&sms("+61491570156", "Hello!")).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"));
    assert!(error.message().contains(expected_exception_message));
}

#[test]
fn testSendPreservesZeroContentAndDisabledDeliveryReport() {
    let (client, requests) =
        recording_client(|_, _, _| mock_response(r#"{"messages":[{"message_id":"123"}]}"#, 202));

    create_transport(Some(client), None)
        .send(&sms_with(
            "+61491570156",
            "0",
            "",
            Some(options(
                MessageMediaOptions::default().delivery_report(false),
            )),
        ))
        .unwrap();

    let messages = requests.json("messages");
    let message = get(&messages, 0);
    assert!(Value::from("0").identical(get(message, "content")));
    assert!(Value::Bool(false).identical(get(message, "delivery_report")));
}
