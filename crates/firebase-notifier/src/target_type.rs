//! Port of Symfony\Component\Notifier\Bridge\Firebase\TargetType.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/firebase-notifier TargetType.php

/// `enum TargetType: string`: what the target of a message is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TargetType {
    /// `TargetType::Topic`.
    #[default]
    Topic,
    /// `TargetType::Token`.
    Token,
    /// `TargetType::Condition`.
    Condition,
}

impl TargetType {
    /// `$this->value`.
    #[must_use]
    pub const fn value(self) -> &'static str {
        match self {
            Self::Topic => "topic",
            Self::Token => "token",
            Self::Condition => "condition",
        }
    }
}
