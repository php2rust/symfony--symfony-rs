//! `Symfony\Component\Tui\Render\Layer`: a compositing layer: content lines
//! at a position, optionally transparent.
//!
//! When transparent, cells with no explicit background preserve the
//! background from the layer below. Fully unstyled spaces are completely
//! transparent (the entire cell below shows through).
//!
//! Upstream: symfony/tui Render/Layer.php

/// `Layer`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Layer {
    /// ANSI-formatted content lines.
    pub lines: Vec<Vec<u8>>,
    /// Vertical offset in the composite.
    pub row: i64,
    /// Horizontal offset in the composite.
    pub col: i64,
    /// Whether cells with default background inherit from layers below.
    pub transparent: bool,
    /// Explicit canvas width (used by the base layer to define the canvas
    /// size).
    pub width: Option<i64>,
    /// Explicit canvas height (used by the base layer to define the canvas
    /// size).
    pub height: Option<i64>,
}

impl Layer {
    /// `new Layer($lines)`: at the origin, opaque, sized by its lines; set
    /// the other fields for the named arguments.
    #[must_use]
    pub fn new<L: Into<Vec<u8>>>(lines: impl IntoIterator<Item = L>) -> Self {
        Self {
            lines: lines.into_iter().map(Into::into).collect(),
            ..Self::default()
        }
    }
}
