//! Port of Symfony\Component\Notifier\Bridge\SmsProxima\SmsProximaOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/sms-proxima-notifier SmsProximaOptions.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_notifier::message::MessageOptionsInterface;

/// `final class SmsProximaOptions implements MessageOptionsInterface`: the
/// options of the SMS Proxima API (<https://sms-proxima.com/api-sms>).
#[derive(Debug, Clone, Default)]
pub struct SmsProximaOptions {
    options: PhpArray,
}

impl SmsProximaOptions {
    /// `SmsProximaOptions::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\SmsProxima\\SmsProximaOptions";

    fn set(mut self, key: &str, value: Value) -> Self {
        self.options.insert(key, value);
        self
    }

    /// Send in sandbox mode: the SMS is validated but not delivered, and no
    /// credits are deducted.
    #[must_use]
    pub fn sandbox(self, sandbox: bool) -> Self {
        self.set("sandbox", Value::Int(i64::from(sandbox)))
    }

    /// Schedule the SMS for a future date and time, in the format `Y-m-d
    /// H:i` (for example `2026-12-25 10:00`).
    #[must_use]
    pub fn time_to_send(self, date_time: &str) -> Self {
        self.set("timeToSend", Value::from(date_time))
    }

    /// The idempotency key that prevents duplicate sends (a UUID v4 is
    /// recommended).
    #[must_use]
    pub fn idempotency_key(self, key: &str) -> Self {
        self.set("idempotencyKey", Value::from(key))
    }

    /// Include the STOP mention of marketing messages (default: true). Set
    /// it to false only for transactional or service messages.
    #[must_use]
    pub fn stop(self, stop: bool) -> Self {
        self.set("stop", Value::Int(i64::from(stop)))
    }
}

impl MessageOptionsInterface for SmsProximaOptions {
    fn to_array(&self) -> PhpArray {
        self.options.clone()
    }

    fn recipient_id(&self) -> Option<String> {
        None
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}
