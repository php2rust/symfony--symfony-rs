//! Port of Symfony\Component\Notifier\Bridge\Lox24\Type.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/lox24-notifier Type.php

/// `enum Type: string`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Type {
    /// `Type::Sms` (`sms`).
    Sms,
    /// `Type::Voice` (`voice`).
    Voice,
}

impl Type {
    /// `$type->value`.
    #[must_use]
    pub const fn value(self) -> &'static str {
        match self {
            Self::Sms => "sms",
            Self::Voice => "voice",
        }
    }

    /// `Type::tryFrom($value)` (`Type::from()` throws a `ValueError` for
    /// `None`).
    #[must_use]
    pub fn try_from(value: &str) -> Option<Self> {
        match value {
            "sms" => Some(Self::Sms),
            "voice" => Some(Self::Voice),
            _ => None,
        }
    }

    /// `getServiceCode()`.
    #[must_use]
    pub const fn get_service_code(self) -> &'static str {
        match self {
            Self::Sms => "direct",
            Self::Voice => "text2speech",
        }
    }
}
