//! Port of Symfony\Component\Mailer\Bridge\Resend\Tests\RemoteEvent\ResendPayloadConverterTest.php.
//!
//! Upstream: symfony/resend-mailer Tests/RemoteEvent/ResendPayloadConverterTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_resend_mailer::remote_event::ResendPayloadConverter;
use rstest::rstest;
use symfony_remote_event::event::MailerDeliveryEvent;
use symfony_remote_event::{Event, ExceptionClass, PayloadConverterInterface};

const BOUNCE_MESSAGE: &str = "The recipient's email address is on the suppression list because it has a recent history of producing hard bounces.";

const SUPPRESSION_MESSAGE: &str = "Resend has suppressed sending to this address because it is on the account-level suppression list.";

fn array(pairs: Vec<(&str, Value)>) -> Value {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(key, value);
    }
    Value::Array(array)
}

/// The payload of the tests, with `$extraData` added to `data`.
fn payload(type_: &str, extra_data: Vec<(&str, Value)>) -> PhpArray {
    let mut data = vec![
        ("created_at", Value::from("2024-04-08T09:43:09.438Z")),
        (
            "email_id",
            Value::from("172c41ce-ba6d-4281-8a7a-541faa725748"),
        ),
        ("from", Value::from("test@resend.com")),
        (
            "to",
            Value::Array(PhpArray::list([Value::from("test@example.com")])),
        ),
        ("subject", Value::from("Test subject")),
    ];
    data.extend(extra_data);
    let mut payload = PhpArray::new();
    payload.insert("type", Value::from(type_));
    payload.insert("created_at", Value::from("2024-04-08T09:43:09.500Z"));
    payload.insert("data", array(data));
    payload
}

fn delivery_event(event: Event) -> MailerDeliveryEvent {
    let Event::MailerDelivery(event) = event else {
        panic!("a MailerDeliveryEvent, got {event:?}");
    };
    event
}

#[rstest]
#[case::email_failed(
    "email.failed",
    vec![("failed", array(vec![("reason", Value::from("reached_daily_quota"))]))],
    "reached_daily_quota"
)]
#[case::email_suppressed(
    "email.suppressed",
    vec![(
        "suppressed",
        array(vec![
            ("message", Value::from(SUPPRESSION_MESSAGE)),
            ("type", Value::from("OnAccountSuppressionList")),
        ]),
    )],
    SUPPRESSION_MESSAGE
)]
fn testDroppedEvent(
    #[case] type_: &str,
    #[case] extra_data: Vec<(&str, Value)>,
    #[case] expected_reason: &str,
) {
    let converter = ResendPayloadConverter;

    let event = delivery_event(
        converter
            .convert(&payload(type_, extra_data))
            .expect("an event"),
    );

    assert_eq!(
        MailerDeliveryEvent::DROPPED,
        event.mailer().remote_event().get_name()
    );
    assert_eq!(
        "172c41ce-ba6d-4281-8a7a-541faa725748",
        event.mailer().remote_event().get_id()
    );
    assert_eq!(expected_reason, event.get_reason());
    assert_eq!("test@example.com", event.mailer().get_recipient_email());
}

#[test]
fn testDeliveryEventWithoutFailureCarriesNoReason() {
    let converter = ResendPayloadConverter;

    let event = delivery_event(
        converter
            .convert(&payload("email.delivered", Vec::new()))
            .expect("an event"),
    );

    assert_eq!(
        MailerDeliveryEvent::DELIVERED,
        event.mailer().remote_event().get_name()
    );
    assert_eq!("", event.get_reason());
}

/// `provideBouncedEvents()`.
#[rstest]
#[case::with_bounce_details(
    vec![(
        "bounce",
        array(vec![
            ("message", Value::from(BOUNCE_MESSAGE)),
            ("subType", Value::from("Suppressed")),
            ("type", Value::from("Permanent")),
        ]),
    )],
    BOUNCE_MESSAGE
)]
#[case::without_bounce_details(Vec::new(), "")]
fn testBouncedEvent(#[case] extra_data: Vec<(&str, Value)>, #[case] expected_reason: &str) {
    let event = delivery_event(
        ResendPayloadConverter
            .convert(&payload("email.bounced", extra_data))
            .expect("an event"),
    );

    assert_eq!(
        MailerDeliveryEvent::BOUNCE,
        event.mailer().remote_event().get_name()
    );
    assert_eq!(expected_reason, event.get_reason());
}

/// `provideRfc3339Dates()`.
#[rstest]
#[case::milliseconds("2024-04-08T09:43:09.500Z", "2024-04-08T09:43:09.500000+00:00")]
#[case::nanoseconds("2024-04-08T09:43:09.123456789Z", "2024-04-08T09:43:09.123456+00:00")]
#[case::no_fraction("2024-04-08T09:43:09Z", "2024-04-08T09:43:09.000000+00:00")]
#[case::offset(
    "2024-04-08T11:43:09.123456789+02:00",
    "2024-04-08T11:43:09.123456+02:00"
)]
fn testRfc3339Date(#[case] created_at: &str, #[case] expected_date: &str) {
    let mut payload = payload("email.delivered", Vec::new());
    payload.insert("created_at", Value::from(created_at));

    let event = delivery_event(ResendPayloadConverter.convert(&payload).expect("an event"));

    assert_eq!(
        expected_date,
        event
            .mailer()
            .get_date()
            .expect("a date")
            .format("Y-m-d\\TH:i:s.uP")
    );
}

#[test]
fn testInvalidDate() {
    let mut payload = payload("email.delivered", Vec::new());
    payload.insert("created_at", Value::from("yesterday"));

    let error = ResendPayloadConverter
        .convert(&payload)
        .expect_err("a ParseException");

    assert_eq!(ExceptionClass::Parse, error.class());
    assert_eq!("Invalid date \"yesterday\".", error.message());
}
