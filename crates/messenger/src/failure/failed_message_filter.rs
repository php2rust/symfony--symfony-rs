//! Port of Symfony\Component\Messenger\Failure\FailedMessageFilter.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Failure/FailedMessageFilter.php

use symfony_clock::php::DateTimeImmutable;

use crate::Envelope;
use crate::stamp::RedeliveryStamp;

/// `FailedMessageFilter` (final): selects failed messages by class name
/// and by the time they failed. Both bounds are inclusive.
#[derive(Debug, Clone, Default)]
pub struct FailedMessageFilter {
    pub class: Option<String>,
    pub failed_after: Option<DateTimeImmutable>,
    pub failed_before: Option<DateTimeImmutable>,
}

impl FailedMessageFilter {
    /// `new FailedMessageFilter($class, $failedAfter, $failedBefore)`.
    pub const fn new(
        class: Option<String>,
        failed_after: Option<DateTimeImmutable>,
        failed_before: Option<DateTimeImmutable>,
    ) -> Self {
        Self {
            class,
            failed_after,
            failed_before,
        }
    }

    /// `isEmpty()`.
    pub const fn is_empty(&self) -> bool {
        self.class.is_none() && self.failed_after.is_none() && self.failed_before.is_none()
    }

    /// `matches($envelope)`.
    pub fn matches(&self, envelope: &Envelope) -> bool {
        if self
            .class
            .as_ref()
            .is_some_and(|class| class != envelope.message_class())
        {
            return false;
        }

        if self.failed_after.is_none() && self.failed_before.is_none() {
            return true;
        }

        // messages that were never redelivered have no known failure time, so no time window can select them
        let Some(stamp) = envelope.last_of::<RedeliveryStamp>(RedeliveryStamp::CLASS) else {
            return false;
        };
        let instant = |date: &DateTimeImmutable| (date.get_timestamp(), date.get_microsecond());
        let failed_at = instant(stamp.get_redelivered_at());

        self.failed_after
            .as_ref()
            .is_none_or(|after| failed_at >= instant(after))
            && self
                .failed_before
                .as_ref()
                .is_none_or(|before| failed_at <= instant(before))
    }
}
