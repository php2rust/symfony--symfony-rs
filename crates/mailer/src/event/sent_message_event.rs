//! Port of Symfony\Component\Mailer\Event\SentMessageEvent.php: the event
//! a transport dispatches once a message is sent.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Event/SentMessageEvent.php

use symfony_event_dispatcher_contracts::{Event, EventObject};

use crate::sent_message::SentMessage;

/// `final class SentMessageEvent extends Event`.
#[derive(Debug, Clone)]
pub struct SentMessageEvent {
    event: Event,
    message: SentMessage,
}

impl SentMessageEvent {
    /// `SentMessageEvent::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Mailer\\Event\\SentMessageEvent";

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

    /// `stopPropagation()`.
    pub fn stop_propagation(&mut self) {
        self.event.stop_propagation();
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
