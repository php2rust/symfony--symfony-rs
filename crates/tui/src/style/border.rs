//! Port of `Symfony\Component\Tui\Style\Border`: per-side border widths,
//! with a pattern and a color.
//!
//! Upstream: symfony/tui Style/Border.php

use crate::exception::{Exception, Result};
use crate::style::border_pattern::{self, BorderPattern};
use crate::style::{Color, ColorValue, Style};

/// What the pattern arguments take: a pattern, or a pattern's name.
#[derive(Clone, Debug, PartialEq, Eq)]
#[expect(
    clippy::large_enum_variant,
    reason = "the union type of a PHP argument, built once per call"
)]
pub enum PatternValue {
    /// A pattern, taken as is.
    Pattern(BorderPattern),
    /// A name for [`BorderPattern::from_name`].
    Name(String),
}

impl From<BorderPattern> for PatternValue {
    fn from(pattern: BorderPattern) -> Self {
        Self::Pattern(pattern)
    }
}

impl From<&str> for PatternValue {
    fn from(name: &str) -> Self {
        Self::Name(name.to_owned())
    }
}

/// `Border`: immutable per-side border widths, a pattern and an optional
/// color.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Border {
    /// `->top`.
    pub top: i64,
    /// `->right`.
    pub right: i64,
    /// `->bottom`.
    pub bottom: i64,
    /// `->left`.
    pub left: i64,
    /// `->pattern`.
    pub pattern: BorderPattern,
    /// `->color`.
    pub color: Option<Color>,
}

impl Border {
    /// `new Border($top, $right, $bottom, $left, $pattern, $color)`:
    /// negative widths become 0; no pattern means `normal`.
    pub fn new(
        top: i64,
        right: i64,
        bottom: i64,
        left: i64,
        pattern: Option<PatternValue>,
        color: Option<ColorValue>,
    ) -> Result<Self> {
        Ok(Self {
            top: top.max(0),
            right: right.max(0),
            bottom: bottom.max(0),
            left: left.max(0),
            pattern: normalize_pattern(pattern)?,
            color: color.map(Color::from_value).transpose()?,
        })
    }

    /// `Border::from($border, $pattern, $color)` with a border: the border,
    /// or a copy with the given pattern or color.
    pub fn from_border(
        border: &Self,
        pattern: Option<PatternValue>,
        color: Option<ColorValue>,
    ) -> Result<Self> {
        if pattern.is_none() && color.is_none() {
            return Ok(border.clone());
        }

        Self::new(
            border.top,
            border.right,
            border.bottom,
            border.left,
            Some(pattern.unwrap_or_else(|| PatternValue::Pattern(border.pattern.clone()))),
            color.or_else(|| border.color.clone().map(ColorValue::Color)),
        )
    }

    /// `Border::from([...], $pattern, $color)`: CSS shorthand of 1 to 4
    /// widths.
    pub fn from_array(
        border: &[i64],
        pattern: Option<PatternValue>,
        color: Option<ColorValue>,
    ) -> Result<Self> {
        match *border {
            [all] => Self::new(all, all, all, all, pattern, color),
            [y, x] => Self::new(y, x, y, x, pattern, color),
            [top, x, bottom] => Self::new(top, x, bottom, x, pattern, color),
            [top, right, bottom, left] => Self::new(top, right, bottom, left, pattern, color),
            _ => Err(Exception::InvalidArgument(
                "Border array must have 1, 2, 3, or 4 elements.".to_owned(),
            )),
        }
    }

    /// `Border::all($value, $pattern, $color)`.
    pub fn all(
        value: i64,
        pattern: Option<PatternValue>,
        color: Option<ColorValue>,
    ) -> Result<Self> {
        Self::new(value, value, value, value, pattern, color)
    }

    /// `Border::xy($x, $y, $pattern, $color)`.
    pub fn xy(
        x: i64,
        y: i64,
        pattern: Option<PatternValue>,
        color: Option<ColorValue>,
    ) -> Result<Self> {
        Self::new(y, x, y, x, pattern, color)
    }

    /// `getHorizontal()`: left + right.
    pub fn get_horizontal(&self) -> i64 {
        self.left + self.right
    }

    /// `getVertical()`: top + bottom.
    pub fn get_vertical(&self) -> i64 {
        self.top + self.bottom
    }

    /// `withPattern($pattern)`.
    pub fn with_pattern(&self, pattern: Option<PatternValue>) -> Result<Self> {
        Ok(Self {
            pattern: normalize_pattern(pattern)?,
            ..self.clone()
        })
    }

    /// `withColor($color)`.
    pub fn with_color(&self, color: Option<ColorValue>) -> Result<Self> {
        Ok(Self {
            color: color.map(Color::from_value).transpose()?,
            ..self.clone()
        })
    }

    /// `wrapLines($innerLines, $innerWidth, $innerStyle, $outerStyle)`:
    /// the lines with the border drawn around them.
    pub fn wrap_lines(
        &self,
        inner_lines: &[Vec<u8>],
        inner_width: i64,
        inner_style: &Style,
        outer_style: Option<&Style>,
    ) -> Vec<Vec<u8>> {
        let pattern = &self.pattern;
        let chars = pattern.get_chars();
        let strategies = pattern.get_strategies();
        let default_style = Style::new();
        let outer_style = outer_style.unwrap_or(&default_style);
        let border_color = self.color.as_ref().or_else(|| inner_style.get_color());

        let segment = |char: &str, width: i64, strategy: i64| -> String {
            let char = if char.is_empty() { " " } else { char };
            pattern.apply_border_segment(
                &char.repeat(usize::try_from(width).unwrap_or(0)),
                strategy,
                outer_style,
                inner_style,
                border_color,
            )
        };
        let row = |r: usize| -> Vec<u8> {
            let left = if self.left > 0 {
                segment(&chars[r][0], self.left, strategies[r][0])
            } else {
                String::new()
            };
            let middle = segment(&chars[r][1], inner_width, strategies[r][1]);
            let right = if self.right > 0 {
                segment(&chars[r][2], self.right, strategies[r][2])
            } else {
                String::new()
            };
            format!("{left}{middle}{right}").into_bytes()
        };

        let mut lines = Vec::new();
        for _ in 0..self.top {
            lines.push(row(0));
        }

        let left_segment = if self.left > 0 {
            segment(&chars[1][0], self.left, strategies[1][0])
        } else {
            String::new()
        };
        let right_segment = if self.right > 0 {
            segment(&chars[1][2], self.right, strategies[1][2])
        } else {
            String::new()
        };
        for line in inner_lines {
            let mut wrapped = left_segment.clone().into_bytes();
            wrapped.extend_from_slice(line);
            wrapped.extend_from_slice(right_segment.as_bytes());
            lines.push(wrapped);
        }

        for _ in 0..self.bottom {
            lines.push(row(2));
        }

        lines
    }
}

fn normalize_pattern(pattern: Option<PatternValue>) -> Result<BorderPattern> {
    match pattern {
        Some(PatternValue::Pattern(pattern)) => Ok(pattern),
        Some(PatternValue::Name(name)) => BorderPattern::from_name(&name),
        None => BorderPattern::from_name(border_pattern::NORMAL),
    }
}
