//! `Symfony\Component\Tui\Render\LineBufferDiffer`: finds the lines that
//! changed between two frames, passing over the buffers they share.
//!
//! Upstream: symfony/tui Render/LineBufferDiffer.php

use super::line_buffer_interface::{SharedLineBuffer, line_count, same_buffer};

/// The changed lines: `array{first: int, last: int}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChangedRange {
    /// `first`.
    pub first: i64,
    /// `last`.
    pub last: i64,
}

/// `LineBufferDiffer`.
#[derive(Debug, Clone, Copy, Default)]
pub struct LineBufferDiffer;

impl LineBufferDiffer {
    /// The first and last line that differ, `None` when the lines are the
    /// same.
    #[must_use]
    #[expect(clippy::unused_self, reason = "upstream's public instance method")]
    pub fn find_changed_range(
        self,
        current: &SharedLineBuffer,
        previous: &SharedLineBuffer,
    ) -> Option<ChangedRange> {
        if same_buffer(current, previous) {
            return None;
        }

        let current_count = line_count(&**current);
        let previous_count = line_count(&**previous);
        let common_prefix =
            common_prefix_length(current, previous, current_count.min(previous_count));

        if current_count == previous_count {
            if common_prefix == current_count {
                return None;
            }

            let common_suffix =
                common_suffix_length(current, previous, current_count - common_prefix);

            return Some(ChangedRange {
                first: common_prefix,
                last: current_count - common_suffix - 1,
            });
        }

        Some(ChangedRange {
            first: common_prefix,
            last: current_count.max(previous_count) - 1,
        })
    }
}

fn common_prefix_length(
    current: &SharedLineBuffer,
    previous: &SharedLineBuffer,
    limit: i64,
) -> i64 {
    if limit == 0 {
        return 0;
    }
    if same_buffer(current, previous) {
        return limit.min(line_count(&**current));
    }

    if let (Some(current), Some(previous)) = (current.as_concatenated(), previous.as_concatenated())
    {
        return common_buffers_length(
            current.get_buffers().iter().zip(previous.get_buffers()),
            limit,
            common_prefix_length,
        );
    }

    (0..limit)
        .find(|&i| line_differs(current, i, previous, i))
        .unwrap_or(limit)
}

fn common_suffix_length(
    current: &SharedLineBuffer,
    previous: &SharedLineBuffer,
    limit: i64,
) -> i64 {
    if limit == 0 {
        return 0;
    }
    if same_buffer(current, previous) {
        return limit.min(line_count(&**current));
    }

    if let (Some(current), Some(previous)) = (current.as_concatenated(), previous.as_concatenated())
    {
        return common_buffers_length(
            current
                .get_buffers()
                .iter()
                .rev()
                .zip(previous.get_buffers().iter().rev()),
            limit,
            common_suffix_length,
        );
    }

    let current_count = line_count(&**current);
    let previous_count = line_count(&**previous);
    (1..=limit)
        .find(|&i| line_differs(current, current_count - i, previous, previous_count - i))
        .map_or(limit, |i| i - 1)
}

/// The common lines of two lists of buffers, compared pair by pair until
/// one pair differs or its buffers have other heights.
fn common_buffers_length<'a>(
    pairs: impl Iterator<Item = (&'a SharedLineBuffer, &'a SharedLineBuffer)>,
    limit: i64,
    common_length: fn(&SharedLineBuffer, &SharedLineBuffer, i64) -> i64,
) -> i64 {
    let mut matched = 0;

    for (current_buffer, previous_buffer) in pairs {
        if matched >= limit {
            break;
        }

        let current_count = line_count(&**current_buffer);
        let previous_count = line_count(&**previous_buffer);
        let buffer_limit = (limit - matched).min(current_count).min(previous_count);
        let buffer_matched = common_length(current_buffer, previous_buffer, buffer_limit);
        matched += buffer_matched;

        if buffer_matched < buffer_limit || current_count != previous_count {
            return matched;
        }
    }

    matched
}

/// Whether a line of one buffer differs from a line of the other. The
/// indexes are within both buffers.
fn line_differs(
    current: &SharedLineBuffer,
    current_index: i64,
    previous: &SharedLineBuffer,
    previous_index: i64,
) -> bool {
    match (
        current.get_line(current_index),
        previous.get_line(previous_index),
    ) {
        (Ok(current), Ok(previous)) => current != previous,
        _ => true,
    }
}
