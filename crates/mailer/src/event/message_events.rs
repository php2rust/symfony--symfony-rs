//! Port of Symfony\Component\Mailer\Event\MessageEvents.php: the
//! `MessageEvent`s a `MessageLoggerListener` saw, by transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Event/MessageEvents.php

use crate::event::message_event::MessageEvent;
use crate::shared::SharedMessage;

/// `class MessageEvents`.
#[derive(Debug, Clone, Default)]
pub struct MessageEvents {
    events: Vec<MessageEvent>,
    /// The transport names, in the order first seen (`array_keys()`).
    transports: Vec<String>,
}

impl MessageEvents {
    /// `MessageEvents::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Mailer\\Event\\MessageEvents";

    /// `new MessageEvents()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `add()`.
    pub fn add(&mut self, event: MessageEvent) {
        let transport = event.get_transport().to_owned();
        if !self.transports.contains(&transport) {
            self.transports.push(transport);
        }
        self.events.push(event);
    }

    /// `getTransports()`.
    pub fn get_transports(&self) -> &[String] {
        &self.transports
    }

    /// `getEvents($name)`: all, or those of the transport `name`.
    pub fn get_events(&self, name: Option<&str>) -> Vec<&MessageEvent> {
        self.events
            .iter()
            .filter(|e| name.is_none_or(|name| name == e.get_transport()))
            .collect()
    }

    /// `getMessages($name)`: an email that is queued and then sent in the
    /// same process is reported by two events; only the sent one is kept.
    pub fn get_messages(&self, name: Option<&str>) -> Vec<SharedMessage> {
        let mut messages = Vec::new();
        let mut sent = 0_usize;
        for event in self.get_events(name).into_iter().rev() {
            if !event.is_queued() {
                sent += 1;
            } else if sent > 0 {
                sent -= 1;
                continue;
            }
            messages.push(event.get_message().clone());
        }
        messages.reverse();
        messages
    }
}
