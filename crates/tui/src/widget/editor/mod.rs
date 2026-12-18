//! `Symfony\Component\Tui\Widget\Editor`: the document, viewport and
//! renderer of `EditorWidget`.
//!
//! Upstream: none

pub mod editor_document;
pub mod editor_renderer;
pub mod editor_viewport;

pub use editor_document::{EditorDocument, PasteMarker};
pub use editor_renderer::EditorRenderer;
pub use editor_viewport::{EditorViewport, Viewport};
