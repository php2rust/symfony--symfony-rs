//! `Symfony\Component\Tui\Render\ArrayLineBuffer`: a line buffer over a
//! list of lines.
//!
//! Upstream: symfony/tui Render/ArrayLineBuffer.php
#![expect(
    clippy::disallowed_types,
    reason = "buffers are shared, as PHP objects"
)]

use std::cell::Cell;
use std::rc::Rc;

use super::line_buffer_interface::{
    LineBufferInterface, SharedLineBuffer, out_of_bounds, slice_bounds,
};
use crate::Result;
use crate::ansi::AnsiUtils;
use crate::widget::Lines;

/// `ArrayLineBuffer`.
#[derive(Debug, Clone, Default)]
pub struct ArrayLineBuffer {
    lines: Lines,
    max_visible_width: Cell<Option<i64>>,
}

impl ArrayLineBuffer {
    /// `new ArrayLineBuffer($lines)`.
    #[must_use]
    pub const fn new(lines: Lines) -> Self {
        Self {
            lines,
            max_visible_width: Cell::new(None),
        }
    }

    /// `new ArrayLineBuffer($lines)`, as a shared object.
    #[must_use]
    pub fn shared(lines: Lines) -> SharedLineBuffer {
        Rc::new(Self::new(lines))
    }

    /// `new ArrayLineBuffer(array_fill(0, $count, $line))`, shared; empty
    /// for a count that is not positive.
    #[must_use]
    pub(crate) fn filled(count: i64, line: &[u8]) -> SharedLineBuffer {
        Self::shared(vec![line.to_vec(); usize::try_from(count).unwrap_or(0)])
    }
}

impl LineBufferInterface for ArrayLineBuffer {
    fn count(&self) -> usize {
        self.lines.len()
    }

    fn get_line(&self, index: i64) -> Result<&[u8]> {
        usize::try_from(index)
            .ok()
            .and_then(|at| self.lines.get(at))
            .map(Vec::as_slice)
            .ok_or_else(|| out_of_bounds(index))
    }

    fn slice(&self, offset: i64, length: i64) -> Result<Lines> {
        let (offset, length) = slice_bounds(offset, length)?;

        Ok(self
            .lines
            .iter()
            .skip(offset)
            .take(length)
            .cloned()
            .collect())
    }

    fn to_array(&self) -> Lines {
        self.lines.clone()
    }

    fn get_max_visible_width(&self) -> i64 {
        if let Some(max_visible_width) = self.max_visible_width.get() {
            return max_visible_width;
        }

        let max = self
            .lines
            .iter()
            .filter(|line| !line.is_empty())
            .map(|line| AnsiUtils::visible_width(line))
            .max()
            .unwrap_or(0);
        let max = i64::try_from(max).unwrap_or(i64::MAX);
        self.max_visible_width.set(Some(max));

        max
    }

    fn iter(&self) -> Box<dyn Iterator<Item = &[u8]> + '_> {
        Box::new(self.lines.iter().map(Vec::as_slice))
    }
}
