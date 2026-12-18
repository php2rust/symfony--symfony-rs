//! Port of Symfony\Component\Notifier\Bridge\Smsbox\Enum\Day.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/smsbox-notifier Enum/Day.php

/// `enum Day: int`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Day {
    /// `case Monday = 1`.
    Monday,
    /// `case Tuesday = 2`.
    Tuesday,
    /// `case Wednesday = 3`.
    Wednesday,
    /// `case Thursday = 4`.
    Thursday,
    /// `case Friday = 5`.
    Friday,
    /// `case Saturday = 6`.
    Saturday,
    /// `case Sunday = 7`.
    Sunday,
}

impl Day {
    /// `->value`.
    #[must_use]
    pub const fn value(self) -> i64 {
        match self {
            Self::Monday => 1,
            Self::Tuesday => 2,
            Self::Wednesday => 3,
            Self::Thursday => 4,
            Self::Friday => 5,
            Self::Saturday => 6,
            Self::Sunday => 7,
        }
    }

    /// `isBeforeOrEqualTo($day)`: upstream compares with `<`, so a day
    /// is not "before or equal to" itself.
    #[must_use]
    pub const fn is_before_or_equal_to(self, day: Self) -> bool {
        self.value() < day.value()
    }
}
