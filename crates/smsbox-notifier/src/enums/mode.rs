//! Port of Symfony\Component\Notifier\Bridge\Smsbox\Enum\Mode.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/smsbox-notifier Enum/Mode.php

use symfony_notifier::Result;

/// `enum Mode: string`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// `case Standard = 'Standard'`.
    Standard,
    /// `case Expert = 'Expert'`.
    Expert,
    /// `case Response = 'Reponse'` (the API's own spelling).
    Response,
}

impl Mode {
    /// `->value`.
    #[must_use]
    pub const fn value(self) -> &'static str {
        match self {
            Self::Standard => "Standard",
            Self::Expert => "Expert",
            Self::Response => "Reponse",
        }
    }

    /// `Mode::from($value)`.
    ///
    /// # Errors
    ///
    /// PHP's `ValueError` for an unknown value.
    pub fn from_value(value: &str) -> Result<Self> {
        match value {
            "Standard" => Ok(Self::Standard),
            "Expert" => Ok(Self::Expert),
            "Reponse" => Ok(Self::Response),
            _ => Err(super::not_a_backing_string(value, "Mode")),
        }
    }
}
