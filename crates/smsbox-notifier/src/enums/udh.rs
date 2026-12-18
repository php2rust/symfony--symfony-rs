//! Port of Symfony\Component\Notifier\Bridge\Smsbox\Enum\Udh.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/smsbox-notifier Enum/Udh.php

/// `enum Udh: int`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Udh {
    /// `case DisabledConcat = 0`.
    DisabledConcat,
    /// `case SixBytes = 1`.
    SixBytes,
    /// `case SevenBytes = 2`.
    SevenBytes,
}

impl Udh {
    /// `->value`.
    #[must_use]
    pub const fn value(self) -> i64 {
        match self {
            Self::DisabledConcat => 0,
            Self::SixBytes => 1,
            Self::SevenBytes => 2,
        }
    }
}
