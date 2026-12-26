//! `SignatureFormat`.
//!
//! Upstream: symfony/webhook Server/SignatureFormat.php

/// The signature scheme a webhook sender emits and a receiver requires.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SignatureFormat {
    /// Symfony's historical `<algo>=<hex>` signature, over the event name,
    /// the id and the body.
    ///
    /// The event name travels in the `Webhook-Event` header, which the
    /// signature covers.
    #[default]
    Legacy,
    /// The Standard Webhooks `v1,<base64>` signature, over the id, the
    /// timestamp and the body (<https://www.standardwebhooks.com/>).
    ///
    /// The signature covers no header, so the event name travels in the
    /// payload's `type` key and the `Webhook-Event` header is not sent at
    /// all.
    Standard,
    /// Both signatures, space separated, with the event name in both the
    /// header and the payload.
    ///
    /// Meant for a migration window: a receiver accepts either, and only the
    /// Standard Webhooks entry bounds replays.
    Transitional,
}

impl SignatureFormat {
    /// `SignatureFormat::cases()`.
    pub const CASES: [Self; 3] = [Self::Legacy, Self::Standard, Self::Transitional];

    /// `$format->value`.
    pub const fn value(self) -> &'static str {
        match self {
            Self::Legacy => "legacy",
            Self::Standard => "standard",
            Self::Transitional => "transitional",
        }
    }

    /// `SignatureFormat::tryFrom($value)`.
    pub fn try_from_value(value: &str) -> Option<Self> {
        Self::CASES
            .into_iter()
            .find(|format| format.value() == value)
    }
}
