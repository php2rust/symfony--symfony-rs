//! `Symfony\Component\Tui\Render\Compositor`: composites multiple layers
//! into a single set of ANSI-formatted lines.
//!
//! Layers are applied in order: layer 0 is the base (typically opaque),
//! subsequent layers are painted on top. Transparent layers let the content
//! below show through where no explicit background is set.
//!
//! The canvas dimensions are derived from the first (base) layer: height is
//! the number of lines, width is the visible width of the widest line.
//!
//! Upstream: symfony/tui Render/Compositor.php

use super::{CellBuffer, Layer};
use crate::ansi::ansi_utils;

/// Composite multiple layers into ANSI-formatted output lines.
///
/// The first layer defines the canvas dimensions.
#[must_use]
pub fn composite(layers: &[Layer]) -> Vec<Vec<u8>> {
    let Some(base) = layers.first() else {
        return Vec::new();
    };

    let height = base
        .height
        .unwrap_or_else(|| i64::try_from(base.lines.len()).unwrap_or(i64::MAX));
    let width = base.width.unwrap_or_else(|| widest_line(&base.lines));

    // Nothing to draw on. CellBuffer rejects an empty canvas, and a base
    // layer with no lines is degenerate input in the same way an empty layer
    // list is.
    let Ok(mut buffer) = CellBuffer::new(width, height) else {
        return Vec::new();
    };

    for layer in layers {
        buffer.write_ansi_lines(&layer.lines, layer.row, layer.col, layer.transparent);
    }

    buffer.to_lines()
}

fn widest_line(lines: &[Vec<u8>]) -> i64 {
    let width = lines
        .iter()
        .map(|line| ansi_utils::visible_width(line))
        .max()
        .unwrap_or(0);
    i64::try_from(width).unwrap_or(i64::MAX)
}
