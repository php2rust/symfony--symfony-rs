//! Port of Symfony\Component\Notifier\Bridge\SmsFactor\SmsFactorPushType.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/sms-factor-notifier SmsFactorPushType.php

/// `enum SmsFactorPushType: string`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmsFactorPushType {
    /// `case Alert = 'alert'`.
    Alert,
    /// `case Marketing = 'marketing'`.
    Marketing,
}

impl SmsFactorPushType {
    /// `->value`.
    #[must_use]
    pub const fn value(self) -> &'static str {
        match self {
            Self::Alert => "alert",
            Self::Marketing => "marketing",
        }
    }

    /// `SmsFactorPushType::tryFrom($value)`.
    #[must_use]
    pub fn try_from_value(value: &str) -> Option<Self> {
        match value {
            "alert" => Some(Self::Alert),
            "marketing" => Some(Self::Marketing),
            _ => None,
        }
    }
}
