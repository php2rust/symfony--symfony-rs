//! Port of Symfony\Component\Messenger\Stamp\RedeliveryStamp.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Stamp/RedeliveryStamp.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use symfony_clock::Clock;
use symfony_clock::php::DateTimeImmutable;

use super::simple::assign;
use super::{StampInterface, private_properties, stamp_instance_of};
use crate::Envelope;
use crate::transport::serialization::classes::{declared, type_error, uninitialized};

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

impl RedeliveryStamp {
    /// The stamp `unserialize()` rebuilds: `int $retryCount`,
    /// `\DateTimeImmutable $redeliveredAt`.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError`, or an `Error` when the data did not set one.
    pub fn from_properties(properties: &PhpArray) -> Result<Self, Thrown> {
        let (mut retry_count, mut redelivered_at) = (None, None);
        for (name, value) in declared(properties, Self::CLASS) {
            match name.as_str() {
                "retryCount" => {
                    retry_count = Some(assign::<i64>(Self::CLASS, "retryCount", &value)?);
                }
                "redeliveredAt" => {
                    let date = match &value {
                        Value::Object(o) => o.downcast_ref::<DateTimeImmutable>().cloned(),
                        _ => None,
                    };
                    redelivered_at = Some(date.ok_or_else(|| {
                        type_error(Self::CLASS, "redeliveredAt", "DateTimeImmutable", &value)
                    })?);
                }
                _ => {}
            }
        }
        Ok(Self {
            retry_count: retry_count.ok_or_else(|| uninitialized(Self::CLASS, "retryCount"))?,
            redelivered_at: redelivered_at
                .ok_or_else(|| uninitialized(Self::CLASS, "redeliveredAt"))?,
        })
    }
}

impl PhpObject for RedeliveryStamp {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn methods(&self) -> Vec<String> {
        crate::stamp::getter_names(self)
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        crate::stamp::call_getter(self, name)
    }

    fn properties(&self) -> PhpArray {
        private_properties(
            Self::CLASS,
            vec![
                (
                    "redeliveredAt",
                    Value::Object(php2rs_compatibility_tools::value::value::new_object(
                        self.redelivered_at.clone(),
                    )),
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
