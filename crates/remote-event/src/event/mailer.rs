//! The mailer events: `AbstractMailerEvent` (the shared part),
//! `MailerDeliveryEvent` and `MailerEngagementEvent`.
//!
//! Upstream: symfony/remote-event Event/Mailer/AbstractMailerEvent.php Event/Mailer/MailerDeliveryEvent.php Event/Mailer/MailerEngagementEvent.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::remote_event::RemoteEvent;

/// `AbstractMailerEvent`: the date, recipient, metadata and tags.
#[derive(Clone, Debug, PartialEq)]
pub struct AbstractMailerEvent {
    event: RemoteEvent,
    /// Uninitialized until `setDate()`.
    date: Option<DateTimeImmutable>,
    email: String,
    metadata: PhpArray,
    tags: PhpArray,
}

impl AbstractMailerEvent {
    /// `AbstractMailerEvent::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\RemoteEvent\\Event\\Mailer\\AbstractMailerEvent";

    fn new(name: String, id: String, payload: PhpArray) -> Self {
        Self {
            event: RemoteEvent::new(name, id, payload),
            date: None,
            email: String::new(),
            metadata: PhpArray::new(),
            tags: PhpArray::new(),
        }
    }

    /// The `RemoteEvent` part.
    pub fn remote_event(&self) -> &RemoteEvent {
        &self.event
    }

    /// `setDate($date)`.
    pub fn set_date(&mut self, date: DateTimeImmutable) {
        self.date = Some(date);
    }

    /// `getDate()`; `None` where PHP throws for the uninitialized
    /// property.
    pub fn get_date(&self) -> Option<&DateTimeImmutable> {
        self.date.as_ref()
    }

    /// `setRecipientEmail($email)`.
    pub fn set_recipient_email(&mut self, email: impl Into<String>) {
        self.email = email.into();
    }

    /// `getRecipientEmail()`.
    pub fn get_recipient_email(&self) -> &str {
        &self.email
    }

    /// `setMetadata($metadata)`.
    pub fn set_metadata(&mut self, metadata: PhpArray) {
        self.metadata = metadata;
    }

    /// `getMetadata()`.
    pub fn get_metadata(&self) -> &PhpArray {
        &self.metadata
    }

    /// `setTags($tags)`.
    pub fn set_tags(&mut self, tags: PhpArray) {
        self.tags = tags;
    }

    /// `getTags()`.
    pub fn get_tags(&self) -> &PhpArray {
        &self.tags
    }

    /// The private properties, as `(array)` casts give them (the date is
    /// left out: it is not a php-value object here).
    pub(crate) fn properties(&self, array: &mut PhpArray) {
        let class = Self::CLASS;
        array.insert(
            format!("\0{class}\0email").as_str(),
            Value::from(self.email.as_str()),
        );
        array.insert(
            format!("\0{class}\0metadata").as_str(),
            Value::Array(self.metadata.clone()),
        );
        array.insert(
            format!("\0{class}\0tags").as_str(),
            Value::Array(self.tags.clone()),
        );
    }
}

/// `MailerDeliveryEvent`.
#[derive(Clone, Debug, PartialEq)]
pub struct MailerDeliveryEvent {
    mailer: AbstractMailerEvent,
    reason: String,
}

impl MailerDeliveryEvent {
    /// `MailerDeliveryEvent::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\RemoteEvent\\Event\\Mailer\\MailerDeliveryEvent";
    /// `RECEIVED`.
    pub const RECEIVED: &'static str = "received";
    /// `DROPPED`.
    pub const DROPPED: &'static str = "dropped";
    /// `DELIVERED`.
    pub const DELIVERED: &'static str = "delivered";
    /// `DEFERRED`.
    pub const DEFERRED: &'static str = "deferred";
    /// `BOUNCE`.
    pub const BOUNCE: &'static str = "bounce";

    /// `new MailerDeliveryEvent($name, $id, $payload)`.
    pub fn new(name: impl Into<String>, id: impl Into<String>, payload: PhpArray) -> Self {
        Self {
            mailer: AbstractMailerEvent::new(name.into(), id.into(), payload),
            reason: String::new(),
        }
    }

    /// The `AbstractMailerEvent` part.
    pub fn mailer(&self) -> &AbstractMailerEvent {
        &self.mailer
    }

    /// The `AbstractMailerEvent` part, for its setters.
    pub fn mailer_mut(&mut self) -> &mut AbstractMailerEvent {
        &mut self.mailer
    }

    /// `setReason($reason)`.
    pub fn set_reason(&mut self, reason: impl Into<String>) {
        self.reason = reason.into();
    }

    /// `getReason()`.
    pub fn get_reason(&self) -> &str {
        &self.reason
    }

    pub(crate) fn properties(&self, array: &mut PhpArray) {
        self.mailer.properties(array);
        array.insert(
            format!("\0{}\0reason", Self::CLASS).as_str(),
            Value::from(self.reason.as_str()),
        );
    }
}

/// `MailerEngagementEvent`.
#[derive(Clone, Debug, PartialEq)]
pub struct MailerEngagementEvent {
    mailer: AbstractMailerEvent,
}

impl MailerEngagementEvent {
    /// `MailerEngagementEvent::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\RemoteEvent\\Event\\Mailer\\MailerEngagementEvent";
    /// `OPEN`.
    pub const OPEN: &'static str = "open";
    /// `CLICK`.
    pub const CLICK: &'static str = "click";
    /// `SPAM`.
    pub const SPAM: &'static str = "spam";
    /// `UNSUBSCRIBE`.
    pub const UNSUBSCRIBE: &'static str = "unsubscribe";

    /// `new MailerEngagementEvent($name, $id, $payload)`.
    pub fn new(name: impl Into<String>, id: impl Into<String>, payload: PhpArray) -> Self {
        Self {
            mailer: AbstractMailerEvent::new(name.into(), id.into(), payload),
        }
    }

    /// The `AbstractMailerEvent` part.
    pub fn mailer(&self) -> &AbstractMailerEvent {
        &self.mailer
    }

    /// The `AbstractMailerEvent` part, for its setters.
    pub fn mailer_mut(&mut self) -> &mut AbstractMailerEvent {
        &mut self.mailer
    }
}
