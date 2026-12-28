//! Upstream: symfony/notifier Tests/EventListener/SendFailedMessageToNotifierListenerTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject};
use php2rs_rustfony_notifier::event_listener::SendFailedMessageToNotifierListener;
use php2rs_rustfony_notifier::notification::IMPORTANCE_HIGH;
use php2rs_rustfony_notifier::notifier::AdminRecipientsProviderInterface;
use php2rs_rustfony_notifier::recipient::{Recipient, SharedRecipient};
use php2rs_rustfony_notifier::{NotifierInterface, SharedNotification};
use symfony_messenger::Envelope;
use symfony_messenger::event::WorkerMessageFailedEvent;
use symfony_messenger::exception::thrown;

/// The anonymous notifiers of the tests: they keep what `send()` got; the
/// second one has `getAdminRecipients()`.
#[derive(Default)]
struct Notifier {
    notification: Mutex<Option<SharedNotification>>,
    recipients: Mutex<Vec<SharedRecipient>>,
    sent: Mutex<bool>,
    admin_recipients: Option<Vec<SharedRecipient>>,
    /// Whether the class implements `AdminRecipientsProviderInterface`.
    is_provider: bool,
}

impl AdminRecipientsProviderInterface for Notifier {
    fn get_admin_recipients(&self) -> Vec<SharedRecipient> {
        self.admin_recipients.clone().unwrap_or_default()
    }
}

impl NotifierInterface for Notifier {
    fn send(
        &self,
        notification: &SharedNotification,
        recipients: &[SharedRecipient],
    ) -> php2rs_rustfony_notifier::Result<()> {
        *self.notification.lock().expect("lock") = Some(notification.clone());
        *self.recipients.lock().expect("lock") = recipients.to_vec();
        *self.sent.lock().expect("lock") = true;
        Ok(())
    }

    fn as_admin_recipients_provider(&self) -> Option<&dyn AdminRecipientsProviderInterface> {
        self.is_provider.then_some(self)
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
        is_provider: true,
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

#[test]
fn testItSendsToAdminRecipientsOfANotifierThatDoesNotImplementTheInterface() {
    let recipient: SharedRecipient =
        Arc::new(Recipient::new("admin@example.com", "").expect("recipient"));
    let notifier = Arc::new(Notifier {
        admin_recipients: Some(vec![recipient.clone()]),
        ..Notifier::default()
    });

    let (sent, deprecations) = symfony_deprecation_contracts::collect(|| {
        SendFailedMessageToNotifierListener::new(notifier.clone())
            .on_message_failed(&create_event())
    });

    sent.expect("sent");
    assert_eq!(
        vec![
            "Since symfony/notifier 8.2: Declaring \"getAdminRecipients()\" on \"Symfony\\Component\\Notifier\\NotifierInterface@anonymous\" without implementing \"Symfony\\Component\\Notifier\\AdminRecipientsProviderInterface\" is deprecated."
                .to_owned()
        ],
        deprecations.iter().map(|d| String::from_utf8_lossy(&d.message)).collect::<Vec<_>>()
    );
    let recipients = notifier.recipients.lock().expect("lock");
    assert_eq!(1, recipients.len());
    assert!(Arc::ptr_eq(&recipient, &recipients[0]));
}
