//! `Style\Align`: horizontal alignment of a widget in its parent.
//!
//! Upstream: symfony/tui Style/Align.php

/// `Align`: horizontal alignment of a widget in its parent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Align {
    /// `Align::Left`.
    Left,
    /// `Align::Center`.
    Center,
    /// `Align::Right`.
    Right,
}

impl Align {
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
