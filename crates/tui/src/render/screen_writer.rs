//! `Symfony\Component\Tui\Render\ScreenWriter`: efficient terminal output
//! with differential rendering.
//!
//! Accepts rendered lines (the composited screen state) and writes them to
//! the terminal with minimal updates using line-level diffing.
//!
//! This type is responsible for:
//! - Tracking screen state (previous lines, cursor position)
//! - Computing minimal updates between frames
//! - Writing ANSI sequences to the terminal
//! - Managing cursor position for differential rendering
//!
//! Upstream: symfony/tui Render/ScreenWriter.php
#![expect(
    clippy::disallowed_types,
    reason = "frames are shared with the render caches, as PHP objects"
)]

use std::rc::Rc;

use super::line_buffer_interface::line_count as count;
use super::{
    ArrayLineBuffer, ChangedRange, LineBufferDiffer, LineBufferInterface, SharedLineBuffer,
};
use crate::ansi::ansi_utils::{self, CURSOR_MARKER_PREFIX, SEGMENT_RESET, TAB_WIDTH};
use crate::exception::{Exception, RenderException, Result};
use crate::php;
use crate::terminal::TerminalInterface;

/// The cursor found in the lines: `array{row: int, col: int, shape: int}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CursorPos {
    /// `row`.
    pub row: i64,
    /// `col`.
    pub col: i64,
    /// `shape`: the DECSCUSR parameter.
    pub shape: i64,
}

/// The final cursor position for cleanup when stopping:
/// `array{line_count: int, cursor_row: int}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct State {
    /// `line_count`.
    pub line_count: i64,
    /// `cursor_row`.
    pub cursor_row: i64,
}

/// The index of a list; PHP reads a negative one as a missing key.
fn index(at: i64) -> Option<usize> {
    usize::try_from(at).ok()
}

/// `array_pad($array, $size, '')`: a negative size pads at the front.
fn array_pad(mut array: Vec<Vec<u8>>, size: i64) -> Vec<Vec<u8>> {
    let target = usize::try_from(size.unsigned_abs()).unwrap_or(usize::MAX);
    let missing = target.saturating_sub(array.len());
    if size >= 0 {
        array.extend(std::iter::repeat_n(Vec::new(), missing));
        array
    } else {
        let mut padded = vec![Vec::new(); missing];
        padded.append(&mut array);
        padded
    }
}

/// `strpos($haystack, $needle, $offset)`.
fn find(haystack: &[u8], needle: &[u8], offset: usize) -> Option<usize> {
    haystack
        .get(offset..)?
        .windows(needle.len())
        .position(|window| window == needle)
        .map(|at| at + offset)
}

/// `preg_replace('/\x1b(?:\[[0-9;]*[a-zA-Z]|\][^\x07]*\x07)/', '', $line)`.
fn strip_for_preview(line: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(line.len());
    let mut i = 0;
    while i < line.len() {
        if line[i] == 0x1b {
            let rest = &line[i + 1..];
            let matched = match rest.first() {
                Some(b'[') => {
                    let params = rest[1..]
                        .iter()
                        .take_while(|b| b.is_ascii_digit() || **b == b';')
                        .count();
                    rest.get(1 + params)
                        .is_some_and(u8::is_ascii_alphabetic)
                        .then_some(1 + params + 1)
                }
                Some(b']') => rest[1..]
                    .iter()
                    .position(|&b| b == 0x07)
                    .map(|bel| 1 + bel + 1),
                _ => None,
            };
            if let Some(len) = matched {
                i += 1 + len;
                continue;
            }
        }
        out.push(line[i]);
        i += 1;
    }
    out
}

/// `CSI <n> <final>`.
fn csi(n: i64, final_byte: char) -> Vec<u8> {
    format!("\x1b[{n}{final_byte}").into_bytes()
}

/// `ScreenWriter`. It owns the terminal it writes to; [`Self::terminal()`]
/// and [`Self::terminal_mut()`] reach it.
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the flags of the PHP class"
)]
pub struct ScreenWriter<T: TerminalInterface> {
    terminal: T,
    previous_lines: Option<SharedLineBuffer>,
    previous_width: i64,
    hardware_cursor_row: i64,
    max_lines_rendered: i64,
    /// Number of lines left on the screen when the rendering state was
    /// cleared, until the next write repaints the screen.
    reset_line_count: i64,
    /// Number of leading lines whose current content already reached the
    /// scrollback.
    scrollback_line_count: i64,
    /// Whether the screen was cleared, so that the content starts on its
    /// first row.
    screen_cleared: bool,
    /// Whether the scrollback ends with the lines above the screen, without
    /// stale or repeated rows.
    scrollback_matches_lines: bool,
    show_hardware_cursor: bool,
    scroll_offset: i64,
    previous_cursor_pos: Option<CursorPos>,
    line_buffer_differ: LineBufferDiffer,
}

impl<T: TerminalInterface> ScreenWriter<T> {
    /// `new ScreenWriter($terminal)`.
    pub fn new(terminal: T) -> Self {
        Self {
            terminal,
            previous_lines: None,
            previous_width: 0,
            hardware_cursor_row: 0,
            max_lines_rendered: 0,
            reset_line_count: 0,
            scrollback_line_count: 0,
            screen_cleared: false,
            scrollback_matches_lines: false,
            show_hardware_cursor: true,
            scroll_offset: 0,
            previous_cursor_pos: None,
            line_buffer_differ: LineBufferDiffer,
        }
    }

    /// The terminal written to.
    pub fn terminal(&self) -> &T {
        &self.terminal
    }

    /// The terminal written to.
    pub fn terminal_mut(&mut self) -> &mut T {
        &mut self.terminal
    }

    /// `setShowHardwareCursor()`.
    pub fn set_show_hardware_cursor(&mut self, enabled: bool) {
        if self.show_hardware_cursor == enabled {
            return;
        }

        self.show_hardware_cursor = enabled;

        if !enabled {
            self.terminal.hide_cursor();
        }
    }

    /// Set the scroll offset (lines from bottom).
    ///
    /// When the content exceeds the viewport, the viewport normally shows
    /// the bottom portion. A positive scroll offset shifts the viewport up
    /// by that many lines.
    pub fn set_scroll_offset(&mut self, offset: i64) {
        let offset = offset.max(0);
        if self.scroll_offset != offset {
            self.scroll_offset = offset;
            self.reset();
        }
    }

    /// Get the current scroll offset.
    pub fn get_scroll_offset(&self) -> i64 {
        self.scroll_offset
    }

    /// The number of lines of the previous frame, 0 without one.
    fn previous_line_count(&self) -> i64 {
        self.previous_lines.as_deref().map_or(0, count)
    }

    /// Write a frame to the terminal using differential rendering.
    ///
    /// # Errors
    ///
    /// A `RenderException` when a changed line is wider than the terminal.
    pub fn write_frame(&mut self, lines: &SharedLineBuffer) -> Result<()> {
        let mut lines = Rc::clone(lines);

        // Apply scroll offset: when content exceeds the viewport, slice to
        // show a window shifted up from the bottom by scrollOffset lines.
        if self.scroll_offset > 0 {
            let total_lines = count(&*lines);
            let rows = self.terminal.get_rows();
            if total_lines > rows {
                let max_offset = total_lines - rows;
                let effective_offset = self.scroll_offset.min(max_offset);
                let start_line = total_lines - rows - effective_offset;
                lines = ArrayLineBuffer::shared(lines.slice(start_line, rows)?);
            }
        }

        let last_line = count(&*lines) - 1;
        let (cursor_pos, changed_range) = match &self.previous_lines {
            None => (self.find_cursor_position(&*lines, 0, last_line)?, None),
            Some(previous_lines) => {
                match self
                    .line_buffer_differ
                    .find_changed_range(&lines, previous_lines)
                {
                    None if self.previous_width == self.terminal.get_columns() => {
                        let cursor_pos = self.previous_cursor_pos;
                        self.position_hardware_cursor(cursor_pos, count(&*lines));
                        self.previous_lines = Some(lines);

                        return Ok(());
                    }
                    None => (self.previous_cursor_pos, None),
                    Some(range)
                        if self.previous_cursor_pos.is_none()
                            && lines.count() == previous_lines.count() =>
                    {
                        (
                            self.find_cursor_position(&*lines, range.first, range.last)?,
                            Some(range),
                        )
                    }
                    Some(range) => (
                        self.find_cursor_position(&*lines, 0, last_line)?,
                        Some(range),
                    ),
                }
            }
        };

        self.write_internal(
            &*lines,
            cursor_pos,
            changed_range.unwrap_or(ChangedRange {
                first: 0,
                last: last_line,
            }),
        )?;
        self.previous_lines = Some(lines);
        self.previous_cursor_pos = cursor_pos;

        Ok(())
    }

    /// Clear rendering state, forcing a full re-render on next write.
    ///
    /// The scroll offset is preserved so that a forced re-render does not
    /// jump back to the bottom of the content.
    pub fn reset(&mut self) {
        self.reset_line_count = self.reset_line_count.max(self.previous_line_count());
        self.previous_lines = None;
        self.previous_cursor_pos = None;
        self.previous_width = -1; // -1 triggers widthChanged
        self.max_lines_rendered = 0;
    }

    /// Forget what was drawn, so that the next write draws everything from
    /// the cursor on, without clearing the screen.
    ///
    /// Others may have written to the terminal since: what they left on the
    /// screen and in the scrollback is kept, unless a full repaint was
    /// already due.
    pub fn restart(&mut self) {
        if self.previous_width != -1 {
            self.reset();
            self.previous_width = 0; // As on first render, so that no width change is seen
        }

        self.reset_line_count = 0;
    }

    /// Follows the rows that Termux moves between the screen and the
    /// scrollback when only its height changes.
    ///
    /// On shrink, Termux first drops the blank rows below the cursor, then
    /// moves the top rows into the scrollback. On growth, it brings rows back
    /// from the scrollback, then adds blank rows at the bottom. When the rows
    /// it moves cannot be known, the next write repaints the whole screen.
    pub fn follow_termux_height_change(&mut self, previous_rows: i64, rows: i64) {
        // Lines above the screen; until the content fills the screen, the rows above it are unknown unless the screen was cleared
        let mut top = self.max_lines_rendered - previous_rows;
        if top < 0 && self.screen_cleared {
            top = 0;
        }

        let Some(previous_lines) = self.previous_lines.clone() else {
            self.reset();

            return;
        };

        if top < 0
            || !self.scrollback_matches_lines
            || self.hardware_cursor_row < top
            || (!self.screen_cleared && rows - previous_rows > top)
        {
            self.reset();

            return;
        }

        // Termux drops the blank rows below the cursor first on shrink, but cuts the bottom rows: when a non-blank row lies below a blank one,
        // two height changes coalesced into one SIGWINCH would not move the same rows as the single change seen here
        let mut blank_rows = 0;
        let mut non_blank_below = false;
        let mut row = previous_rows - 1;
        while row > self.hardware_cursor_row - top {
            let line = previous_lines.get_line(top + row).unwrap_or_default();
            if ansi_utils::strip_ansi_codes(line)
                .iter()
                .any(|&b| b != b' ')
                || ansi_utils::contains_image(line)
            {
                non_blank_below = true;
            } else if non_blank_below {
                self.reset();

                return;
            } else {
                blank_rows += 1;
            }
            row -= 1;
        }

        if rows < previous_rows {
            let shift = (previous_rows - rows - blank_rows).max(0);
            top += shift;
            // A cursor moved above the screen is put back on its first row, away from the cursor position kept for an unchanged frame
            if self.hardware_cursor_row < top {
                self.hardware_cursor_row = top;
                self.previous_cursor_pos = None;
            }
        } else {
            top -= (rows - previous_rows).min(top);
        }

        self.max_lines_rendered = top + rows;
        self.scrollback_line_count = top;

        // Lines dropped below the screen have to be written again
        if count(&*previous_lines) > self.max_lines_rendered
            && let Ok(kept) = previous_lines.slice(0, self.max_lines_rendered)
        {
            self.previous_lines = Some(ArrayLineBuffer::shared(kept));
        }
    }

    /// Get the final cursor position for cleanup when stopping.
    pub fn get_state(&self) -> State {
        State {
            line_count: self
                .previous_lines
                .as_deref()
                .map_or(self.reset_line_count, count),
            cursor_row: self.hardware_cursor_row,
        }
    }

    /// Internal write implementation.
    fn write_internal(
        &mut self,
        lines: &dyn LineBufferInterface,
        cursor_pos: Option<CursorPos>,
        ChangedRange {
            first: first_changed,
            last: last_changed,
        }: ChangedRange,
    ) -> Result<()> {
        let columns = self.terminal.get_columns();
        let rows = self.terminal.get_rows();

        // Width changed - need full re-render
        let width_changed = self.previous_width != 0 && self.previous_width != columns;

        // First render or width changed
        if self.previous_lines.is_none() || width_changed {
            self.full_render(lines, cursor_pos, width_changed);

            return Ok(());
        }

        let line_count = count(lines);
        let previous_line_count = self.previous_line_count();

        // Changed lines have to reach the scrollback again when they scroll out
        self.scrollback_line_count = self.scrollback_line_count.min(first_changed);

        // Overflowing content that shrinks moves every visible line up, which
        // cannot be expressed by erasing the trailing ones.
        if !self.terminal.is_virtual()
            && previous_line_count > rows
            && line_count < previous_line_count
        {
            return self.redraw_viewport(lines, cursor_pos, rows);
        }

        if first_changed >= line_count {
            self.handle_deleted_lines(lines, cursor_pos, rows);

            return Ok(());
        }

        // Check if firstChanged is outside the viewport
        let viewport_top = if self.terminal.is_virtual() {
            0
        } else {
            (self.max_lines_rendered - rows).max(0)
        };

        if first_changed < viewport_top {
            self.full_render(lines, cursor_pos, true);

            return Ok(());
        }

        // Growing past the bottom of the screen scrolls its top lines out, and some of them are already in the scrollback
        if !self.terminal.is_virtual()
            && viewport_top < self.scrollback_line_count
            && line_count > viewport_top + rows
        {
            return self.redraw_viewport(lines, cursor_pos, rows);
        }

        // Differential render
        self.differential_render(lines, cursor_pos, first_changed, last_changed, columns)
    }

    /// Writes all lines to the terminal from scratch.
    ///
    /// This is only used for the first render and for cases where
    /// incremental updates are not possible. For subsequent renders where
    /// changed lines are within the viewport, `differential_render()` is used
    /// instead.
    ///
    /// When `clear` is false, the output is appended from the current cursor
    /// position (used for the very first render when the screen is already
    /// empty).
    ///
    /// When `clear` is true, the screen is erased and the cursor is moved
    /// home before writing. The consequence is that the display resets and
    /// starts from the top of the screen, which is a small caveat of the
    /// algorithm used. `clear` must be true in three cases:
    ///
    ///  - On terminal resize: a line may have been split into 2 lines by the
    ///    terminal, making it impossible to update the display
    ///    incrementally.
    ///  - When changed lines are outside the viewport: there is no way to
    ///    address lines that have scrolled out of the visible area.
    ///  - When too many trailing lines were deleted: if the number of lines
    ///    to erase exceeds the terminal height, clearing is more efficient
    ///    than erasing them one by one.
    fn full_render(
        &mut self,
        new_lines: &dyn LineBufferInterface,
        cursor_pos: Option<CursorPos>,
        clear: bool,
    ) {
        let mut buffer = b"\x1b[?2026h\x1b[?25l".to_vec(); // Begin synchronized output with the cursor hidden

        if clear {
            buffer.extend_from_slice(b"\x1b[2J\x1b[3J\x1b[H"); // Clear screen, clear scrollback, and home
        }

        for (i, line) in new_lines.iter().enumerate() {
            if i > 0 {
                buffer.extend_from_slice(b"\r\n");
            }
            buffer.extend(prepare_line(line));
        }

        self.terminal.write(&buffer);
        let line_count = count(new_lines);
        self.reset_line_count = 0;
        self.hardware_cursor_row = (line_count - 1).max(0);
        self.scrollback_matches_lines = true;
        self.screen_cleared = clear;

        self.max_lines_rendered = if clear {
            line_count
        } else {
            self.max_lines_rendered.max(line_count)
        };
        self.scrollback_line_count = (line_count - self.terminal.get_rows()).max(0);

        self.position_hardware_cursor(cursor_pos, line_count);
        self.terminal.write(b"\x1b[?2026l"); // Publish the content and the restored cursor together
        self.previous_width = self.terminal.get_columns();
    }

    /// Redraws the bottom of the content over the whole screen.
    ///
    /// The scrollback is kept, so the lines that scrolled out stay
    /// reachable. Rows are erased one by one instead of clearing the screen,
    /// because tmux moves a cleared screen into the scrollback (its default
    /// scroll-on-clear option). Lines already in the scrollback are painted
    /// in place and only the next ones scroll there, so that none reaches it
    /// twice.
    fn redraw_viewport(
        &mut self,
        new_lines: &dyn LineBufferInterface,
        cursor_pos: Option<CursorPos>,
        rows: i64,
    ) -> Result<()> {
        let line_count = count(new_lines);
        let first = (line_count - rows).max(0).min(self.scrollback_line_count);
        let lines: Vec<Vec<u8>> = new_lines
            .slice(first, line_count - first)?
            .iter()
            .map(|line| prepare_line(line))
            .collect();
        let shown = line_count - first;

        let mut buffer = b"\x1b[?2026h\x1b[?25l\x1b[H\x1b[2K".to_vec(); // Begin synchronized output with the cursor hidden, home and erase the first row
        buffer.extend(array_pad(lines, rows).join(&b"\r\n\x1b[2K"[..]));

        // Back to the last line of the content
        let up = rows - shown.max(1);
        if up > 0 {
            buffer.extend(csi(up, 'A'));
        }

        self.terminal.write(&buffer);
        self.scrollback_matches_lines = false;
        self.hardware_cursor_row = (line_count - 1).max(0);
        self.max_lines_rendered = line_count;
        self.scrollback_line_count = self.scrollback_line_count.max(line_count - rows);

        self.position_hardware_cursor(cursor_pos, line_count);
        self.terminal.write(b"\x1b[?2026l");
        self.previous_width = self.terminal.get_columns();

        Ok(())
    }

    fn handle_deleted_lines(
        &mut self,
        new_lines: &dyn LineBufferInterface,
        cursor_pos: Option<CursorPos>,
        height: i64,
    ) {
        let new_line_count = count(new_lines);
        let mut buffer = b"\x1b[?2026h\x1b[?25l".to_vec();

        let target_row = (new_line_count - 1).max(0);
        let line_diff = target_row - self.hardware_cursor_row;

        if line_diff > 0 {
            buffer.extend(csi(line_diff, 'B'));
        } else if line_diff < 0 {
            buffer.extend(csi(-line_diff, 'A'));
        }

        buffer.push(b'\r');

        let extra_lines = self.previous_line_count() - new_line_count;

        if extra_lines > height {
            self.full_render(new_lines, cursor_pos, true);

            return;
        }

        if new_line_count > 0 {
            buffer.extend_from_slice(b"\x1b[1B");
        }

        for i in 0..extra_lines {
            buffer.extend_from_slice(b"\r\x1b[2K");
            if i < extra_lines - 1 {
                buffer.extend_from_slice(b"\x1b[1B");
            }
        }

        let move_up = extra_lines + if new_line_count > 0 { 0 } else { -1 };
        if move_up > 0 {
            buffer.extend(csi(move_up, 'A'));
        }

        self.terminal.write(&buffer);
        self.hardware_cursor_row = target_row;

        self.position_hardware_cursor(cursor_pos, new_line_count);
        self.terminal.write(b"\x1b[?2026l");
        self.previous_width = self.terminal.get_columns();
    }

    fn differential_render(
        &mut self,
        new_lines: &dyn LineBufferInterface,
        cursor_pos: Option<CursorPos>,
        first_changed: i64,
        last_changed: i64,
        width: i64,
    ) -> Result<()> {
        let mut buffer = b"\x1b[?2026h\x1b[?25l".to_vec(); // Begin synchronized output with the cursor hidden

        // Move cursor to first changed line. Line feeds instead of downward cursor
        // motion, which clamps at the last row: on the bottom of the screen they
        // scroll, which is how content that grew past it reaches the scrollback.
        let line_diff = first_changed - self.hardware_cursor_row;
        if line_diff > 0 {
            buffer.extend(std::iter::repeat_n(b'\n', index(line_diff).unwrap_or(0)));
        } else if line_diff < 0 {
            buffer.extend(csi(-line_diff, 'A'));
        }

        buffer.push(b'\r');

        // Render changed lines
        let previous_line_count = self.previous_line_count();
        let new_line_count = count(new_lines);
        let render_end = last_changed.min(new_line_count - 1);

        for i in first_changed..=render_end {
            if i > first_changed {
                buffer.extend_from_slice(b"\r\n");
            }
            buffer.extend_from_slice(b"\x1b[2K");

            let line = prepare_line(new_lines.get_line(i)?);

            let line_width = if ansi_utils::contains_image(&line) {
                None
            } else {
                Some(i64::try_from(ansi_utils::visible_width(&line)).unwrap_or(i64::MAX))
            };

            if let Some(line_width) = line_width
                && line_width > width
            {
                // Restore the cursor and end synchronized output before throwing so the
                // terminal is left neither in buffered mode nor without a cursor
                if self.show_hardware_cursor {
                    buffer.extend_from_slice(b"\x1b[?25h");
                }
                buffer.extend_from_slice(b"\x1b[?2026l");
                self.terminal.write(&buffer);

                self.hardware_cursor_row = i;
                self.reset_line_count = previous_line_count.max(i + 1);
                // Force a full re-render with screen clear on next call
                // since the screen is now in a partially updated state
                self.previous_lines = None;
                self.previous_width = -1;

                // Strip ANSI codes for readable debug output
                let plain_line = strip_for_preview(&line);
                let units = php::units(&plain_line);
                let preview: Vec<u8> = units
                    .iter()
                    .take(100)
                    .flat_map(|unit| match unit {
                        php::Unit::Char(_, bytes) | php::Unit::Invalid(bytes) => {
                            bytes.iter().copied()
                        }
                    })
                    .collect();

                return Err(Exception::Render(RenderException::new(
                    format!(
                        "Rendered line {i} exceeds terminal width ({line_width} > {width}).\nLine preview: \"{}\"{}.",
                        String::from_utf8_lossy(&preview),
                        if units.len() > 100 { "..." } else { "" }
                    ),
                    i,
                    line_width,
                    width,
                )));
            }

            buffer.extend(line);
        }

        // Content shrunk - clear extra lines
        if previous_line_count > new_line_count {
            let extra_lines = previous_line_count - new_line_count;
            for _ in 0..extra_lines {
                buffer.extend_from_slice(b"\r\n\x1b[2K");
            }

            buffer.extend(csi(extra_lines, 'A'));
        }

        self.terminal.write(&buffer);

        self.hardware_cursor_row = render_end;
        self.max_lines_rendered = self.max_lines_rendered.max(new_line_count);
        self.scrollback_line_count = self
            .scrollback_line_count
            .max(self.max_lines_rendered - self.terminal.get_rows());

        self.position_hardware_cursor(cursor_pos, new_line_count);
        self.terminal.write(b"\x1b[?2026l"); // Publish the content and the restored cursor together
        self.previous_width = self.terminal.get_columns();

        Ok(())
    }

    /// The last cursor marker of the visible lines between two rows.
    fn find_cursor_position(
        &self,
        lines: &dyn LineBufferInterface,
        first_row: i64,
        last_row: i64,
    ) -> Result<Option<CursorPos>> {
        let line_count = count(lines);
        let first_visible_row = (line_count - self.terminal.get_rows()).max(0);

        for row in (first_visible_row.max(first_row)..=last_row.min(line_count - 1)).rev() {
            let line = lines.get_line(row)?;
            let Some(marker_index) = find(line, CURSOR_MARKER_PREFIX, 0) else {
                continue;
            };
            let Some(end_index) = find(line, b"\x07", marker_index) else {
                continue;
            };

            let col = ansi_utils::visible_width(&line[..marker_index]);

            return Ok(Some(CursorPos {
                row,
                col: i64::try_from(col).unwrap_or(i64::MAX),
                shape: php::php_int(&line[marker_index + CURSOR_MARKER_PREFIX.len()..end_index]),
            }));
        }

        Ok(None)
    }

    /// Position the hardware cursor, set its shape, and manage visibility.
    fn position_hardware_cursor(&mut self, cursor_pos: Option<CursorPos>, total_lines: i64) {
        let Some(cursor_pos) = cursor_pos.filter(|_| total_lines > 0) else {
            self.terminal.hide_cursor();

            return;
        };

        let target_row = cursor_pos.row.min(total_lines - 1).max(0);
        let target_col = cursor_pos.col.max(0);

        let row_delta = target_row - self.hardware_cursor_row;
        let mut buffer = Vec::new();

        if row_delta > 0 {
            buffer.extend(csi(row_delta, 'B'));
        } else if row_delta < 0 {
            buffer.extend(csi(-row_delta, 'A'));
        }

        // Move to absolute column (1-indexed)
        buffer.extend(csi(target_col + 1, 'G'));

        // Set cursor shape via DECSCUSR (Set Cursor Style)
        buffer.extend_from_slice(format!("\x1b[{} q", cursor_pos.shape).as_bytes());

        self.terminal.write(&buffer);

        self.hardware_cursor_row = target_row;

        if self.show_hardware_cursor {
            self.terminal.show_cursor();
        } else {
            self.terminal.hide_cursor();
        }
    }
}

/// `prepareLine()`: a line as it is written, with its tabs expanded, its
/// cursor marker taken out and its style reset at the end.
fn prepare_line(line: &[u8]) -> Vec<u8> {
    let mut line = if line.contains(&b'\t') {
        expand_tabs(line)
    } else {
        line.to_vec()
    };

    if !line.contains(&0x1b) {
        return line;
    }

    if let Some(marker_index) = find(&line, CURSOR_MARKER_PREFIX, 0)
        && let Some(end_index) = find(&line, b"\x07", marker_index)
    {
        line.drain(marker_index..=end_index);
    }

    if !line.contains(&0x1b) || ansi_utils::contains_image(&line) {
        return line;
    }

    let reset = if find(&line, b"\x1b]8;", 0).is_some() {
        SEGMENT_RESET
    } else {
        b"\x1b[0m"
    };
    line.extend_from_slice(reset);

    line
}

/// Replace tabs outside escape sequences with the spaces the layout counted
/// for them.
///
/// A terminal moves a tab to its next tab stop instead, which can push the
/// rest of the line past the right edge and make the terminal wrap it.
fn expand_tabs(line: &[u8]) -> Vec<u8> {
    let mut result = Vec::with_capacity(line.len());
    let mut i = 0;
    while i < line.len() {
        if line[i] == 0x1b
            && let Some(code) = ansi_utils::extract_ansi_code(line, i)
        {
            result.extend_from_slice(code.code);
            i += code.length;
            continue;
        }

        let text = line[i + 1..].iter().take_while(|&&b| b != 0x1b).count() + 1;
        for &b in &line[i..i + text] {
            if b == b'\t' {
                result.extend_from_slice(&[b' '; TAB_WIDTH]);
            } else {
                result.push(b);
            }
        }
        i += text;
    }

    result
}
