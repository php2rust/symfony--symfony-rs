//! Upstream: symfony/sevenio-notifier Tests/SevenIoTransportTest.php

use php2rs_rustfony_sevenio_notifier::SevenIoTransport;
use rstest::rstest;
use symfony_notifier::message::{SentMessage, SharedMessage};
use symfony_notifier::test::http::{mock_client, mock_response, responses_client};
use symfony_notifier::test::messages::{chat, dummy, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> SevenIoTransport {
    create_transport_from(client, None)
}

fn create_transport_from(client: Option<SharedHttpClient>, from: Option<&str>) -> SevenIoTransport {
    SevenIoTransport::new(
        "apiKey",
        from,
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

fn send_with_reply(body: &str) -> symfony_notifier::Result<Option<SentMessage>> {
    let client = responses_client(vec![mock_response(body, 200)]);
    create_transport(Some(client)).send(&sms("0611223344", "Hello!"))
}

#[rstest]
#[case::d0("sevenio://gateway.seven.io", create_transport(None))]
#[case::d1(
    "sevenio://gateway.seven.io?from=TEST",
    create_transport_from(None, Some("TEST"))
)]
fn testToString(#[case] expected: &str, #[case] transport: SevenIoTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: SevenIoTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: SevenIoTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: SevenIoTransport,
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
fn testSendWithSuccessCodeReturnedAsString() {
    let sent_message = send_with_reply(r#"{"success":"100","messages":[{"id":"1234567890"}]}"#)
        .unwrap()
        .unwrap();

    assert_eq!(Some("1234567890".to_owned()), sent_message.get_message_id());
}

#[test]
fn testSendWithErrorCodeThrows() {
    let error = send_with_reply(r#"{"success":"900"}"#).unwrap_err();

    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"));
    assert!(error.message().contains("Unable to send the SMS: \"900\"."));
}

#[test]
fn testSendWithNoRecipientAcceptedThrows() {
    let error = send_with_reply(
        r#"{"success":"101","messages":[{"id":null,"recipient":"4917612345678","success":false,"error":"101","error_text":"failed"}]}"#,
    )
    .unwrap_err();

    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"));
    assert!(error.message().contains("Unable to send the SMS: \"101\"."));
}

#[test]
fn testSendWithSomeRecipientsAccepted() {
    let client = responses_client(vec![mock_response(
        r#"{"success":"101","messages":[{"id":null,"recipient":"4917612345678","success":false,"error":"101","error_text":"failed"},{"id":"1234567890","recipient":"4917687654321","success":true,"error":null,"error_text":null}]}"#,
        200,
    )]);
    let sent_message = create_transport(Some(client))
        .send(&sms("4917612345678,4917687654321", "Hello!"))
        .unwrap()
        .unwrap();

    assert_eq!(Some("1234567890".to_owned()), sent_message.get_message_id());
}
