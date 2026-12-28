//! Upstream: symfony/turbo-sms-notifier Tests/TurboSmsTransportTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_turbo_sms_notifier::TurboSmsTransport;
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    Returned, callback_client, json_response, mock_client, responses_client,
};
use symfony_notifier::test::messages::{chat, dummy, sms, sms_with};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::http_support::{at, text};
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> TurboSmsTransport {
    TurboSmsTransport::new(
        "authToken",
        "sender",
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

#[rstest]
#[case::d0("turbosms://api.turbosms.ua?from=sender", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: TurboSmsTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("380931234567", "Hello!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: TurboSmsTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: TurboSmsTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: TurboSmsTransport,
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

/// The error of a send.
fn error_of(transport: &TurboSmsTransport, message: &SharedMessage) -> symfony_notifier::Error {
    transport.send(message).unwrap_err()
}

/// A JSON value from a literal.
fn json(literal: &str) -> Value {
    php2rs_compatibility_tools::value::json::decode_assoc(literal.as_bytes(), 512, false).unwrap()
}

#[test]
fn testSuccessfulSend() {
    let client = callback_client(|_method, _url, options| {
        let body = json(&text(at(options, "body")));
        assert!(
            json(r#"{"sms": {"sender": "sender", "recipients": ["380931234567"], "text": "\u0422\u0435\u0441\u0442/Test"}}"#)
                .identical(&body)
        );

        Returned::Response(json_response(
            &json(
                r#"{"response_code": 0, "response_status": "OK", "response_result": [{"phone": "380931234567", "response_code": 0, "message_id": "f83f8868-5e46-c6cf-e4fb-615e5a293754", "response_status": "OK"}]}"#,
            ),
            200,
        ))
    });

    let message = sms("380931234567", "\u{0422}\u{0435}\u{0441}\u{0442}/Test");

    let transport = create_transport(Some(client));
    let sent_message = transport.send(&message).unwrap().unwrap();

    assert_eq!(
        Some("f83f8868-5e46-c6cf-e4fb-615e5a293754".to_owned()),
        sent_message.get_message_id()
    );
}

#[test]
fn testFailedSendWithPartialAccepted() {
    let client = responses_client(vec![json_response(
        &json(
            r#"{"response_code": 0, "response_status": "OK", "response_result": [{"phone": "380931234567", "response_code": 406, "message_id": null, "response_status": "NOT_ALLOWED_RECIPIENT_COUNTRY"}]}"#,
        ),
        200,
    )]);

    let transport = create_transport(Some(client));

    let error = error_of(&transport, &sms("380931234567", "Test"));
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"));
    assert_eq!(
        "Unable to send SMS with TurboSMS: Error code 406 with message \"NOT_ALLOWED_RECIPIENT_COUNTRY\".",
        error.message()
    );
}

#[test]
fn testFailedSend() {
    let client = responses_client(vec![json_response(
        &json(
            r#"{"response_code": 103, "response_status": "REQUIRED_TOKEN", "response_result": null}"#,
        ),
        400,
    )]);

    let transport = create_transport(Some(client));

    let error = error_of(
        &transport,
        &sms("380931234567", "\u{0422}\u{0435}\u{0441}\u{0442}/Test"),
    );
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"));
    assert_eq!(
        "Unable to send SMS with TurboSMS: Error code 103 with message \"REQUIRED_TOKEN\".",
        error.message()
    );
}

/// `LengthException` with `$message`.
fn assert_length_exception(error: &symfony_notifier::Error, message: &str) {
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\LengthException"));
    assert_eq!(message, error.message());
}

#[test]
fn testInvalidFrom() {
    let error = TurboSmsTransport::new(
        "authToken",
        "abcdefghijklmnopqrstu",
        Some(mock_client()),
        None,
    )
    .unwrap_err();

    assert_length_exception(
        &error,
        "The sender length of a TurboSMS message must not exceed 20 characters.",
    );
}

#[test]
fn testInvalidSubjectWithLatinSymbols() {
    let message = sms("380931234567", &"z".repeat(1522));
    let transport = create_transport(None);

    assert_length_exception(
        &error_of(&transport, &message),
        "The subject length for \"latin\" symbols of a TurboSMS message must not exceed 1521 characters.",
    );
}

#[test]
fn testInvalidSubjectWithCyrillicSymbols() {
    let message = sms("380931234567", &format!("{}\u{0419}", "z".repeat(661)));
    let transport = create_transport(None);

    assert_length_exception(
        &error_of(&transport, &message),
        "The subject length for \"cyrillic\" symbols of a TurboSMS message must not exceed 661 characters.",
    );
}

#[test]
fn testSmsMessageWithInvalidFrom() {
    let transport = create_transport(None);

    assert_length_exception(
        &error_of(
            &transport,
            &sms_with("380931234567", "test", "abcdefghijklmnopqrstu", None),
        ),
        "The sender length of a TurboSMS message must not exceed 20 characters.",
    );
}
