//! Upstream: symfony/notifier Tests/Message/SmsMessageTest.php

use php2rs_rustfony_notifier::message::{MessageInterface, SmsMessage};

const NEEDS_PHONE: &str = "\"Symfony\\Component\\Notifier\\Message\\SmsMessage\" needs a phone number, it cannot be empty.";

#[test]
fn testCanBeConstructed() {
    let message = SmsMessage::new("+3312345678", "subject", "", None).expect("message");

    assert_eq!("subject", message.subject());
    assert_eq!("+3312345678", message.get_phone());
    assert_eq!("", message.get_from());
}

#[test]
fn testCanBeConstructedWithFrom() {
    let message = SmsMessage::new("+3312345678", "subject", "foo", None).expect("message");

    assert_eq!("subject", message.subject());
    assert_eq!("+3312345678", message.get_phone());
    assert_eq!("foo", message.get_from());
}

#[test]
fn testEnsureNonEmptyPhoneOnConstruction() {
    let error = SmsMessage::new("", "subject", "", None).expect_err("InvalidArgumentException");

    assert!(error.is_a("InvalidArgumentException"));
    assert_eq!(NEEDS_PHONE, error.message());
}

#[test]
fn testSetPhone() {
    let message = SmsMessage::new("+3312345678", "subject", "", None).expect("message");
    assert_eq!("+3312345678", message.get_phone());

    message.set_phone("+4912345678").expect("phone");

    assert_eq!("+4912345678", message.get_phone());
}

#[test]
fn testEnsureNonEmptyPhoneOnSet() {
    let message = SmsMessage::new("+3312345678", "subject", "", None).expect("message");
    assert_eq!("+3312345678", message.get_phone());

    let error = message.set_phone("").expect_err("InvalidArgumentException");

    assert!(error.is_a("InvalidArgumentException"));
    assert_eq!(NEEDS_PHONE, error.message());
}

#[test]
fn testSetFrom() {
    let message = SmsMessage::new("+3312345678", "subject", "", None).expect("message");
    assert_eq!("", message.get_from());

    message.set_from("foo");

    assert_eq!("foo", message.get_from());
}
