//! `Symfony\Component\Tui\Style`: colors, borders, padding and styles.
//!
//! Upstream: none

mod align;
mod color;
mod color_type;
mod cursor_shape;
mod direction;
mod text_align;
mod vertical_align;

pub use align::Align;
pub use color::{Color, ColorValue, Rgb};
pub use color_type::ColorType;
pub use cursor_shape::CursorShape;
pub use direction::Direction;
pub use text_align::TextAlign;
pub use vertical_align::VerticalAlign;
