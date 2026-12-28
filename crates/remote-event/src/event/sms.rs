//! `SmsEvent`.
//!
//! Upstream: symfony/remote-event Event/Sms/SmsEvent.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::remote_event::RemoteEvent;

/// `SmsEvent`.
#[derive(Clone, Debug, PartialEq)]
pub struct SmsEvent {
    event: RemoteEvent,
    phone: String,
}

impl SmsEvent {
    /// `SmsEvent::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\RemoteEvent\\Event\\Sms\\SmsEvent";
    /// `FAILED`.
    pub const FAILED: &'static str = "failed";
    /// `DELIVERED`.
    pub const DELIVERED: &'static str = "delivered";
    /// `CLICKED`.
    pub const CLICKED: &'static str = "clicked";
    /// `UNSUBSCRIBED`.
    pub const UNSUBSCRIBED: &'static str = "unsubscribed";

    /// `new SmsEvent($name, $id, $payload)`.
    pub fn new(name: impl Into<String>, id: impl Into<String>, payload: PhpArray) -> Self {
        Self {
            event: RemoteEvent::new(name, id, payload),
            phone: String::new(),
        }
    }

    /// The `RemoteEvent` part.
    pub fn remote_event(&self) -> &RemoteEvent {
        &self.event
    }

    /// `setRecipientPhone($phone)`.
    pub fn set_recipient_phone(&mut self, phone: impl Into<String>) {
        self.phone = phone.into();
    }

    /// `getRecipientPhone()`.
    pub fn get_recipient_phone(&self) -> &str {
        &self.phone
    }

    pub(crate) fn properties(&self, array: &mut PhpArray) {
        array.insert(
            format!("\0{}\0phone", Self::CLASS).as_str(),
            Value::from(self.phone.as_str()),
        );
    }
}
