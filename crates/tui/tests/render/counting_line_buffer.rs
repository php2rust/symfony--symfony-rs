//! A buffer of `transcript N` lines that counts how many of them are read.
//!
//! Upstream: symfony/tui Tests/Render/CountingLineBuffer.php

use std::cell::Cell;
use std::rc::Rc;

use php2rs_rustfony_tui::Result;
use php2rs_rustfony_tui::render::{ArrayLineBuffer, LineBufferInterface, SharedLineBuffer};
use php2rs_rustfony_tui::widget::Lines;

/// `CountingLineBuffer`. PHP makes a line when it is read; here the lines
/// exist from the start, and only the reads are counted.
pub(super) struct CountingLineBuffer {
    lines: Lines,
    read_count: Cell<usize>,
}

impl CountingLineBuffer {
    pub(super) fn new(line_count: usize) -> Rc<Self> {
        Rc::new(Self {
            lines: (0..line_count)
                .map(|index| format!("transcript {index}").into_bytes())
                .collect(),
            read_count: Cell::new(0),
        })
    }

    pub(super) fn reset_read_count(&self) {
        self.read_count.set(0);
    }

    pub(super) fn get_read_count(&self) -> usize {
        self.read_count.get()
    }

    fn read(&self, index: usize) -> &[u8] {
        self.read_count.set(self.read_count.get() + 1);
        &self.lines[index]
    }
}

impl LineBufferInterface for CountingLineBuffer {
    fn count(&self) -> usize {
        self.lines.len()
    }

    fn get_line(&self, index: i64) -> Result<&[u8]> {
        Ok(self.read(usize::try_from(index).unwrap()))
    }

    fn slice(&self, offset: i64, length: i64) -> Result<Lines> {
        let offset = usize::try_from(offset).unwrap();
        let end = self
            .lines
            .len()
            .min(offset + usize::try_from(length).unwrap());
        Ok((offset..end)
            .map(|index| self.read(index).to_vec())
            .collect())
    }

    fn get_max_visible_width(&self) -> i64 {
        20
    }

    fn iter(&self) -> Box<dyn Iterator<Item = &[u8]> + '_> {
        Box::new((0..self.lines.len()).map(|index| self.read(index)))
    }
}

/// `new ConcatenatedLineBuffer([$transcript, new ArrayLineBuffer($lines)])`.
pub(super) fn after_transcript(
    transcript: &Rc<CountingLineBuffer>,
    lines: &[&str],
) -> SharedLineBuffer {
    php2rs_rustfony_tui::render::ConcatenatedLineBuffer::shared([
        Rc::clone(transcript) as SharedLineBuffer,
        ArrayLineBuffer::shared(lines.iter().map(|line| line.as_bytes().to_vec()).collect()),
    ])
}
