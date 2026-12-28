//! Port of Symfony\Component\Mailer\Bridge\Sendgrid\Tests\RemoteEvent\SendgridPayloadConverterTest.php.
//!
//! Upstream: symfony/sendgrid-mailer Tests/RemoteEvent/SendgridPayloadConverterTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_sendgrid_mailer::remote_event::SendgridPayloadConverter;
use rstest::rstest;
use symfony_remote_event::event::{MailerDeliveryEvent, MailerEngagementEvent};
use symfony_remote_event::{Event, ExceptionClass, PayloadConverterInterface};

/// A payload of `pairs`.
fn payload(pairs: &[(&str, &str)]) -> PhpArray {
    let mut payload = PhpArray::new();
    for (key, value) in pairs {
        payload.insert(*key, Value::from(*value));
    }
    payload
}

/// `provideDeliveryEvents()`.
#[rstest]
#[case::processed("processed", MailerDeliveryEvent::RECEIVED)]
#[case::delivered("delivered", MailerDeliveryEvent::DELIVERED)]
#[case::bounce("bounce", MailerDeliveryEvent::BOUNCE)]
#[case::dropped("dropped", MailerDeliveryEvent::DROPPED)]
#[case::deferred("deferred", MailerDeliveryEvent::DEFERRED)]
fn testMailDeliveryEvent(#[case] event: &str, #[case] expected_event_name: &str) {
    let event = SendgridPayloadConverter
        .convert(&payload(&[
            ("event", event),
            ("sg_message_id", "123456"),
            ("reason", "reason"),
            ("timestamp", "123456789"),
            ("email", "test@example.com"),
        ]))
        .expect("an event");

    let Event::MailerDelivery(delivery) = &event else {
        panic!("a MailerDeliveryEvent");
    };
    assert_eq!(expected_event_name, event.get_name());
    assert_eq!("123456", event.get_id());
    assert_eq!("reason", delivery.get_reason());
    assert_eq!(
        "test@example.com",
        event
            .mailer()
            .expect("a mailer event")
            .get_recipient_email()
    );
}

/// `provideEngagementEvents()`.
#[rstest]
#[case::click("click", MailerEngagementEvent::CLICK)]
#[case::unsubscribe("unsubscribe", MailerEngagementEvent::UNSUBSCRIBE)]
#[case::open("open", MailerEngagementEvent::OPEN)]
#[case::spamreport("spamreport", MailerEngagementEvent::SPAM)]
fn testMailEngagementEvent(#[case] event: &str, #[case] expected_event_name: &str) {
    let event = SendgridPayloadConverter
        .convert(&payload(&[
            ("event", event),
            ("sg_message_id", "123456"),
            ("timestamp", "123456789"),
            ("email", "test@example.com"),
        ]))
        .expect("an event");

    assert!(matches!(event, Event::MailerEngagement(_)));
    assert_eq!(expected_event_name, event.get_name());
    assert_eq!("123456", event.get_id());
}

/// The `ParseException` message of converting `pairs`.
fn parse_error(pairs: &[(&str, &str)]) -> String {
    let error = SendgridPayloadConverter
        .convert(&payload(pairs))
        .expect_err("a ParseException");
    assert_eq!(ExceptionClass::Parse, error.class());
    error.message().to_owned()
}

#[test]
fn testUnsupportedEvent() {
    assert_eq!(
        "Unsupported event \"unsupported\".",
        parse_error(&[
            ("event", "unsupported"),
            ("sg_message_id", "123456"),
            ("timestamp", "123456789"),
            ("email", "test@example.com"),
        ])
    );
}

#[test]
fn testInvalidDate() {
    assert_eq!(
        "Invalid date \"invalid\".",
        parse_error(&[
            ("event", "processed"),
            ("sg_message_id", "123456"),
            ("timestamp", "invalid"),
            ("email", "test@example.com"),
        ])
    );
}

#[test]
fn testAsynchronousBounce() {
    let event = SendgridPayloadConverter
        .convert(&payload(&[
            ("event", "bounce"),
            ("sg_event_id", "123456"),
            ("timestamp", "123456789"),
            ("email", "test@example.com"),
        ]))
        .expect("an event");

    assert!(matches!(event, Event::MailerDelivery(_)));
    assert_eq!("123456", event.get_id());
}

#[test]
fn testWithStringCategory() {
    let event = SendgridPayloadConverter
        .convert(&payload(&[
            ("event", "processed"),
            ("sg_message_id", "123456"),
            ("timestamp", "123456789"),
            ("email", "test@example.com"),
            ("category", "cat facts"),
        ]))
        .expect("an event");

    assert!(matches!(event, Event::MailerDelivery(_)));
    let tags = event.mailer().expect("a mailer event").get_tags();
    assert!(
        Value::Array(PhpArray::list([Value::from("cat facts")]))
            .identical(&Value::Array(tags.clone()))
    );
}
