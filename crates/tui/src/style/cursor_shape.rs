//! `Style\CursorShape`: the hardware cursor's shape, as a DECSCUSR
//! parameter.
//!
//! Upstream: symfony/tui Style/CursorShape.php

/// `CursorShape`: the hardware cursor's shape (a DECSCUSR parameter).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CursorShape {
    /// `CursorShape::Block` (1).
    #[default]
    Block,
    /// `CursorShape::Underline` (3).
    Underline,
    /// `CursorShape::Bar` (5).
    Bar,
}

impl CursorShape {
    /// Every case, in declaration order (`cases()`).
    pub const CASES: &[Self] = &[Self::Block, Self::Underline, Self::Bar];

    /// The backed value (`->value`).
    pub fn value(self) -> i64 {
        match self {
            Self::Block => 1,
            Self::Underline => 3,
            Self::Bar => 5,
        }
    }

    /// `tryFrom()`.
    pub fn try_from(value: i64) -> Option<Self> {
        Self::CASES
            .iter()
            .copied()
            .find(|case| case.value() == value)
    }
}
