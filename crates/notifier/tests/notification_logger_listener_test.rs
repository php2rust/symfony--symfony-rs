//! Upstream: symfony/notifier Tests/EventListener/NotificationLoggerListenerTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_rustfony_notifier::event::MessageEvent;
use php2rs_rustfony_notifier::event_listener::NotificationLoggerListener;
use php2rs_rustfony_notifier::message::SmsMessage;

fn create_event() -> MessageEvent {
    MessageEvent::new(
        Arc::new(SmsMessage::new("+37255555555", "Hello!", "", None).expect("message")),
        false,
    )
}

#[test]
fn testNotificationsAreLoggedByDefault() {
    let listener = NotificationLoggerListener::new(None);
    listener.on_notification(&create_event());

    assert_eq!(1, listener.get_events().get_events(None).len());
}

#[test]
fn testNotificationsAreDiscardedWhileDisabled() {
    let listener = NotificationLoggerListener::new(Some(Box::new(|| true)));
    listener.on_notification(&create_event());

    assert!(listener.get_events().get_events(None).is_empty());
}

#[test]
fn testDisabledStateIsCheckedOnEachNotification() {
    let disabled = Arc::new(AtomicBool::new(true));
    let flag = disabled.clone();
    let listener =
        NotificationLoggerListener::new(Some(Box::new(move || flag.load(Ordering::SeqCst))));

    listener.on_notification(&create_event());
    disabled.store(false, Ordering::SeqCst);
    listener.on_notification(&create_event());

    assert_eq!(1, listener.get_events().get_events(None).len());
}

#[test]
fn testResetDropsLoggedNotifications() {
    let listener = NotificationLoggerListener::new(None);
    listener.on_notification(&create_event());
    listener.reset();

    assert!(listener.get_events().get_events(None).is_empty());
}
