//! `Symfony\Component\Tui\Render\ConcatenatedLineBuffer`: a line buffer
//! that shows other buffers one after the other, without copying them.
//!
//! Upstream: symfony/tui Render/ConcatenatedLineBuffer.php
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
use crate::widget::Lines;

/// `ConcatenatedLineBuffer`.
#[derive(Clone, Default)]
pub struct ConcatenatedLineBuffer {
    buffers: Vec<SharedLineBuffer>,
    /// The index of each buffer's first line.
    offsets: Vec<usize>,
    counts: Vec<usize>,
    /// The buffer of the last line read, where the next one likely is.
    last_buffer: Cell<usize>,
    line_count: usize,
    max_visible_width: i64,
}

impl ConcatenatedLineBuffer {
    /// `new ConcatenatedLineBuffer($buffers)`: empty buffers are left out.
    #[must_use]
    pub fn new(buffers: impl IntoIterator<Item = SharedLineBuffer>) -> Self {
        let mut this = Self::default();

        for buffer in buffers {
            let buffer_count = buffer.count();
            if buffer_count == 0 {
                continue;
            }

            this.offsets.push(this.line_count);
            this.counts.push(buffer_count);
            this.line_count += buffer_count;
            this.max_visible_width = this.max_visible_width.max(buffer.get_max_visible_width());
            this.buffers.push(buffer);
        }

        this
    }

    /// `new ConcatenatedLineBuffer($buffers)`, as a shared object.
    #[must_use]
    pub fn shared(buffers: impl IntoIterator<Item = SharedLineBuffer>) -> SharedLineBuffer {
        Rc::new(Self::new(buffers))
    }

    /// `getBuffers()`.
    #[must_use]
    pub fn get_buffers(&self) -> &[SharedLineBuffer] {
        &self.buffers
    }
}

impl LineBufferInterface for ConcatenatedLineBuffer {
    fn count(&self) -> usize {
        self.line_count
    }

    fn get_line(&self, index: i64) -> Result<&[u8]> {
        let at = usize::try_from(index)
            .ok()
            .filter(|&at| at < self.line_count)
            .ok_or_else(|| out_of_bounds(index))?;

        let mut i = self.last_buffer.get();
        if at < self.offsets[i] || at >= self.offsets[i] + self.counts[i] {
            i = self
                .offsets
                .partition_point(|&offset| offset <= at)
                .saturating_sub(1);
            self.last_buffer.set(i);
        }

        self.buffers[i].get_line(i64::try_from(at - self.offsets[i]).unwrap_or(i64::MAX))
    }

    fn slice(&self, offset: i64, length: i64) -> Result<Lines> {
        let (mut offset, length) = slice_bounds(offset, length)?;
        if length == 0 || offset >= self.line_count {
            return Ok(Vec::new());
        }

        let mut lines = Vec::new();
        let mut remaining = length.min(self.line_count - offset);

        for (buffer, &buffer_count) in self.buffers.iter().zip(&self.counts) {
            if offset >= buffer_count {
                offset -= buffer_count;
                continue;
            }

            let buffer_lines = buffer.slice(
                i64::try_from(offset).unwrap_or(i64::MAX),
                i64::try_from(remaining.min(buffer_count - offset)).unwrap_or(i64::MAX),
            )?;
            remaining = remaining.saturating_sub(buffer_lines.len());
            lines.extend(buffer_lines);
            if remaining == 0 {
                break;
            }
            offset = 0;
        }

        Ok(lines)
    }

    fn get_max_visible_width(&self) -> i64 {
        self.max_visible_width
    }

    fn iter(&self) -> Box<dyn Iterator<Item = &[u8]> + '_> {
        Box::new(self.buffers.iter().flat_map(|buffer| buffer.iter()))
    }

    fn as_concatenated(&self) -> Option<&ConcatenatedLineBuffer> {
        Some(self)
    }
}
