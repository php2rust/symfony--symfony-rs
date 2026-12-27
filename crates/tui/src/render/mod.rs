//! `Symfony\Component\Tui\Render`: rendering, compositing and writing
//! the screen.
//!
//! Upstream: none

pub mod array_line_buffer;
pub mod cell_buffer;
pub mod chrome_applier;
pub mod compositor;
pub mod concatenated_line_buffer;
pub mod layer;
pub mod layout_engine;
pub mod line_buffer_differ;
pub mod line_buffer_interface;
pub mod position_tracker;
pub mod render_context;
pub mod render_requestor_interface;
pub mod renderer;
pub mod screen_writer;
pub mod widget_rect;
pub mod widget_renderer_interface;

pub use array_line_buffer::ArrayLineBuffer;
pub use cell_buffer::{CellBuffer, CursorPosition};
pub use chrome_applier::ChromeApplier;
pub use concatenated_line_buffer::ConcatenatedLineBuffer;
pub use layer::Layer;
pub use layout_engine::LayoutEngine;
pub use line_buffer_differ::{ChangedRange, LineBufferDiffer};
pub use line_buffer_interface::{LineBufferInterface, SharedLineBuffer, same_buffer};
pub use position_tracker::PositionTracker;
pub use render_context::RenderContext;
pub use render_requestor_interface::RenderRequestorInterface;
pub use renderer::Renderer;
pub use screen_writer::{CursorPos, ScreenWriter, State};
pub use widget_rect::{RelativePosition, WidgetRect};
pub use widget_renderer_interface::WidgetRendererInterface;
