//! Port of `Symfony\Component\Tui\Style\Padding`: the space between a
//! widget's border and its content, per side.
//!
//! Upstream: symfony/tui Style/Padding.php

use crate::exception::{Exception, Result};

/// `Padding`: immutable per-side padding, never negative.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Padding {
    /// `->top`.
    pub top: i64,
    /// `->right`.
    pub right: i64,
    /// `->bottom`.
    pub bottom: i64,
    /// `->left`.
    pub left: i64,
}

impl Padding {
    /// `new Padding($top, $right, $bottom, $left)`: negative values become 0.
    pub fn new(top: i64, right: i64, bottom: i64, left: i64) -> Self {
        Self {
            top: top.max(0),
            right: right.max(0),
            bottom: bottom.max(0),
            left: left.max(0),
        }
    }

    /// `Padding::from([...])`: CSS shorthand of 1 to 4 values (all; y, x;
    /// top, x, bottom; top, right, bottom, left).
    pub fn from_array(padding: &[i64]) -> Result<Self> {
        match *padding {
            [all] => Ok(Self::new(all, all, all, all)),
            [y, x] => Ok(Self::new(y, x, y, x)),
            [top, x, bottom] => Ok(Self::new(top, x, bottom, x)),
            [top, right, bottom, left] => Ok(Self::new(top, right, bottom, left)),
            _ => Err(Exception::InvalidArgument(
                "Padding array must have 1, 2, 3, or 4 elements.".to_owned(),
            )),
        }
    }

    /// `Padding::all($value)`.
    pub fn all(value: i64) -> Self {
        Self::new(value, value, value, value)
    }

    /// `Padding::xy($x, $y = 0)`.
    pub fn xy(x: i64, y: i64) -> Self {
        Self::new(y, x, y, x)
    }

    /// `getHorizontal()`: left + right.
    pub fn get_horizontal(&self) -> i64 {
        self.left + self.right
    }

    /// `getVertical()`: top + bottom.
    pub fn get_vertical(&self) -> i64 {
        self.top + self.bottom
    }
}
