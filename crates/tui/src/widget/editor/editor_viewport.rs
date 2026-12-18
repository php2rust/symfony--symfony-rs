//! `Symfony\Component\Tui\Widget\Editor\EditorViewport`.
//!
//! Upstream: symfony/tui Widget/Editor/EditorViewport.php

use crate::ansi::text_wrapper::TextWrapper;

/// The viewport parameters `computeViewport()` returns (PHP's
/// `array{scroll_offset: int, visible_line_count: int, lines_above: int,
/// lines_below: int}`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Viewport {
    /// `['scroll_offset']`: the first logical line shown.
    pub scroll_offset: usize,
    /// `['visible_line_count']`: the logical lines shown, empty rows
    /// past the end of the content included.
    pub visible_line_count: usize,
    /// `['lines_above']`: the logical lines hidden above.
    pub lines_above: usize,
    /// `['lines_below']`: the logical lines hidden below.
    pub lines_below: usize,
}

/// `EditorViewport`: manages scroll offset and viewport calculations for
/// the editor.
///
/// Owns the scroll offset and computes which logical lines are visible
/// in the terminal viewport, accounting for word-wrap. Also handles
/// mouse cursor placement (display-row → logical line+col mapping).
#[derive(Clone, Debug, Default)]
pub struct EditorViewport {
    scroll_offset: usize,
    page_size: Option<usize>,
}

impl EditorViewport {
    /// `new EditorViewport()`.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            scroll_offset: 0,
            page_size: None,
        }
    }

    /// `getScrollOffset()`.
    #[must_use]
    pub const fn get_scroll_offset(&self) -> usize {
        self.scroll_offset
    }

    /// `getPageSize()`: number of rows to move by to show the next page,
    /// `None` before the first call to [`Self::compute_viewport`].
    #[must_use]
    pub const fn get_page_size(&self) -> Option<usize> {
        self.page_size
    }

    /// `reset()`.
    pub const fn reset(&mut self) {
        self.scroll_offset = 0;
    }

    /// `computeViewport($lines, $cursorLine, $maxDisplayRows, $columns,
    /// $verticallyExpanded, $minVisibleLines)`: adjust scroll offset so the
    /// cursor is visible, and return viewport parameters.
    ///
    /// `lines` are the document lines, `max_display_rows` the maximum
    /// display rows available, `columns` the terminal columns,
    /// `vertically_expanded` whether to fill all available rows.
    pub fn compute_viewport<L: AsRef<[u8]>>(
        &mut self,
        lines: &[L],
        cursor_line: usize,
        max_display_rows: usize,
        columns: i64,
        vertically_expanded: bool,
        min_visible_lines: usize,
    ) -> Viewport {
        let total_lines = lines.len();

        // Calculate how many logical lines fit from the current scroll offset
        let logical_lines_fitting =
            Self::logical_lines_fitting(lines, self.scroll_offset, max_display_rows, columns);

        // Adjust scroll offset to keep cursor visible
        if cursor_line < self.scroll_offset {
            self.scroll_offset = cursor_line;
        } else if cursor_line >= self.scroll_offset + logical_lines_fitting {
            self.scroll_offset =
                Self::scroll_offset_for_cursor_line(lines, cursor_line, max_display_rows, columns);
        }

        // Clamp scroll offset to valid range
        self.scroll_offset = self.scroll_offset.min(total_lines.saturating_sub(1));

        // Recalculate after potential scroll offset change
        let logical_lines_fitting =
            Self::logical_lines_fitting(lines, self.scroll_offset, max_display_rows, columns);

        // Once the content is shown down to its end, empty rows make up the minimum lines, as far as there is room
        let mut visible_line_count = logical_lines_fitting;
        if !vertically_expanded && self.scroll_offset + logical_lines_fitting >= total_lines {
            visible_line_count += min_visible_lines
                .min(max_display_rows)
                .saturating_sub(Self::display_rows(lines, self.scroll_offset, columns));
        }

        // A line that wraps is only shown when all its rows fit, so fewer rows than available can be shown: a page must not skip the hidden ones
        let mut page_size = max_display_rows;
        let lines_below = total_lines.saturating_sub(self.scroll_offset + visible_line_count);
        if lines_below > 0 {
            let end = (self.scroll_offset + logical_lines_fitting).min(total_lines);
            let shown = lines.get(self.scroll_offset..end).unwrap_or_default();
            page_size = max_display_rows.min(Self::display_rows(shown, 0, columns));
        }
        self.page_size = Some(page_size);

        Viewport {
            scroll_offset: self.scroll_offset,
            visible_line_count,
            lines_above: self.scroll_offset,
            lines_below,
        }
    }

    /// The display rows one line wraps to.
    fn line_display_rows(line: &[u8], columns: i64) -> usize {
        TextWrapper::wrap_line_into_chunks(line, columns).len()
    }

    /// `logicalLinesFitting()`: calculate how many logical lines fit in a
    /// given number of display rows, starting from a given offset,
    /// accounting for wrapping.
    fn logical_lines_fitting<L: AsRef<[u8]>>(
        lines: &[L],
        from_line: usize,
        max_display_rows: usize,
        columns: i64,
    ) -> usize {
        let mut display_rows = 0;
        let mut count = 0;

        for line in lines.iter().skip(from_line) {
            let line_display_rows = Self::line_display_rows(line.as_ref(), columns);
            if display_rows + line_display_rows > max_display_rows {
                break;
            }
            display_rows += line_display_rows;
            count += 1;
        }

        count.max(1)
    }

    /// `scrollOffsetForCursorLine()`: find the scroll offset that places
    /// cursorLine as the last visible logical line, accounting for wrapping.
    fn scroll_offset_for_cursor_line<L: AsRef<[u8]>>(
        lines: &[L],
        cursor_line: usize,
        max_display_rows: usize,
        columns: i64,
    ) -> usize {
        let mut display_rows = 0;
        let mut offset = cursor_line;

        for i in (0..=cursor_line).rev() {
            let line = lines.get(i).map_or(&[][..], AsRef::as_ref);
            let line_display_rows = Self::line_display_rows(line, columns);
            if display_rows + line_display_rows > max_display_rows {
                break;
            }
            display_rows += line_display_rows;
            offset = i;
        }

        offset
    }

    /// `displayRows()`: the display rows of the lines from `from_line` on.
    fn display_rows<L: AsRef<[u8]>>(lines: &[L], from_line: usize, columns: i64) -> usize {
        lines
            .iter()
            .skip(from_line)
            .map(|line| Self::line_display_rows(line.as_ref(), columns))
            .sum()
    }
}
