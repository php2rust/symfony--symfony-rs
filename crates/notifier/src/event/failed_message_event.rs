//! Port of symfony/notifier Event/FailedMessageEvent.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Event/FailedMessageEvent.php

use symfony_event_dispatcher_contracts::{Event, EventObject};

use crate::Error;
use crate::message::SharedMessage;

/// `final class FailedMessageEvent extends Event`.
#[derive(Debug, Clone)]
pub struct FailedMessageEvent {
    event: Event,
    message: SharedMessage,
    error: Error,
}

impl FailedMessageEvent {
    /// `FailedMessageEvent::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Event\\FailedMessageEvent";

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
}

impl EventObject for FailedMessageEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn is_propagation_stopped(&self) -> bool {
        self.event.is_propagation_stopped()
    }
}
