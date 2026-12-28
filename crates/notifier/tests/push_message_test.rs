//! Upstream: symfony/notifier Tests/Message/PushMessageTest.php

use std::sync::Arc;

use php2rs_rustfony_notifier::Notification;
use php2rs_rustfony_notifier::message::{MessageInterface, PushMessage};

#[test]
fn testCanBeConstructed() {
    let message = PushMessage::new("Hello", "World", None);

    assert_eq!("Hello", message.subject());
    assert_eq!("World", message.get_content());
}

#[test]
fn testSetSubject() {
    let message = PushMessage::new("Hello", "World", None);
    message.set_subject("dlrow olleH");

    assert_eq!("dlrow olleH", message.subject());
}

#[test]
fn testSetContent() {
    let message = PushMessage::new("Hello", "World", None);
    message.set_content("dlrow olleH");

    assert_eq!("dlrow olleH", message.get_content());
}

#[test]
fn testSetTransport() {
    let message = PushMessage::new("Hello", "World", None);
    message.set_transport(Some("next_one"));

    assert_eq!(Some("next_one".to_owned()), message.transport());
}

#[test]
fn testCreateFromNotification() {
    let notification = Notification::shared("Hello", &[]);
    notification.content("World");
    let message = PushMessage::from_notification(&notification);

    assert_eq!("Hello", message.subject());
    assert_eq!("World", message.get_content());
    assert!(Arc::ptr_eq(
        &notification,
        &message.get_notification().expect("notification")
    ));
}
