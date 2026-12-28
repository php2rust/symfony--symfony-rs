//! Upstream: symfony/mailer Tests/EventListener/MessageLoggerListenerTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_rustfony_mailer::SharedMessage;
use php2rs_rustfony_mailer::event::MessageEvent;
use php2rs_rustfony_mailer::event_listener::MessageLoggerListener;

use crate::support::{email, envelope};

fn create_event() -> MessageEvent {
    let email = SharedMessage::from(email("from@example.com", "to@example.com", "Hello!"));
    MessageEvent::new(
        email,
        envelope("from@example.com", "to@example.com"),
        "smtp",
        false,
    )
}

#[test]
fn testMessagesAreLoggedByDefault() {
    let listener = MessageLoggerListener::new(None);
    listener.on_message(&create_event());
    assert_eq!(1, listener.get_events().get_events(None).len());
}

#[test]
fn testMessagesAreDiscardedWhileDisabled() {
    let listener = MessageLoggerListener::new(Some(Box::new(|| true)));
    listener.on_message(&create_event());
    assert!(listener.get_events().get_events(None).is_empty());
}

#[test]
fn testDisabledStateIsCheckedOnEachMessage() {
    let disabled = Arc::new(AtomicBool::new(true));
    let flag = Arc::clone(&disabled);
    let listener = MessageLoggerListener::new(Some(Box::new(move || flag.load(Ordering::SeqCst))));

    listener.on_message(&create_event());
    disabled.store(false, Ordering::SeqCst);
    listener.on_message(&create_event());

    assert_eq!(1, listener.get_events().get_events(None).len());
}

#[test]
fn testResetDropsLoggedMessages() {
    let listener = MessageLoggerListener::new(None);
    listener.on_message(&create_event());
    listener.reset();
    assert!(listener.get_events().get_events(None).is_empty());
}
