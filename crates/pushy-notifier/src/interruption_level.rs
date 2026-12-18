//! Port of Symfony\Component\Notifier\Bridge\Pushy\Enum\InterruptionLevel.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/pushy-notifier Enum/InterruptionLevel.php

/// `enum InterruptionLevel: string`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InterruptionLevel {
    /// `InterruptionLevel::ACTIVE`.
    Active,
    /// `InterruptionLevel::CRITICAL`.
    Critical,
    /// `InterruptionLevel::PASSIVE`.
    Passive,
    /// `InterruptionLevel::TIME_SENSITIVE`.
    TimeSensitive,
}

impl InterruptionLevel {
    /// The case's `value`.
    #[must_use]
    pub const fn value(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Critical => "critical",
            Self::Passive => "passive",
            Self::TimeSensitive => "time-sensitive",
        }
    }
}
