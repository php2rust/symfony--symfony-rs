//! `Symfony\Component\Tui\Style`: colors, borders, padding and styles.
//!
//! Upstream: none

mod align;
mod border;
pub mod border_pattern;
mod color;
mod color_type;
mod cursor_shape;
mod direction;
mod padding;
#[expect(clippy::module_inception, reason = "Style/Style.php")]
mod style;
mod text_align;
mod vertical_align;

pub use align::Align;
pub use border::{Border, PatternValue};
pub use border_pattern::BorderPattern;
pub use color::{Color, ColorValue, Rgb};
pub use color_type::ColorType;
pub use cursor_shape::CursorShape;
pub use direction::Direction;
pub use padding::Padding;
pub use style::Style;
pub use text_align::TextAlign;
pub use vertical_align::VerticalAlign;
