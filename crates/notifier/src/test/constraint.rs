//! Port of symfony/notifier Test/Constraint: the PHPUnit constraints, and
//! [`Constraint`]: what PHPUnit's `Constraint` asks of these classes
//! (`toString()`, `matches()`, `failureDescription()`); the caller
//! evaluates them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Test/Constraint/NotificationCount.php Test/Constraint/NotificationIsQueued.php Test/Constraint/NotificationSubjectContains.php Test/Constraint/NotificationTransportIsEqual.php

use crate::event::{MessageEvent, NotificationEvents};
use crate::message::MessageInterface;

/// A PHPUnit constraint on a `T`.
pub trait Constraint<T: ?Sized> {
    /// `toString()`.
    fn to_string(&self) -> String;

    /// `matches($other)`.
    fn matches(&self, other: &T) -> bool;

    /// `failureDescription($other)`.
    fn failure_description(&self, other: &T) -> String;
}

/// `final class NotificationCount extends Constraint`.
#[derive(Debug, Clone)]
pub struct NotificationCount {
    expected_value: usize,
    transport: Option<String>,
    queued: bool,
}

impl NotificationCount {
    /// `new NotificationCount($expectedValue, $transport, $queued)`.
    pub fn new(expected_value: usize, transport: Option<&str>, queued: bool) -> Self {
        Self {
            expected_value,
            transport: transport.map(str::to_owned),
            queued,
        }
    }

    fn sent_or_queued(&self) -> &'static str {
        if self.queued { "queued" } else { "sent" }
    }

    fn count_notifications(&self, events: &NotificationEvents) -> usize {
        events
            .get_events(self.transport.as_deref())
            .iter()
            .filter(|event| event.is_queued() == self.queued)
            .count()
    }
}

impl Constraint<NotificationEvents> for NotificationCount {
    fn to_string(&self) -> String {
        // `$this->transport ? ...`: "0" is falsy too.
        let transport = match self.transport.as_deref() {
            None | Some("" | "0") => String::new(),
            Some(transport) => format!("{transport} "),
        };
        format!(
            "{transport}has {} \"{}\" emails",
            self.sent_or_queued(),
            self.expected_value
        )
    }

    fn matches(&self, events: &NotificationEvents) -> bool {
        self.expected_value == self.count_notifications(events)
    }

    fn failure_description(&self, events: &NotificationEvents) -> String {
        format!(
            "the Transport {} ({} {})",
            self.to_string(),
            self.count_notifications(events),
            self.sent_or_queued()
        )
    }
}

/// `final class NotificationIsQueued extends Constraint`.
#[derive(Debug, Clone, Copy, Default)]
pub struct NotificationIsQueued;

impl Constraint<MessageEvent> for NotificationIsQueued {
    fn to_string(&self) -> String {
        "is queued".to_owned()
    }

    fn matches(&self, event: &MessageEvent) -> bool {
        event.is_queued()
    }

    fn failure_description(&self, _event: &MessageEvent) -> String {
        format!("the Notification {}", self.to_string())
    }
}

/// `final class NotificationSubjectContains extends Constraint`.
#[derive(Debug, Clone)]
pub struct NotificationSubjectContains {
    expected_text: String,
}

impl NotificationSubjectContains {
    /// `new NotificationSubjectContains($expectedText)`.
    pub fn new(expected_text: &str) -> Self {
        Self {
            expected_text: expected_text.to_owned(),
        }
    }
}

impl Constraint<dyn MessageInterface> for NotificationSubjectContains {
    fn to_string(&self) -> String {
        format!("contains \"{}\"", self.expected_text)
    }

    fn matches(&self, message: &dyn MessageInterface) -> bool {
        message.subject().contains(&self.expected_text)
    }

    fn failure_description(&self, _message: &dyn MessageInterface) -> String {
        format!("the Notification subject {}", self.to_string())
    }
}

/// `final class NotificationTransportIsEqual extends Constraint`.
#[derive(Debug, Clone)]
pub struct NotificationTransportIsEqual {
    expected_text: Option<String>,
}

impl NotificationTransportIsEqual {
    /// `new NotificationTransportIsEqual($expectedText)`.
    pub fn new(expected_text: Option<&str>) -> Self {
        Self {
            expected_text: expected_text.map(str::to_owned),
        }
    }
}

impl Constraint<dyn MessageInterface> for NotificationTransportIsEqual {
    fn to_string(&self) -> String {
        format!(
            "is \"{}\"",
            self.expected_text.as_deref().unwrap_or_default()
        )
    }

    fn matches(&self, message: &dyn MessageInterface) -> bool {
        message.transport() == self.expected_text
    }

    fn failure_description(&self, _message: &dyn MessageInterface) -> String {
        format!("the Notification transport {}", self.to_string())
    }
}
