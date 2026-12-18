//! Port of `Symfony\Component\Tui\Style\BorderPattern`: the characters of a
//! border and how each is colored.
//!
//! Strategies: 0 colors a segment with the border color on the inner
//! background; 1 on the outer background; 2 and 3 draw it in reverse video,
//! over the outer (2) or inner (3) background, for block characters that
//! fill part of a cell.
//!
//! Upstream: symfony/tui Style/BorderPattern.php

use crate::exception::{Exception, Result};
use crate::style::{Color, Style};

/// `BorderPattern::NONE`.
pub const NONE: &str = "none";
/// `BorderPattern::NORMAL`.
pub const NORMAL: &str = "normal";
/// `BorderPattern::ROUNDED`.
pub const ROUNDED: &str = "rounded";
/// `BorderPattern::DOUBLE`.
pub const DOUBLE: &str = "double";
/// `BorderPattern::TALL`.
pub const TALL: &str = "tall";
/// `BorderPattern::WIDE`.
pub const WIDE: &str = "wide";
/// `BorderPattern::TALL_MEDIUM`.
pub const TALL_MEDIUM: &str = "tall-medium";
/// `BorderPattern::WIDE_MEDIUM`.
pub const WIDE_MEDIUM: &str = "wide-medium";
/// `BorderPattern::TALL_LARGE`.
pub const TALL_LARGE: &str = "tall-large";
/// `BorderPattern::WIDE_LARGE`.
pub const WIDE_LARGE: &str = "wide-large";

/// The 3×3 characters of a pattern: rows top, middle, bottom; columns
/// left, middle, right.
pub type Chars = [[String; 3]; 3];
/// The 3×3 coloring strategies, laid out as [`Chars`].
pub type Strategies = [[i64; 3]; 3];

/// `BorderPattern`: immutable border characters and strategies.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[must_use]
pub struct BorderPattern {
    chars: Chars,
    strategies: Strategies,
}

impl Default for BorderPattern {
    /// `new BorderPattern()`: no characters (the `none` pattern).
    fn default() -> Self {
        Self::new([["", "", ""], ["", "", ""], ["", "", ""]], [[0; 3]; 3])
    }
}

impl BorderPattern {
    /// `new BorderPattern($chars, $strategies)`.
    pub fn new(chars: [[&str; 3]; 3], strategies: Strategies) -> Self {
        Self {
            chars: chars.map(|row| row.map(str::to_owned)),
            strategies,
        }
    }

    /// `getChars()`.
    pub fn get_chars(&self) -> &Chars {
        &self.chars
    }

    /// `getStrategies()`.
    pub fn get_strategies(&self) -> &Strategies {
        &self.strategies
    }

    /// `applyBorderSegment($segment, $strategy, $outerStyle, $innerStyle,
    /// $borderColor)`.
    #[expect(clippy::unused_self, reason = "an instance method in PHP")]
    pub fn apply_border_segment(
        &self,
        segment: &str,
        strategy: i64,
        outer_style: &Style,
        inner_style: &Style,
        border_color: Option<&Color>,
    ) -> String {
        let segment = if segment.is_empty() { " " } else { segment };
        let outer_foreground = outer_style.get_color();
        let outer_background = outer_style.get_background();
        let inner_background = inner_style.get_background();

        match strategy {
            1 => apply_colors(
                segment,
                border_color,
                outer_background,
                outer_foreground,
                outer_background,
            ),
            2 => apply_colors_reversed(
                segment,
                border_color,
                outer_background,
                outer_foreground,
                outer_background,
            ),
            3 => apply_colors_reversed(
                segment,
                border_color,
                inner_background,
                outer_foreground,
                outer_background,
            ),
            _ => apply_colors(
                segment,
                border_color,
                inner_background,
                outer_foreground,
                outer_background,
            ),
        }
    }

    /// `applyInnerSegment($segment, $outerStyle, $innerStyle)`.
    #[expect(clippy::unused_self, reason = "an instance method in PHP")]
    pub fn apply_inner_segment(
        &self,
        segment: &str,
        outer_style: &Style,
        inner_style: &Style,
    ) -> String {
        apply_colors(
            segment,
            inner_style.get_color(),
            inner_style.get_background(),
            outer_style.get_color(),
            outer_style.get_background(),
        )
    }

    /// `isNone()`: whether every character is empty.
    pub fn is_none(&self) -> bool {
        self.chars.iter().flatten().all(String::is_empty)
    }

    /// `getTop()`: the top edge's character and strategy.
    pub fn get_top(&self) -> (&str, i64) {
        self.get(0, 1)
    }

    /// `top($char, $strategy = 0)`.
    pub fn top(&self, char: &str, strategy: i64) -> Self {
        self.with(0, 1, char, strategy)
    }

    /// `getBottom()`.
    pub fn get_bottom(&self) -> (&str, i64) {
        self.get(2, 1)
    }

    /// `bottom($char, $strategy = 0)`.
    pub fn bottom(&self, char: &str, strategy: i64) -> Self {
        self.with(2, 1, char, strategy)
    }

    /// `getLeft()`.
    pub fn get_left(&self) -> (&str, i64) {
        self.get(1, 0)
    }

    /// `left($char, $strategy = 0)`.
    pub fn left(&self, char: &str, strategy: i64) -> Self {
        self.with(1, 0, char, strategy)
    }

    /// `getRight()`.
    pub fn get_right(&self) -> (&str, i64) {
        self.get(1, 2)
    }

    /// `right($char, $strategy = 0)`.
    pub fn right(&self, char: &str, strategy: i64) -> Self {
        self.with(1, 2, char, strategy)
    }

    /// `topLeft($char, $strategy = 0)`.
    pub fn top_left(&self, char: &str, strategy: i64) -> Self {
        self.with(0, 0, char, strategy)
    }

    /// `topRight($char, $strategy = 0)`.
    pub fn top_right(&self, char: &str, strategy: i64) -> Self {
        self.with(0, 2, char, strategy)
    }

    /// `bottomRight($char, $strategy = 0)`.
    pub fn bottom_right(&self, char: &str, strategy: i64) -> Self {
        self.with(2, 2, char, strategy)
    }

    /// `bottomLeft($char, $strategy = 0)`.
    pub fn bottom_left(&self, char: &str, strategy: i64) -> Self {
        self.with(2, 0, char, strategy)
    }

    /// `BorderPattern::fromName($style)`.
    pub fn from_name(style: &str) -> Result<Self> {
        Ok(match style {
            NONE => Self::default(),
            NORMAL => Self::normal(),
            ROUNDED => Self::rounded(),
            DOUBLE => Self::double(),
            TALL => Self::tall(),
            WIDE => Self::wide(),
            TALL_MEDIUM => Self::tall_medium(),
            WIDE_MEDIUM => Self::wide_medium(),
            TALL_LARGE => Self::tall_large(),
            WIDE_LARGE => Self::wide_large(),
            _ => {
                return Err(Exception::InvalidArgument(format!(
                    "Unknown border pattern \"{style}\"."
                )));
            }
        })
    }

    /// `BorderPattern::normal()`: single lines.
    pub fn normal() -> Self {
        Self::new(
            [["┌", "─", "┐"], ["│", " ", "│"], ["└", "─", "┘"]],
            [[0; 3]; 3],
        )
    }

    /// `BorderPattern::rounded()`.
    pub fn rounded() -> Self {
        Self::new(
            [["╭", "─", "╮"], ["│", " ", "│"], ["╰", "─", "╯"]],
            [[0; 3]; 3],
        )
    }

    /// `BorderPattern::double()`.
    pub fn double() -> Self {
        Self::new(
            [["╔", "═", "╗"], ["║", " ", "║"], ["╚", "═", "╝"]],
            [[0; 3]; 3],
        )
    }

    /// `BorderPattern::tall()`.
    pub fn tall() -> Self {
        Self::new(
            [["▊", "▔", "▎"], ["▊", " ", "▎"], ["▊", "▁", "▎"]],
            [[2, 0, 1], [2, 0, 1], [2, 0, 1]],
        )
    }

    /// `BorderPattern::wide()`.
    pub fn wide() -> Self {
        Self::new(
            [["▁", "▁", "▁"], ["▎", " ", "▊"], ["▔", "▔", "▔"]],
            [[1, 1, 1], [0, 1, 3], [1, 1, 1]],
        )
    }

    /// `BorderPattern::tallMedium()`.
    pub fn tall_medium() -> Self {
        Self::new(
            [["▌", "▆", "▌"], ["▌", " ", "▌"], ["▌", "▂", "▌"]],
            [[2, 3, 1], [2, 0, 1], [2, 0, 1]],
        )
    }

    /// `BorderPattern::wideMedium()`.
    pub fn wide_medium() -> Self {
        Self::new(
            [["▂", "▂", "▂"], ["▌", " ", "▌"], ["▆", "▆", "▆"]],
            [[1, 1, 1], [0, 0, 3], [2, 2, 2]],
        )
    }

    /// `BorderPattern::tallLarge()`.
    pub fn tall_large() -> Self {
        Self::new(
            [["█", "▀", "█"], ["█", " ", "█"], ["█", "▄", "█"]],
            [[1, 0, 1], [1, 0, 1], [1, 0, 1]],
        )
    }

    /// `BorderPattern::wideLarge()`.
    pub fn wide_large() -> Self {
        Self::new(
            [["▄", "▄", "▄"], ["█", " ", "█"], ["▀", "▀", "▀"]],
            [[1, 1, 1], [1, 0, 1], [1, 1, 1]],
        )
    }

    fn get(&self, row: usize, column: usize) -> (&str, i64) {
        (&self.chars[row][column], self.strategies[row][column])
    }

    fn with(&self, row: usize, column: usize, char: &str, strategy: i64) -> Self {
        let mut t = self.clone();
        char.clone_into(&mut t.chars[row][column]);
        t.strategies[row][column] = strategy;
        t
    }
}

fn apply_colors(
    segment: &str,
    foreground: Option<&Color>,
    background: Option<&Color>,
    outer_foreground: Option<&Color>,
    outer_background: Option<&Color>,
) -> String {
    format!(
        "{}{}{segment}{}{}",
        foreground_code(foreground),
        background_code(background),
        foreground_code(outer_foreground),
        background_code(outer_background),
    )
}

fn apply_colors_reversed(
    segment: &str,
    foreground: Option<&Color>,
    background: Option<&Color>,
    outer_foreground: Option<&Color>,
    outer_background: Option<&Color>,
) -> String {
    format!(
        "{}{}\x1b[7m{segment}\x1b[27m{}{}",
        foreground_code(foreground),
        background_code(background),
        foreground_code(outer_foreground),
        background_code(outer_background),
    )
}

fn foreground_code(color: Option<&Color>) -> String {
    color.map_or_else(
        || Color::reset_foreground().to_owned(),
        Color::to_foreground_code,
    )
}

fn background_code(color: Option<&Color>) -> String {
    color.map_or_else(
        || Color::reset_background().to_owned(),
        Color::to_background_code,
    )
}
