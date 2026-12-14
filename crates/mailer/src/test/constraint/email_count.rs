//! Port of Symfony\Component\Mailer\Test\Constraint\EmailCount.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Test/Constraint/EmailCount.php

use super::Constraint;
use crate::event::MessageEvents;

/// `final class EmailCount extends Constraint`.
#[derive(Debug, Clone)]
pub struct EmailCount {
    expected_value: i64,
    transport: Option<String>,
    queued: bool,
}

impl EmailCount {
    /// `new EmailCount($expectedValue, $transport, $queued)`.
    pub fn new(expected_value: i64, transport: Option<&str>, queued: bool) -> Self {
        Self {
            expected_value,
            transport: transport.map(str::to_owned),
            queued,
        }
    }

    /// `countEmails($events)`.
    fn count_emails(&self, events: &MessageEvents) -> i64 {
        let count = events
            .get_events(self.transport.as_deref())
            .into_iter()
            .filter(|event| self.queued == event.is_queued())
            .count();
        i64::try_from(count).unwrap_or(i64::MAX)
    }
}

impl Constraint<MessageEvents> for EmailCount {
    fn to_string(&self) -> String {
        format!(
            "{}has {} \"{}\" emails",
            self.transport
                .as_deref()
                .filter(|t| !t.is_empty() && *t != "0")
                .map_or_else(String::new, |t| format!("{t} ")),
            if self.queued { "queued" } else { "sent" },
            self.expected_value
        )
    }

    fn matches(&self, events: &MessageEvents) -> bool {
        self.expected_value == self.count_emails(events)
    }

    fn failure_description(&self, events: &MessageEvents) -> String {
        format!(
            "the Transport {} ({} {})",
            self.to_string(),
            self.count_emails(events),
            if self.queued { "queued" } else { "sent" }
        )
    }
}
