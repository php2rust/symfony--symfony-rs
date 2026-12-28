//! Upstream: symfony/notifier Tests/Message/DesktopMessageTest.php

use std::sync::Arc;

use php2rs_rustfony_notifier::Notification;
use php2rs_rustfony_notifier::message::{DesktopMessage, MessageInterface};

#[test]
fn testCanBeConstructed() {
    let message = DesktopMessage::new("Hello", "World", None);

    assert_eq!("Hello", message.subject());
    assert_eq!("World", message.get_content());
}

#[test]
fn testSetSubject() {
    let message = DesktopMessage::new("Hello", "World", None);
    message.set_subject("dlrow olleH");

    assert_eq!("dlrow olleH", message.subject());
}

#[test]
fn testSetContent() {
    let message = DesktopMessage::new("Hello", "World", None);
    message.set_content("dlrow olleH");

    assert_eq!("dlrow olleH", message.get_content());
}

#[test]
fn testSetTransport() {
    let message = DesktopMessage::new("Hello", "World", None);
    message.set_transport("next_one");

    assert_eq!(Some("next_one".to_owned()), message.transport());
}

#[test]
fn testCreateFromNotification() {
    let notification = Notification::shared("Hello", &[]);
    notification.content("World");
    let message = DesktopMessage::from_notification(&notification);

    assert_eq!("Hello", message.subject());
    assert_eq!("World", message.get_content());
    assert!(Arc::ptr_eq(
        &notification,
        &message.get_notification().expect("notification")
    ));
}
