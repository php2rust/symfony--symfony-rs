//! Port of symfony/notifier EventListener/NotificationLoggerListener.php:
//! logs the messages (for the profiler and the test assertions).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier EventListener/NotificationLoggerListener.php

use std::sync::{Arc, Mutex, PoisonError};

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventSubscriber, Subscription, Throwable, UndefinedMethod,
};
use symfony_event_dispatcher_contracts::EventObject;

use crate::Error;
use crate::event::{MessageEvent, NotificationEvents};
use crate::exception::Class;

const CLASS: &str = "Symfony\\Component\\Notifier\\EventListener\\NotificationLoggerListener";

/// The `$disabled` closure.
pub type Disabled = Box<dyn Fn() -> bool + Send + Sync>;

/// `class NotificationLoggerListener implements EventSubscriberInterface,
/// ResetInterface`.
#[derive(Default)]
pub struct NotificationLoggerListener {
    events: Mutex<NotificationEvents>,
    disabled: Option<Arc<Disabled>>,
}

/// `clone $listener`: the copy keeps the events when the listener is
/// reset.
impl Clone for NotificationLoggerListener {
    fn clone(&self) -> Self {
        Self {
            events: Mutex::new(self.get_events()),
            disabled: self.disabled.clone(),
        }
    }
}

impl std::fmt::Debug for NotificationLoggerListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NotificationLoggerListener")
            .field("events", &self.get_events())
            .field("disabled", &self.disabled.is_some())
            .finish()
    }
}

impl NotificationLoggerListener {
    /// `NotificationLoggerListener::class`.
    pub const CLASS: &'static str = CLASS;

    /// `new NotificationLoggerListener($disabled)`.
    pub fn new(disabled: Option<Disabled>) -> Self {
        Self {
            events: Mutex::new(NotificationEvents::new()),
            disabled: disabled.map(Arc::new),
        }
    }

    /// `reset()`.
    pub fn reset(&self) {
        *self.events.lock().unwrap_or_else(PoisonError::into_inner) = NotificationEvents::new();
    }

    /// `onNotification($event)`: the event is logged unless the listener
    /// is disabled (checked for each event).
    pub fn on_notification(&self, event: &MessageEvent) {
        if self.disabled.as_ref().is_some_and(|disabled| disabled()) {
            return;
        }
        self.events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .add(event.clone());
    }

    /// `getEvents()`.
    pub fn get_events(&self) -> NotificationEvents {
        self.events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Callable for NotificationLoggerListener {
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
            "onNotification" => {
                let Some(event) = event.downcast_mut::<MessageEvent>() else {
                    return Err(Box::new(Error::new(
                        Class::Other(vec![
                            "TypeError".to_owned(),
                            "Error".to_owned(),
                            "Throwable".to_owned(),
                        ]),
                        format!(
                            "{CLASS}::onNotification(): Argument #1 ($event) must be of type {}",
                            MessageEvent::CLASS
                        ),
                    )));
                };
                self.on_notification(event);
                Ok(())
            }
            "reset" => {
                self.reset();
                Ok(())
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for NotificationLoggerListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        vec![(
            MessageEvent::CLASS,
            Subscription::Prioritized("onNotification", -255),
        )]
    }
}
