//! `Style\TextAlign`: horizontal alignment of text inside a widget.
//!
//! Upstream: symfony/tui Style/TextAlign.php

/// `TextAlign`: horizontal alignment of text inside a widget.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextAlign {
    /// `TextAlign::Left`.
    Left,
    /// `TextAlign::Center`.
    Center,
    /// `TextAlign::Right`.
    Right,
}

impl TextAlign {
    /// Every case, in declaration order (`cases()`).
    pub const CASES: &[Self] = &[Self::Left, Self::Center, Self::Right];

    /// The backed value (`->value`).
    pub fn value(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Center => "center",
            Self::Right => "right",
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
