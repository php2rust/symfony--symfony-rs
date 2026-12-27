//! Port of Symfony\Component\Mailer\EventListener\MessageLoggerListener.php:
//! logs the messages (for the profiler and the test assertions).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer EventListener/MessageLoggerListener.php

use std::sync::{Arc, Mutex, PoisonError};

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventSubscriber, Subscription, Throwable, UndefinedMethod,
};
use symfony_event_dispatcher_contracts::EventObject;

use crate::event::{MessageEvent, MessageEvents};
use crate::event_listener::message_event;

const CLASS: &str = "Symfony\\Component\\Mailer\\EventListener\\MessageLoggerListener";

/// The `$disabled` closure.
pub type Disabled = Box<dyn Fn() -> bool + Send + Sync>;

/// `final class MessageLoggerListener implements EventSubscriberInterface,
/// ResetInterface`.
#[derive(Default)]
pub struct MessageLoggerListener {
    events: Mutex<MessageEvents>,
    disabled: Option<Arc<Disabled>>,
}

/// `clone $listener`: the copy keeps the events when the listener is
/// reset.
impl Clone for MessageLoggerListener {
    fn clone(&self) -> Self {
        Self {
            events: Mutex::new(self.get_events()),
            disabled: self.disabled.clone(),
        }
    }
}

impl std::fmt::Debug for MessageLoggerListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MessageLoggerListener")
            .field("events", &self.get_events())
            .field("disabled", &self.disabled.is_some())
            .finish()
    }
}

impl MessageLoggerListener {
    /// `MessageLoggerListener::class`.
    pub const CLASS: &'static str = CLASS;

    /// `new MessageLoggerListener($disabled)`.
    pub fn new(disabled: Option<Disabled>) -> Self {
        Self {
            events: Mutex::new(MessageEvents::new()),
            disabled: disabled.map(Arc::new),
        }
    }

    /// `reset()`.
    pub fn reset(&self) {
        *self.events.lock().unwrap_or_else(PoisonError::into_inner) = MessageEvents::new();
    }

    /// `onMessage($event)`: the event is logged unless the listener is
    /// disabled (checked for each message).
    pub fn on_message(&self, event: &MessageEvent) {
        if self.disabled.as_ref().is_some_and(|disabled| disabled()) {
            return;
        }
        self.events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .add(event.clone());
    }

    /// `getEvents()`.
    pub fn get_events(&self) -> MessageEvents {
        self.events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Callable for MessageLoggerListener {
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
            "onMessage" => {
                self.on_message(message_event(CLASS, method, event)?);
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

impl EventSubscriber for MessageLoggerListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        vec![(
            MessageEvent::CLASS,
            Subscription::Prioritized("onMessage", -255),
        )]
    }
}
