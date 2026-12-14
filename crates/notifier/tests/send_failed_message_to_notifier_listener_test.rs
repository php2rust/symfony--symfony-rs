//! Upstream: symfony/notifier Tests/EventListener/SendFailedMessageToNotifierListenerTest.php

use std::sync::{Arc, Mutex};

use php_value::{PhpArray, PhpObject};
use symfony_messenger::Envelope;
use symfony_messenger::event::WorkerMessageFailedEvent;
use symfony_messenger::exception::thrown;
use symfony_notifier::event_listener::SendFailedMessageToNotifierListener;
use symfony_notifier::notification::IMPORTANCE_HIGH;
use symfony_notifier::recipient::{Recipient, SharedRecipient};
use symfony_notifier::{NotifierInterface, SharedNotification};

/// The anonymous notifiers of the tests: they keep what `send()` got; the
/// second one has `getAdminRecipients()`.
#[derive(Default)]
struct Notifier {
    notification: Mutex<Option<SharedNotification>>,
    recipients: Mutex<Vec<SharedRecipient>>,
    sent: Mutex<bool>,
    admin_recipients: Option<Vec<SharedRecipient>>,
}

impl NotifierInterface for Notifier {
    fn send(
        &self,
        notification: &SharedNotification,
        recipients: &[SharedRecipient],
    ) -> symfony_notifier::Result<()> {
        *self.notification.lock().expect("lock") = Some(notification.clone());
        *self.recipients.lock().expect("lock") = recipients.to_vec();
        *self.sent.lock().expect("lock") = true;
        Ok(())
    }

    fn get_admin_recipients(&self) -> Option<Vec<SharedRecipient>> {
        self.admin_recipients.clone()
    }
}

/// `new \stdClass()`.
#[derive(Debug)]
struct StdClass;

impl PhpObject for StdClass {
    fn class(&self) -> &'static str {
        "stdClass"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

fn create_event() -> WorkerMessageFailedEvent {
    WorkerMessageFailedEvent::new(
        Envelope::new(Arc::new(StdClass), Vec::new()),
        "receiver",
        thrown("RuntimeException", "Boom"),
    )
}

#[test]
fn testItSendsWithoutAdminRecipients() {
    let notifier = Arc::new(Notifier::default());

    SendFailedMessageToNotifierListener::new(notifier.clone())
        .on_message_failed(&create_event())
        .expect("sent");

    let notification = notifier
        .notification
        .lock()
        .expect("lock")
        .clone()
        .expect("a notification");
    assert_eq!(
        "A \"stdClass\" message has just failed: RuntimeException: Boom.",
        notification.get_subject()
    );
    assert_eq!(IMPORTANCE_HIGH, notification.get_importance());
    assert!(notifier.recipients.lock().expect("lock").is_empty());
}

#[test]
fn testItSendsToAdminRecipients() {
    let recipient: SharedRecipient =
        Arc::new(Recipient::new("admin@example.com", "").expect("recipient"));
    let notifier = Arc::new(Notifier {
        admin_recipients: Some(vec![recipient.clone()]),
        ..Notifier::default()
    });

    SendFailedMessageToNotifierListener::new(notifier.clone())
        .on_message_failed(&create_event())
        .expect("sent");

    let recipients = notifier.recipients.lock().expect("lock");
    assert_eq!(1, recipients.len());
    assert!(Arc::ptr_eq(&recipient, &recipients[0]));
}

#[test]
fn testItSendsNothingWhenTheMessageWillBeRetried() {
    let notifier = Arc::new(Notifier::default());
    let mut event = create_event();
    event.set_for_retry();

    SendFailedMessageToNotifierListener::new(notifier.clone())
        .on_message_failed(&event)
        .expect("nothing");

    assert!(!*notifier.sent.lock().expect("lock"));
}
