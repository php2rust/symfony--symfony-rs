//! Port of symfony/notifier Event/MessageEvent.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Event/MessageEvent.php

use symfony_event_dispatcher_contracts::{Event, EventObject};

use crate::message::SharedMessage;

/// `final class MessageEvent extends Event`.
#[derive(Debug, Clone)]
pub struct MessageEvent {
    event: Event,
    message: SharedMessage,
    queued: bool,
}

impl MessageEvent {
    /// `MessageEvent::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Event\\MessageEvent";

    /// `new MessageEvent($message, $queued)`.
    pub fn new(message: SharedMessage, queued: bool) -> Self {
        Self {
            event: Event::new(),
            message,
            queued,
        }
    }

    /// `getMessage()`.
    pub fn get_message(&self) -> &SharedMessage {
        &self.message
    }

    /// `isQueued()`.
    pub fn is_queued(&self) -> bool {
        self.queued
    }

    /// `stopPropagation()`.
    pub fn stop_propagation(&mut self) {
        self.event.stop_propagation();
    }
}

impl EventObject for MessageEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn is_propagation_stopped(&self) -> bool {
        self.event.is_propagation_stopped()
    }
}
