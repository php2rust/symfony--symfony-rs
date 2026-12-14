//! Port of Symfony\Component\Mailer\Event\FailedMessageEvent.php: the event
//! a transport dispatches when sending a message failed.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Event/FailedMessageEvent.php

use symfony_event_dispatcher_contracts::{Event, EventObject};

use crate::exception::Error;
use crate::shared::SharedMessage;

/// `final class FailedMessageEvent extends Event`.
#[derive(Debug, Clone)]
pub struct FailedMessageEvent {
    event: Event,
    message: SharedMessage,
    error: Error,
}

impl FailedMessageEvent {
    /// `FailedMessageEvent::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Mailer\\Event\\FailedMessageEvent";

    /// `new FailedMessageEvent($message, $error)`.
    pub fn new(message: SharedMessage, error: Error) -> Self {
        Self {
            event: Event::new(),
            message,
            error,
        }
    }

    /// `getMessage()`.
    pub fn get_message(&self) -> &SharedMessage {
        &self.message
    }

    /// `getError()`.
    pub fn get_error(&self) -> &Error {
        &self.error
    }

    /// `stopPropagation()`.
    pub fn stop_propagation(&mut self) {
        self.event.stop_propagation();
    }
}

impl EventObject for FailedMessageEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn is_propagation_stopped(&self) -> bool {
        self.event.is_propagation_stopped()
    }
}
