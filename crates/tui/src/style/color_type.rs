//! `Style\ColorType`: how a [`Color`](super::Color) is given.
//!
//! Upstream: symfony/tui Style/ColorType.php

/// `ColorType`: how a color is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ColorType {
    /// A basic ANSI color name (`red`, `bright_blue`, ...).
    Named,
    /// A 256-color palette index.
    Palette,
    /// A 24-bit color, as six hex digits.
    Hex,
}
