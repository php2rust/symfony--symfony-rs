//! `Symfony\Component\Tui\Style`: colors, borders, padding and styles.
//!
//! Upstream: none

mod align;
mod border;
pub mod border_pattern;
mod color;
mod color_type;
mod cursor_shape;
mod default_style_sheet;
mod direction;
mod padding;
#[expect(clippy::module_inception, reason = "Style/Style.php")]
mod style;
pub mod style_sheet;
mod tailwind_stylesheet;
mod text_align;
mod vertical_align;

pub use align::Align;
pub use border::{Border, PatternValue};
pub use border_pattern::BorderPattern;
pub use color::{Color, ColorValue, Rgb};
pub use color_type::ColorType;
pub use cursor_shape::CursorShape;
pub use default_style_sheet::DefaultStyleSheet;
pub use direction::Direction;
pub use padding::Padding;
pub use style::Style;
pub use style_sheet::{StyleSheet, StyleSheetHooks};
pub use tailwind_stylesheet::TailwindStylesheet;
pub use text_align::TextAlign;
pub use vertical_align::VerticalAlign;
