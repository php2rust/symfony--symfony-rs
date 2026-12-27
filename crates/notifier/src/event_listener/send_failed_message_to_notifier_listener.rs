//! Port of symfony/notifier
//! EventListener/SendFailedMessageToNotifierListener.php: sends a rejected
//! message to the notifier.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier EventListener/SendFailedMessageToNotifierListener.php

use std::sync::Arc;

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventSubscriber, Subscription, Throwable, UndefinedMethod,
};
use symfony_event_dispatcher_contracts::EventObject;
use symfony_messenger::event::WorkerMessageFailedEvent;
use symfony_messenger::exception::wrapped_exceptions;

use crate::Error;
use crate::exception::Class;
use crate::notification::{IMPORTANCE_HIGH, Notification, NotificationException};
use crate::notifier::{ADMIN_RECIPIENTS_PROVIDER_INTERFACE, NotifierInterface};
use crate::recipient::SharedRecipient;

const CLASS: &str =
    "Symfony\\Component\\Notifier\\EventListener\\SendFailedMessageToNotifierListener";

/// `class SendFailedMessageToNotifierListener implements
/// EventSubscriberInterface`.
pub struct SendFailedMessageToNotifierListener {
    notifier: Arc<dyn NotifierInterface>,
}

impl SendFailedMessageToNotifierListener {
    /// `SendFailedMessageToNotifierListener::class`.
    pub const CLASS: &'static str = CLASS;

    /// `new SendFailedMessageToNotifierListener($notifier)`.
    pub fn new(notifier: Arc<dyn NotifierInterface>) -> Self {
        Self { notifier }
    }

    /// `onMessageFailed($event)`.
    ///
    /// # Errors
    ///
    /// What the notifier throws.
    pub fn on_message_failed(&self, event: &WorkerMessageFailedEvent) -> crate::Result<()> {
        if event.will_retry() {
            return Ok(());
        }
        let mut throwable = event.get_throwable();
        // The first wrapped exception of a HandlerFailedException.
        if let Some(wrapped) = wrapped_exceptions(throwable)
            && wrapped.class() == "Symfony\\Component\\Messenger\\Exception\\HandlerFailedException"
            && let Some((_, first)) = wrapped.exceptions().first()
        {
            throwable = first;
        }
        let notification = Notification::from_throwable(
            NotificationException {
                class: throwable.class(),
                message: throwable.message().to_string_lossy().into_owned(),
            },
            &[],
        );
        notification.importance(IMPORTANCE_HIGH);
        notification.subject(&format!(
            "A \"{}\" message has just failed: {}.",
            event.get_envelope().message_class(),
            notification.get_subject()
        ));
        self.notifier
            .send(&Arc::new(notification), &self.get_admin_recipients())
    }

    /// `getAdminRecipients()`.
    fn get_admin_recipients(&self) -> Vec<SharedRecipient> {
        if let Some(provider) = self.notifier.as_admin_recipients_provider() {
            return provider.get_admin_recipients();
        }
        let Some(recipients) = self.notifier.get_admin_recipients() else {
            return Vec::new();
        };
        symfony_deprecation_contracts::trigger_deprecation(
            b"symfony/notifier",
            b"8.2",
            format!(
                "Declaring \"getAdminRecipients()\" on \"{}\" without implementing \"{ADMIN_RECIPIENTS_PROVIDER_INTERFACE}\" is deprecated.",
                self.notifier.class_name()
            )
            .as_bytes(),
        );
        recipients
    }
}

impl Callable for SendFailedMessageToNotifierListener {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        match method {
            "onMessageFailed" => {
                let Some(event) = event.downcast_mut::<WorkerMessageFailedEvent>() else {
                    return Err(Box::new(Error::new(
                        Class::Other(vec![
                            "TypeError".to_owned(),
                            "Error".to_owned(),
                            "Throwable".to_owned(),
                        ]),
                        format!(
                            "{CLASS}::onMessageFailed(): Argument #1 ($event) must be of type {}",
                            WorkerMessageFailedEvent::CLASS
                        ),
                    )));
                };
                self.on_message_failed(event)
                    .map_err(|e| Box::new(e) as Throwable)
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for SendFailedMessageToNotifierListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        vec![(
            WorkerMessageFailedEvent::CLASS,
            Subscription::Method("onMessageFailed"),
        )]
    }
}
