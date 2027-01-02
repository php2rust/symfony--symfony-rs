//! Port of Symfony\Component\Mailer\Bridge\AhaSend\Tests\RemoteEvent\AhaSendPayloadConverterTest.php.
//!
//! Upstream: symfony/aha-send-mailer Tests/RemoteEvent/AhaSendPayloadConverterTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_aha_send_mailer::remote_event::AhaSendPayloadConverter;
use rstest::rstest;
use symfony_mailer::test::api::array;
use symfony_mailer::{Envelope, EnvelopeRef, SentMessage, SharedMessage};
use symfony_mime::Email;
use symfony_mime::part::Body;
use symfony_remote_event::event::MailerDeliveryEvent;
use symfony_remote_event::{Event, ExceptionClass, PayloadConverterInterface};

/// The payload of a `message.delivered` event with this `data`.
fn payload(data: Value) -> PhpArray {
    let mut payload = PhpArray::new();
    payload.insert("type", Value::from("message.delivered"));
    payload.insert("timestamp", Value::from("2024-10-27T19:37:30.928534039Z"));
    payload.insert("data", data);
    payload
}

/// `payload($messageIdHeader)`.
fn payload_of(message_id_header: &str) -> PhpArray {
    let mut data = PhpArray::new();
    data.insert("recipient", Value::from("bar@example.com"));
    data.insert("message_id_header", Value::from(message_id_header));
    data.insert("id", Value::from("0199f1c2-7c4d-4e2a-9b1e-2f3a4b5c6d7e"));
    payload(Value::Array(data))
}

/// `(new AhaSendPayloadConverter())->convert($payload)`, a delivery event.
fn convert(payload: &PhpArray) -> MailerDeliveryEvent {
    match AhaSendPayloadConverter.convert(payload).expect("an event") {
        Event::MailerDelivery(event) => event,
        event => panic!("a MailerDeliveryEvent, got {event:?}"),
    }
}

#[test]
fn testConvertUsesTheMessageIdHeaderAsId() {
    let event = convert(&payload(array(
        r#"{"recipient": "someone@example.com", "message_id_header": "message-id-header", "id": "ahasend-internal-id"}"#,
    )));

    assert_eq!("message-id-header", event.mailer().remote_event().get_id());
    assert_eq!("someone@example.com", event.mailer().get_recipient_email());
}

#[test]
fn testTheIdHasNoAngleBrackets() {
    let event = convert(&payload_of(
        "<0199f1c2-7c4d-4e2a-9b1e-2f3a4b5c6d7e@example.com>",
    ));

    assert_eq!(
        "0199f1c2-7c4d-4e2a-9b1e-2f3a4b5c6d7e@example.com",
        event.mailer().remote_event().get_id()
    );
}

#[test]
fn testTheIdMatchesTheMessageIdOfAnEmailSentOverSmtp() {
    let mut email = Email::new(None, None);
    email.from(["foo@example.com"]).expect("from");
    email.to(["bar@example.com"]).expect("to");
    email.subject("An email").expect("subject");
    email
        .text(Some(Body::from("Test email body")), "utf-8")
        .expect("text");
    let email = SharedMessage::new(email);
    let envelope = EnvelopeRef::new(Envelope::create(&email).expect("envelope"));
    let sent_message = SentMessage::new(&email, envelope).expect("a sent message");
    let message = String::from_utf8(sent_message.to_string().expect("the message")).expect("UTF-8");
    let header = message
        .split("\r\n")
        .find_map(|line| line.strip_prefix("Message-ID: "))
        .expect("a Message-ID header");

    let event = convert(&payload_of(header));

    assert_eq!(
        sent_message.get_message_id(),
        event.mailer().remote_event().get_id()
    );
}

/// `provideMalformedPayloads()`.
#[rstest]
#[case::missing_message_id_header(r#"{"recipient": "someone@example.com"}"#)]
#[case::missing_recipient(r#"{"message_id_header": "message-id-header"}"#)]
fn testConvertThrowsOnMalformedPayload(#[case] data: &str) {
    let error = AhaSendPayloadConverter
        .convert(&payload(array(data)))
        .expect_err("a ParseException");

    assert_eq!(ExceptionClass::Parse, error.class());
    assert_eq!("The payload is malformed.", error.message());
}

/// `provideTimestamps()`.
#[rstest]
#[case::nine_digits("2024-10-27T19:37:30.928534039Z", "2024-10-27T19:37:30.928534+00:00")]
#[case::seven_digits("2024-10-28T18:30:01.7994491Z", "2024-10-28T18:30:01.799449+00:00")]
#[case::six_digits("2024-10-27T19:37:30.928534Z", "2024-10-27T19:37:30.928534+00:00")]
#[case::five_digits("2024-10-27T19:37:30.92853Z", "2024-10-27T19:37:30.928530+00:00")]
#[case::one_digit("2024-10-27T19:37:30.9Z", "2024-10-27T19:37:30.900000+00:00")]
#[case::no_fraction("2024-10-27T19:37:30Z", "2024-10-27T19:37:30.000000+00:00")]
fn testTimestampFractionDigits(#[case] timestamp: &str, #[case] expected_date: &str) {
    let mut payload = payload(array(
        r#"{"message_id_header": "message-id-header", "recipient": "someone@example.com"}"#,
    ));
    payload.insert("timestamp", Value::from(timestamp));

    let event = convert(&payload);

    assert_eq!(
        expected_date,
        event
            .mailer()
            .get_date()
            .expect("a date")
            .format("Y-m-d\\TH:i:s.uP")
    );
}
