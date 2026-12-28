//! Port of Symfony\Bridge\Monolog\Tests\Handler\NotifierHandlerTest.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Tests/Handler/NotifierHandlerTest.php

use std::sync::{Arc, Mutex};

use monolog::handler::HandlerInterface;
use monolog::{Level, LogRecord};
use php2rs_rustfony_monolog_bridge::handler::NotifierHandler;
use symfony_notifier::exception::Result;
use symfony_notifier::notification::{
    IMPORTANCE_HIGH, IMPORTANCE_LOW, IMPORTANCE_URGENT, SharedNotification,
};
use symfony_notifier::notifier::{AdminRecipientsProviderInterface, NotifierInterface};
use symfony_notifier::recipient::{Recipient, SharedRecipient};

use crate::record_factory::RecordFactory;

/// The anonymous notifiers: `send()` keeps the notification and the
/// recipients; `getAdminRecipients()` exists only when `admin_recipients`
/// is set, and the class is an `AdminRecipientsProviderInterface` when
/// `provider` is set.
#[derive(Default)]
struct RecordingNotifier {
    provider: bool,
    notification: Mutex<Option<SharedNotification>>,
    recipients: Mutex<Vec<SharedRecipient>>,
    admin_recipients: Option<Vec<SharedRecipient>>,
}

impl NotifierInterface for RecordingNotifier {
    fn send(
        &self,
        notification: &SharedNotification,
        recipients: &[SharedRecipient],
    ) -> Result<()> {
        *self.notification.lock().unwrap() = Some(Arc::clone(notification));
        *self.recipients.lock().unwrap() = recipients.to_vec();
        Ok(())
    }

    fn as_admin_recipients_provider(&self) -> Option<&dyn AdminRecipientsProviderInterface> {
        self.provider
            .then_some(self as &dyn AdminRecipientsProviderInterface)
    }

    fn get_admin_recipients(&self) -> Option<Vec<SharedRecipient>> {
        self.admin_recipients.clone()
    }
}

impl AdminRecipientsProviderInterface for RecordingNotifier {
    fn get_admin_recipients(&self) -> Vec<SharedRecipient> {
        self.admin_recipients.clone().unwrap_or_default()
    }
}

impl RecordingNotifier {
    fn notification(&self) -> SharedNotification {
        self.notification.lock().unwrap().clone().unwrap()
    }
}

/// `RecordFactory::create($level, $message)`.
fn record(level: Level, message: &str) -> LogRecord {
    RecordFactory {
        level,
        message: message.to_owned(),
        ..RecordFactory::default()
    }
    .create()
}

#[test]
fn testHandleWithoutAdminRecipients() {
    let notifier = Arc::new(RecordingNotifier::default());

    NotifierHandler::with_notifier(Arc::clone(&notifier) as _)
        .handle(record(Level::Error, "Something went wrong"))
        .unwrap();

    assert_eq!(
        "Something went wrong",
        notifier.notification().get_subject()
    );
    assert_eq!(IMPORTANCE_HIGH, notifier.notification().get_importance());
    assert!(notifier.recipients.lock().unwrap().is_empty());
}

#[test]
fn testHandleBatchWithoutAdminRecipients() {
    let notifier = Arc::new(RecordingNotifier::default());

    NotifierHandler::with_notifier(Arc::clone(&notifier) as _)
        .handle_batch(vec![
            record(Level::Warning, "Not handled"),
            record(Level::Error, "Something went wrong"),
            record(Level::Critical, "Something went very wrong"),
        ])
        .unwrap();

    assert_eq!(
        "Something went very wrong",
        notifier.notification().get_subject()
    );
    assert_eq!(IMPORTANCE_URGENT, notifier.notification().get_importance());
    assert!(notifier.recipients.lock().unwrap().is_empty());
}

#[test]
fn testHandleSendsToAdminRecipients() {
    let recipient: SharedRecipient = Arc::new(Recipient::new("admin@example.com", "").unwrap());
    let notifier = Arc::new(RecordingNotifier {
        provider: true,
        admin_recipients: Some(vec![Arc::clone(&recipient)]),
        ..RecordingNotifier::default()
    });

    NotifierHandler::with_notifier(Arc::clone(&notifier) as _)
        .handle(record(Level::Error, "Something went wrong"))
        .unwrap();

    let recipients = notifier.recipients.lock().unwrap();
    assert_eq!(1, recipients.len());
    assert!(Arc::ptr_eq(&recipient, &recipients[0]));
}

#[test]
fn testHandleIgnoresWarningsByDefault() {
    let notifier = Arc::new(RecordingNotifier::default());

    let stopped = NotifierHandler::with_notifier(Arc::clone(&notifier) as _)
        .handle(record(Level::Warning, "Something looks wrong"))
        .unwrap();

    assert!(!stopped);
    assert!(notifier.notification.lock().unwrap().is_none());
}

#[test]
fn testHandleWarningsWhenTheLevelIsWarning() {
    let notifier = Arc::new(RecordingNotifier::default());
    let handler = NotifierHandler::new(Arc::clone(&notifier) as _, Level::Warning, true).unwrap();

    handler
        .handle(record(Level::Notice, "Not handled"))
        .unwrap();
    assert!(notifier.notification.lock().unwrap().is_none());

    handler
        .handle(record(Level::Warning, "Something looks wrong"))
        .unwrap();
    assert_eq!(
        "Something looks wrong",
        notifier.notification().get_subject()
    );
    assert_eq!(IMPORTANCE_LOW, notifier.notification().get_importance());
}

#[test]
fn testHandleSendsToAdminRecipientsOfANotifierThatDoesNotImplementTheInterface() {
    let recipient: SharedRecipient = Arc::new(Recipient::new("admin@example.com", "").unwrap());
    let notifier = Arc::new(RecordingNotifier {
        admin_recipients: Some(vec![Arc::clone(&recipient)]),
        ..RecordingNotifier::default()
    });

    let (_, deprecations) = symfony_deprecation_contracts::collect(|| {
        NotifierHandler::with_notifier(Arc::clone(&notifier) as _)
            .handle(record(Level::Error, "Something went wrong"))
            .unwrap()
    });

    assert_eq!(
        vec![format!(
            "Since symfony/notifier 8.2: Declaring \"getAdminRecipients()\" on \"{}\" without implementing \"Symfony\\Component\\Notifier\\AdminRecipientsProviderInterface\" is deprecated.",
            notifier.class_name()
        )],
        deprecations
            .iter()
            .map(|d| String::from_utf8_lossy(&d.message))
            .collect::<Vec<_>>()
    );
    let recipients = notifier.recipients.lock().unwrap();
    assert_eq!(1, recipients.len());
    assert!(Arc::ptr_eq(&recipient, &recipients[0]));
}
