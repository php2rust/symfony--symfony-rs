//! `Symfony\Component\Tui\Render\LineBufferInterface`: the rendered lines
//! of a widget, shared between the caches and the frames instead of being
//! copied.
//!
//! Upstream: symfony/tui Render/LineBufferInterface.php
#![expect(
    clippy::disallowed_types,
    reason = "a buffer is shared by the render caches, the frames and the screen writer, as a PHP object"
)]

use std::rc::Rc;

use super::ConcatenatedLineBuffer;
use crate::Result;
use crate::widget::Lines;

/// `LineBufferInterface`.
pub trait LineBufferInterface {
    /// `count()`: the number of lines.
    fn count(&self) -> usize;

    /// The line at an index.
    ///
    /// # Errors
    ///
    /// An `OutOfBoundsException` when there is no such line.
    fn get_line(&self, index: i64) -> Result<&[u8]>;

    /// At most `length` lines from `offset` on.
    ///
    /// # Errors
    ///
    /// An `OutOfBoundsException` for a negative offset or length.
    fn slice(&self, offset: i64, length: i64) -> Result<Lines>;

    /// All the lines.
    fn to_array(&self) -> Lines {
        self.iter().map(<[u8]>::to_vec).collect()
    }

    /// The columns of the widest line.
    fn get_max_visible_width(&self) -> i64;

    /// `getIterator()`: the lines in order.
    fn iter(&self) -> Box<dyn Iterator<Item = &[u8]> + '_>;

    /// `$buffer instanceof ConcatenatedLineBuffer`: what the differ walks
    /// part by part.
    fn as_concatenated(&self) -> Option<&ConcatenatedLineBuffer> {
        None
    }
}

/// A line buffer as PHP holds it: a shared object, whose identity
/// ([`same_buffer()`]) tells unchanged lines apart.
pub type SharedLineBuffer = Rc<dyn LineBufferInterface>;

/// Whether two references name the same buffer (`===`).
#[must_use]
pub fn same_buffer(a: &SharedLineBuffer, b: &SharedLineBuffer) -> bool {
    std::ptr::addr_eq(Rc::as_ptr(a), Rc::as_ptr(b))
}

/// `\count($lines)`, as an int.
#[must_use]
pub(crate) fn line_count(lines: &dyn LineBufferInterface) -> i64 {
    i64::try_from(lines.count()).unwrap_or(i64::MAX)
}

/// The exception of an index without a line.
pub(super) fn out_of_bounds(index: i64) -> crate::Exception {
    crate::Exception::OutOfBounds(format!("Line index {index} is out of bounds."))
}

/// The offset and length of a slice, as sizes.
pub(super) fn slice_bounds(offset: i64, length: i64) -> Result<(usize, usize)> {
    if offset < 0 || length < 0 {
        return Err(crate::Exception::OutOfBounds(
            "Line slice offset and length must be non-negative.".to_owned(),
        ));
    }

    Ok((
        usize::try_from(offset).unwrap_or(usize::MAX),
        usize::try_from(length).unwrap_or(usize::MAX),
    ))
}
