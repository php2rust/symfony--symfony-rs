//! Port of symfony/notifier Event/SentMessageEvent.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Event/SentMessageEvent.php

use symfony_event_dispatcher_contracts::{Event, EventObject};

use crate::message::SentMessage;

/// `final class SentMessageEvent extends Event`.
#[derive(Debug, Clone)]
pub struct SentMessageEvent {
    event: Event,
    message: SentMessage,
}

impl SentMessageEvent {
    /// `SentMessageEvent::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Event\\SentMessageEvent";

    /// `new SentMessageEvent($message)`.
    pub fn new(message: SentMessage) -> Self {
        Self {
            event: Event::new(),
            message,
        }
    }

    /// `getMessage()`.
    pub fn get_message(&self) -> &SentMessage {
        &self.message
    }
}

impl EventObject for SentMessageEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn is_propagation_stopped(&self) -> bool {
        self.event.is_propagation_stopped()
    }
}
