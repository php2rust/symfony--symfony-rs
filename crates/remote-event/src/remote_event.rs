//! `RemoteEvent`, and [`Event`]: a `RemoteEvent` or one of its
//! subclasses, as the parsers, converters and consumers pass them.
//!
//! Upstream: symfony/remote-event RemoteEvent.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};

use crate::event::{AbstractMailerEvent, MailerDeliveryEvent, MailerEngagementEvent, SmsEvent};

/// `RemoteEvent`.
#[derive(Clone, Debug, PartialEq)]
pub struct RemoteEvent {
    name: String,
    id: String,
    payload: PhpArray,
}

impl RemoteEvent {
    /// `RemoteEvent::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\RemoteEvent\\RemoteEvent";

    /// `new RemoteEvent($name, $id, $payload)`.
    pub fn new(name: impl Into<String>, id: impl Into<String>, payload: PhpArray) -> Self {
        Self {
            name: name.into(),
            id: id.into(),
            payload,
        }
    }

    /// `getName()`.
    pub fn get_name(&self) -> &str {
        &self.name
    }

    /// `getId()`.
    pub fn get_id(&self) -> &str {
        &self.id
    }

    /// `getPayload()`.
    pub fn get_payload(&self) -> &PhpArray {
        &self.payload
    }

    /// The private properties, as `(array)` casts give them.
    pub(crate) fn properties(&self, array: &mut PhpArray) {
        let class = Self::CLASS;
        array.insert(
            format!("\0{class}\0name").as_str(),
            Value::from(self.name.as_str()),
        );
        array.insert(
            format!("\0{class}\0id").as_str(),
            Value::from(self.id.as_str()),
        );
        array.insert(
            format!("\0{class}\0payload").as_str(),
            Value::Array(self.payload.clone()),
        );
    }
}

/// A `RemoteEvent` instance: the class itself or one of its subclasses.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// `RemoteEvent`.
    Remote(RemoteEvent),
    /// `Event\Mailer\MailerDeliveryEvent`.
    MailerDelivery(MailerDeliveryEvent),
    /// `Event\Mailer\MailerEngagementEvent`.
    MailerEngagement(MailerEngagementEvent),
    /// `Event\Sms\SmsEvent`.
    Sms(SmsEvent),
}

impl Event {
    /// The `RemoteEvent` part.
    pub fn remote_event(&self) -> &RemoteEvent {
        match self {
            Self::Remote(event) => event,
            Self::MailerDelivery(event) => event.mailer().remote_event(),
            Self::MailerEngagement(event) => event.mailer().remote_event(),
            Self::Sms(event) => event.remote_event(),
        }
    }

    /// The `AbstractMailerEvent` part of a mailer event.
    pub fn mailer(&self) -> Option<&AbstractMailerEvent> {
        match self {
            Self::MailerDelivery(event) => Some(event.mailer()),
            Self::MailerEngagement(event) => Some(event.mailer()),
            Self::Remote(_) | Self::Sms(_) => None,
        }
    }

    /// The `AbstractMailerEvent` part of a mailer event, for its setters.
    pub fn mailer_mut(&mut self) -> Option<&mut AbstractMailerEvent> {
        match self {
            Self::MailerDelivery(event) => Some(event.mailer_mut()),
            Self::MailerEngagement(event) => Some(event.mailer_mut()),
            Self::Remote(_) | Self::Sms(_) => None,
        }
    }

    /// `$event::class`.
    pub fn class(&self) -> &'static str {
        match self {
            Self::Remote(_) => RemoteEvent::CLASS,
            Self::MailerDelivery(_) => MailerDeliveryEvent::CLASS,
            Self::MailerEngagement(_) => MailerEngagementEvent::CLASS,
            Self::Sms(_) => SmsEvent::CLASS,
        }
    }

    /// `getName()`.
    pub fn get_name(&self) -> &str {
        self.remote_event().get_name()
    }

    /// `getId()`.
    pub fn get_id(&self) -> &str {
        self.remote_event().get_id()
    }

    /// `getPayload()`.
    pub fn get_payload(&self) -> &PhpArray {
        self.remote_event().get_payload()
    }
}

impl From<RemoteEvent> for Event {
    fn from(event: RemoteEvent) -> Self {
        Self::Remote(event)
    }
}

impl From<MailerDeliveryEvent> for Event {
    fn from(event: MailerDeliveryEvent) -> Self {
        Self::MailerDelivery(event)
    }
}

impl From<MailerEngagementEvent> for Event {
    fn from(event: MailerEngagementEvent) -> Self {
        Self::MailerEngagement(event)
    }
}

impl From<SmsEvent> for Event {
    fn from(event: SmsEvent) -> Self {
        Self::Sms(event)
    }
}

impl PhpObject for Event {
    fn class(&self) -> &str {
        Self::class(self)
    }

    fn properties(&self) -> PhpArray {
        let mut array = PhpArray::new();
        self.remote_event().properties(&mut array);
        match self {
            Self::Remote(_) => {}
            Self::MailerDelivery(event) => event.properties(&mut array),
            Self::MailerEngagement(event) => event.mailer().properties(&mut array),
            Self::Sms(event) => event.properties(&mut array),
        }
        array
    }
}
