//! Port of Symfony\Component\Notifier\Bridge\Smsbox\Enum\Strategy.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/smsbox-notifier Enum/Strategy.php

use php2rs_compatibility_tools::value::Value;
use symfony_notifier::Result;

/// `enum Strategy: int`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strategy {
    /// `case Private = 1`.
    Private,
    /// `case Notification = 2`.
    Notification,
    /// `case NotMarketingGroup = 3`.
    NotMarketingGroup,
    /// `case Marketing = 4`.
    Marketing,
}

impl Strategy {
    /// `->value`.
    #[must_use]
    pub const fn value(self) -> i64 {
        match self {
            Self::Private => 1,
            Self::Notification => 2,
            Self::NotMarketingGroup => 3,
            Self::Marketing => 4,
        }
    }

    /// `Strategy::from($value)`, with PHP's coercion of a numeric string.
    ///
    /// # Errors
    ///
    /// PHP's `ValueError` for an unknown value, `TypeError` for a
    /// string that is not an int.
    pub fn from_value(value: &Value) -> Result<Self> {
        match super::int_arg(value) {
            Some(1) => Ok(Self::Private),
            Some(2) => Ok(Self::Notification),
            Some(3) => Ok(Self::NotMarketingGroup),
            Some(4) => Ok(Self::Marketing),
            Some(int) => Err(super::not_a_backing_int(&Value::Int(int), "Strategy")),
            None => Err(super::not_a_backing_int(value, "Strategy")),
        }
    }
}
