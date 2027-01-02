//! Upstream: symfony/vonage-notifier Tests/VonageTransportTest.php

use std::sync::Arc;

use php2rs_rustfony_vonage_notifier::VonageTransport;
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    mock_client, mock_response, responses_client, unbuffered_client,
};
use symfony_notifier::test::messages::{chat, dummy, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{SharedHttpClient, TransportInterface, failover_transport};

fn create_transport(client: Option<SharedHttpClient>) -> VonageTransport {
    VonageTransport::new(
        "apiKey",
        "apiSecret",
        "sender",
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

#[rstest]
#[case::d0("vonage://rest.nexmo.com?from=sender", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: VonageTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: VonageTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: VonageTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: VonageTransport,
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
fn testHttpErrorWithoutMessagesTriggersFailover() {
    let primary = responses_client(vec![mock_response(
        r#"{"title":"Service unavailable"}"#,
        503,
    )]);
    let fallback = responses_client(vec![mock_response(
        r#"{"messages":[{"status":"0","message-id":"fallback"}]}"#,
        200,
    )]);
    let transport = failover_transport(
        vec![
            Arc::new(create_transport(Some(primary))),
            Arc::new(create_transport(Some(fallback))),
        ],
        None,
    )
    .unwrap();

    let sent = transport
        .send(&sms("0611223344", "Hello"))
        .unwrap()
        .unwrap();
    assert_eq!(Some("fallback".to_owned()), sent.get_message_id());
}

#[test]
fn testAcceptedSmsWithAnUnbufferedResponse() {
    let client = unbuffered_client(mock_response(
        r#"{"messages":[{"status":"0","message-id":"123"}]}"#,
        200,
    ));

    let sent = create_transport(Some(client))
        .send(&sms("0611223344", "Hello"))
        .unwrap()
        .unwrap();

    assert_eq!(Some("123".to_owned()), sent.get_message_id());
}
