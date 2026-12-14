//! Port of symfony/notifier Event/NotificationEvents.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Event/NotificationEvents.php

use super::MessageEvent;
use crate::message::SharedMessage;

/// `class NotificationEvents`: the logged message events.
#[derive(Debug, Clone, Default)]
pub struct NotificationEvents {
    events: Vec<MessageEvent>,
    transports: Vec<String>,
}

/// `(string) $message->getTransport()`.
fn transport_key(event: &MessageEvent) -> String {
    event.get_message().transport().unwrap_or_default()
}

impl NotificationEvents {
    /// `new NotificationEvents()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `add($event)`.
    pub fn add(&mut self, event: MessageEvent) {
        let transport = transport_key(&event);
        if !self.transports.contains(&transport) {
            self.transports.push(transport);
        }
        self.events.push(event);
    }

    /// `getTransports()`.
    pub fn get_transports(&self) -> &[String] {
        &self.transports
    }

    /// `getEvents($name)`.
    pub fn get_events(&self, name: Option<&str>) -> Vec<MessageEvent> {
        self.events
            .iter()
            .filter(|e| name.is_none_or(|n| n == transport_key(e)))
            .cloned()
            .collect()
    }

    /// `getMessages($name)`.
    pub fn get_messages(&self, name: Option<&str>) -> Vec<SharedMessage> {
        self.get_events(name)
            .iter()
            .map(|e| e.get_message().clone())
            .collect()
    }
}
