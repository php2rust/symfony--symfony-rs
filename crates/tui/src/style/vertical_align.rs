//! `Style\VerticalAlign`: vertical alignment of content.
//!
//! Upstream: symfony/tui Style/VerticalAlign.php

/// `VerticalAlign`: vertical alignment of content.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VerticalAlign {
    /// `VerticalAlign::Top`.
    Top,
    /// `VerticalAlign::Center`.
    Center,
    /// `VerticalAlign::Bottom`.
    Bottom,
}

impl VerticalAlign {
    /// Every case, in declaration order (`cases()`).
    pub const CASES: &[Self] = &[Self::Top, Self::Center, Self::Bottom];

    /// The backed value (`->value`).
    pub fn value(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Center => "center",
            Self::Bottom => "bottom",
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
