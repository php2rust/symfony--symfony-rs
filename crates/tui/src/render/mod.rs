//! `Symfony\Component\Tui\Render`: compositing and writing the screen.
//!
//! Upstream: none

pub mod cell_buffer;
pub mod compositor;
pub mod layer;
pub mod screen_writer;
pub mod widget_rect;

pub use cell_buffer::{CellBuffer, CursorPosition};
pub use layer::Layer;
pub use screen_writer::{CursorPos, ScreenWriter, State};
pub use widget_rect::{RelativePosition, WidgetRect};
