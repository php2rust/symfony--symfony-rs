//! `Symfony\Component\Tui\Widget\TabPosition`.
//!
//! Upstream: symfony/tui Widget/TabPosition.php

/// Position of tab headers relative to their content.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TabPosition {
    /// `TabPosition::Top`.
    #[default]
    Top,
    /// `TabPosition::Bottom`.
    Bottom,
    /// `TabPosition::Left`.
    Left,
    /// `TabPosition::Right`.
    Right,
}

impl TabPosition {
    /// `cases()`.
    pub const CASES: [Self; 4] = [Self::Top, Self::Bottom, Self::Left, Self::Right];

    /// `$position->value`.
    #[must_use]
    pub const fn value(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Bottom => "bottom",
            Self::Left => "left",
            Self::Right => "right",
        }
    }
}
