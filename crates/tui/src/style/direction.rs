//! `Style\Direction`: the direction a container lays its children out.
//!
//! Upstream: symfony/tui Style/Direction.php

/// `Direction`: the direction a container lays its children out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    /// `Direction::Vertical`.
    Vertical,
    /// `Direction::Horizontal`.
    Horizontal,
}

impl Direction {
    /// Every case, in declaration order (`cases()`).
    pub const CASES: &[Self] = &[Self::Vertical, Self::Horizontal];

    /// The backed value (`->value`).
    pub fn value(self) -> &'static str {
        match self {
            Self::Vertical => "vertical",
            Self::Horizontal => "horizontal",
        }
    }

    /// `tryFrom()`.
    pub fn try_from(value: &str) -> Option<Self> {
        Self::CASES
            .iter()
            .copied()
            .find(|case| case.value() == value)
    }
}
