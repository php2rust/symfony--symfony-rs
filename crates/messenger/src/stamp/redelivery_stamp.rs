//! Port of Symfony\Component\Messenger\Stamp\RedeliveryStamp.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Stamp/RedeliveryStamp.php

use php_value::{PhpArray, PhpObject, Value};
use symfony_clock::Clock;
use symfony_clock::php::DateTimeImmutable;

use super::{StampInterface, private_properties, stamp_instance_of};
use crate::Envelope;

/// How many times the message was retried, and when it was last.
#[derive(Debug, Clone)]
pub struct RedeliveryStamp {
    retry_count: i64,
    redelivered_at: DateTimeImmutable,
}

impl RedeliveryStamp {
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\Stamp\\RedeliveryStamp";

    /// `new RedeliveryStamp($retryCount, $redeliveredAt)`: now (the global
    /// clock) when no date is given.
    pub fn new(retry_count: i64, redelivered_at: Option<DateTimeImmutable>) -> Self {
        Self {
            retry_count,
            redelivered_at: redelivered_at.unwrap_or_else(|| Clock::get().now()),
        }
    }

    /// `RedeliveryStamp::getRetryCountFromEnvelope($envelope)`.
    pub fn get_retry_count_from_envelope(envelope: &Envelope) -> i64 {
        envelope
            .last_of::<Self>(Self::CLASS)
            .map_or(0, |stamp| stamp.retry_count)
    }

    /// `getRetryCount()`.
    pub const fn get_retry_count(&self) -> i64 {
        self.retry_count
    }

    /// `getRedeliveredAt()`.
    pub const fn get_redelivered_at(&self) -> &DateTimeImmutable {
        &self.redelivered_at
    }
}

impl PhpObject for RedeliveryStamp {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        private_properties(
            Self::CLASS,
            vec![
                (
                    "redeliveredAt",
                    Value::Object(php_value::value::new_object(self.redelivered_at.clone())),
                ),
                ("retryCount", Value::Int(self.retry_count)),
            ],
        )
    }

    fn instance_of(&self, class: &str) -> bool {
        stamp_instance_of(class, false)
    }
}

impl StampInterface for RedeliveryStamp {}
