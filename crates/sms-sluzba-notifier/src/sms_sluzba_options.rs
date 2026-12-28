//! Port of Symfony\Component\Notifier\Bridge\SmsSluzba\SmsSluzbaOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/sms-sluzba-notifier SmsSluzbaOptions.php

use php2rs_compatibility_tools::date::DateTimeZone;
use php2rs_compatibility_tools::date::object::DateTime;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::{Error, Result};

/// `final class SmsSluzbaOptions implements MessageOptionsInterface`.
#[derive(Debug, Clone, Default)]
pub struct SmsSluzbaOptions {
    options: PhpArray,
}

impl SmsSluzbaOptions {
    /// `SmsSluzbaOptions::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\SmsSluzba\\SmsSluzbaOptions";

    /// `new SmsSluzbaOptions($options)`.
    #[must_use]
    pub const fn new(options: PhpArray) -> Self {
        Self { options }
    }

    /// `sendAt($sendAt)`: moves `$sendAt` to the Europe/Prague time zone,
    /// as PHP does.
    ///
    /// # Errors
    ///
    /// When the time zone database has no Europe/Prague.
    pub fn send_at(mut self, send_at: &DateTime) -> Result<Self> {
        let zone = DateTimeZone::new("Europe/Prague").map_err(|e| Error::runtime(e.to_string()))?;
        send_at.set_timezone(&zone);

        self.options.insert(
            "send_at",
            Value::from(send_at.get().format("YmdHis").as_str()),
        );
        Ok(self)
    }
}

impl MessageOptionsInterface for SmsSluzbaOptions {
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
