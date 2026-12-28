//! Upstream: symfony/whats-app-notifier Tests/WhatsAppTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_whats_app_notifier::{WhatsAppOptions, WhatsAppTransport};
use rstest::rstest;
use symfony_notifier::Error;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    Returned, callback_client, get, header_lines, json_body, mock_client, mock_response,
    responses_client, text,
};
use symfony_notifier::test::messages::{chat, chat_with, dummy, options, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> WhatsAppTransport {
    WhatsAppTransport::new(
        "access-token",
        "123456789",
        "v26.0",
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

#[test]
fn testToString() {
    test_case::to_string(
        "whatsapp://graph.facebook.com?phone_number_id=123456789&api_version=v26.0",
        &create_transport(None),
    );
}

#[rstest]
#[case::d0(message())]
fn testSupportedMessages(#[case] message: SharedMessage) {
    test_case::supported_messages(&message, &create_transport(None));
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"))]
#[case::d1(dummy())]
fn testUnsupportedMessages(#[case] message: SharedMessage) {
    test_case::unsupported_messages(&message, &create_transport(None));
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"))]
#[case::d1(dummy())]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
) {
    test_case::unsupported_messages_throw(&message, &create_transport(None));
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

/// The exception of `send($message)`.
fn send_error(transport: &WhatsAppTransport, message: &SharedMessage) -> Error {
    transport.send(message).unwrap_err()
}

fn assert_exception(class: &str, message: &str, error: &Error) {
    assert!(
        error.is_a(&format!("Symfony\\Component\\Notifier\\Exception\\{class}")),
        "{}",
        error.class_name()
    );
    assert!(error.message().contains(message), "{}", error.message());
}

fn message() -> SharedMessage {
    chat_with(
        "Hello!",
        options(WhatsAppOptions::default().recipient_phone_number("5491112345678")),
    )
}

/// `$payload[$keys[0]][$keys[1]]...`, as a string.
fn read(payload: &Value, keys: &[&str]) -> String {
    let value = keys
        .iter()
        .fold(payload.clone(), |value, key| get(&value, *key).clone());
    text(&value)
}

fn sent(id: &str) -> Returned {
    Returned::Response(mock_response(
        &format!(r#"{{"messages":[{{"id":"{id}"}}]}}"#),
        200,
    ))
}

fn assert_authorized(options: &PhpArray) {
    assert!(header_lines(options).contains(&"Authorization: Bearer access-token".to_owned()));
}

#[test]
fn testSupportsRequiresARecipient() {
    let transport = create_transport(None);

    assert!(!transport.supports(&*chat("Hello!")));
    assert!(!transport.supports(&*chat_with("Hello!", options(WhatsAppOptions::default()))));
}

#[test]
fn testSendFreeFormTextMessageWhenNoTemplateIsSet() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://graph.facebook.com/v26.0/123456789/messages", url);
        assert_authorized(options);

        let payload = json_body(options);
        assert_eq!("whatsapp", read(&payload, &["messaging_product"]));
        assert_eq!("individual", read(&payload, &["recipient_type"]));
        assert_eq!("5491112345678", read(&payload, &["to"]));
        assert_eq!("text", read(&payload, &["type"]));
        assert_eq!("Hello!", read(&payload, &["text", "body"]));

        sent("wamid.42")
    });

    let sent_message = create_transport(Some(client))
        .send(&message())
        .unwrap()
        .unwrap();

    assert_eq!(Some("wamid.42"), sent_message.get_message_id().as_deref());
}

#[test]
fn testSendTemplateMessageWithBodyParameters() {
    let client = callback_client(|_, _, options| {
        assert_authorized(options);

        let payload = json_body(options);
        assert_eq!("whatsapp", read(&payload, &["messaging_product"]));
        assert_eq!("individual", read(&payload, &["recipient_type"]));
        assert_eq!("template", read(&payload, &["type"]));
        assert_eq!("recordatorio_turno", read(&payload, &["template", "name"]));
        assert_eq!("es_AR", read(&payload, &["template", "language", "code"]));
        assert_eq!(
            "Ana",
            read(
                &payload,
                &["template", "components", "0", "parameters", "0", "text"]
            )
        );

        sent("wamid.43")
    });
    let options = options(
        WhatsAppOptions::default()
            .recipient_phone_number("5491112345678")
            .template("recordatorio_turno", "es_AR", &["Ana", "Corte de pelo"]),
    );

    let sent_message = create_transport(Some(client))
        .send(&chat_with("fallback", options))
        .unwrap()
        .unwrap();

    assert_eq!(Some("wamid.43"), sent_message.get_message_id().as_deref());
}

#[test]
fn testSendThrowsWithoutARecipientPhoneNumber() {
    assert_exception(
        "InvalidArgumentException",
        "recipient phone number",
        &send_error(&create_transport(None), &chat("Hello!")),
    );
}

#[test]
fn testSendThrowsOnNonSuccessfulResponse() {
    let client = responses_client(vec![mock_response(
        r#"{"error":{"message":"Invalid parameter"}}"#,
        400,
    )]);

    assert_exception(
        "TransportException",
        "Invalid parameter",
        &send_error(&create_transport(Some(client)), &message()),
    );
}

#[test]
fn testSendThrowsTransportExceptionOnNonJsonErrorResponse() {
    let client = responses_client(vec![mock_response(
        "<html><body>502 Bad Gateway</body></html>",
        502,
    )]);

    assert_exception(
        "TransportException",
        "502 Bad Gateway",
        &send_error(&create_transport(Some(client)), &message()),
    );
}

#[test]
fn testSendThrowsTransportExceptionOnNonJsonSuccessfulResponse() {
    let client = responses_client(vec![mock_response("", 200)]);

    assert_exception(
        "TransportException",
        "Unable to send the WhatsApp message: malformed response from the WhatsApp Cloud API.",
        &send_error(&create_transport(Some(client)), &message()),
    );
}
