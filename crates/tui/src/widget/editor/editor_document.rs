//! `Symfony\Component\Tui\Widget\Editor\EditorDocument`: a multi-line text
//! buffer with cursor, undo/redo, and kill ring.
//!
//! Pure model: no rendering, no terminal I/O, no scroll/viewport logic.
//! The `EditorWidget` orchestrates input → document → viewport → render.
//!
//! Upstream: symfony/tui Widget/Editor/EditorDocument.php
#![expect(
    clippy::disallowed_types,
    reason = "the kill ring is shared between documents, as a PHP object passed to each of them"
)]

use std::cell::RefCell;
use std::hash::{BuildHasher, RandomState};
use std::rc::Rc;

use crate::ansi::AnsiUtils;
use crate::ansi::text_wrapper::TextWrapper;
use crate::php;
use crate::widget::util::{KillRing, Line, YankRange, string_utils};

/// `MAX_UNDO_BYTES`.
const MAX_UNDO_BYTES: usize = 32 * 1024 * 1024;

/// A paste marker: `array{marker: string, content: string}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasteMarker {
    /// `marker`.
    pub marker: Vec<u8>,
    /// `content`.
    pub content: Vec<u8>,
}

/// An undo snapshot: `array{lines: string[], cursor_line: int, cursor_col: int}`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Snapshot {
    lines: Vec<Vec<u8>>,
    cursor_line: usize,
    cursor_col: usize,
}

/// `EditorDocument`.
#[derive(Debug)]
pub struct EditorDocument {
    lines: Vec<Vec<u8>>,
    cursor_line: usize,
    cursor_col: usize,

    kill_ring: Rc<RefCell<KillRing>>,

    // Undo/Redo
    undo_stack: Vec<Snapshot>,
    redo_stack: Vec<Snapshot>,
    undo_stack_bytes: usize,

    // Character jump mode
    jump_mode: Option<String>, // 'forward' or 'backward'

    // Paste handling
    paste_count: i64,
    paste_markers: Vec<PasteMarker>,
}

impl Default for EditorDocument {
    /// `new EditorDocument()`.
    fn default() -> Self {
        Self::new(None)
    }
}

/// `str_replace(["\r\n", "\r"], "\n", $text)`.
fn normalize_line_endings(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while let Some(&byte) = text.get(i) {
        if byte == b'\r' {
            out.push(b'\n');
            if text.get(i + 1) == Some(&b'\n') {
                i += 1;
            }
        } else {
            out.push(byte);
        }
        i += 1;
    }
    out
}

/// `explode("\n", $text)`.
fn explode_lines(text: &[u8]) -> Vec<Vec<u8>> {
    text.split(|&b| b == b'\n').map(<[u8]>::to_vec).collect()
}

/// `implode("\n", $lines)`.
fn implode_lines(lines: &[Vec<u8>]) -> Vec<u8> {
    lines.join(&b'\n')
}

/// `substr($s, $start, $length)` with a non-negative start: a negative
/// length leaves that many bytes off the end.
fn substr(s: &[u8], start: usize, length: Option<i64>) -> &[u8] {
    let start = start.min(s.len());
    let rest = &s[start..];
    let end = match length {
        None => rest.len(),
        Some(length) if length >= 0 => {
            usize::try_from(length).map_or(rest.len(), |l| l.min(rest.len()))
        }
        Some(length) => {
            let cut = usize::try_from(length.unsigned_abs()).unwrap_or(usize::MAX);
            rest.len().saturating_sub(cut)
        }
    };
    &rest[..end]
}

/// `strpos($haystack, $needle, $offset)` with `0 <= $offset <= strlen($haystack)`.
fn strpos(haystack: &[u8], needle: &[u8], offset: usize) -> Option<usize> {
    let offset = offset.min(haystack.len());
    if needle.is_empty() {
        return Some(offset);
    }
    haystack[offset..]
        .windows(needle.len())
        .position(|window| window == needle)
        .map(|at| at + offset)
}

/// `strrpos($haystack, $needle)`.
fn strrpos(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(haystack.len());
    }
    haystack
        .windows(needle.len())
        .rposition(|window| window == needle)
}

/// `preg_match('/\S/u', $s)`: false on invalid UTF-8, as PCRE refuses it.
fn has_non_whitespace(s: &[u8]) -> bool {
    std::str::from_utf8(s).is_ok_and(|s| {
        s.chars().any(|c| {
            let c = u32::from(c);
            !crate::tables::WHITESPACE
                .iter()
                .any(|&(low, high)| (low..=high).contains(&c))
        })
    })
}

/// `bin2hex(random_bytes(8))`: from the OS CSPRNG, as PHP reads it.
fn random_hex_id() -> String {
    let mut random = [0u8; 8];
    if getrandom::fill(&mut random).is_err() {
        // PHP throws a RandomException here; a paste has no error path, so
        // the id falls back to std's OS-seeded hasher, which still differs
        // on every call.
        let fallback = RandomState::new().hash_one(php::hrtime().to_bits());
        return format!("{fallback:016x}");
    }
    // bin2hex(): the bytes in order, two hex digits each.
    format!("{:016x}", u64::from_be_bytes(random))
}

/// The width of a grapheme or text, as an int.
fn width(bytes: &[u8]) -> i64 {
    i64::try_from(AnsiUtils::visible_width(bytes)).unwrap_or(i64::MAX)
}

/// An offset as a PHP int.
fn int(offset: usize) -> i64 {
    i64::try_from(offset).unwrap_or(i64::MAX)
}

impl EditorDocument {
    /// `new EditorDocument($killRing)`.
    #[must_use]
    pub fn new(kill_ring: Option<Rc<RefCell<KillRing>>>) -> Self {
        Self {
            lines: vec![Vec::new()],
            cursor_line: 0,
            cursor_col: 0,
            kill_ring: kill_ring.unwrap_or_default(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            undo_stack_bytes: 0,
            jump_mode: None,
            paste_count: 0,
            paste_markers: Vec::new(),
        }
    }

    // --- Accessors ---

    /// `getLines()`.
    #[must_use]
    pub fn get_lines(&self) -> &[Vec<u8>] {
        &self.lines
    }

    /// `getCursorLine()`.
    #[must_use]
    pub fn get_cursor_line(&self) -> usize {
        self.cursor_line
    }

    /// `getCursorCol()`: a byte offset into the current line.
    #[must_use]
    pub fn get_cursor_col(&self) -> usize {
        self.cursor_col
    }

    /// `setCursorLine()`. As in PHP, the line is not checked: a line past
    /// the end reads as empty.
    pub fn set_cursor_line(&mut self, line: usize) {
        self.cursor_line = line;
    }

    /// `setCursorCol()`: the column lands on a character boundary of the
    /// current line.
    pub fn set_cursor_col(&mut self, col: i64) {
        self.cursor_col = self.column_on_current_line(col);
    }

    /// `getKillRing()`.
    #[must_use]
    pub fn get_kill_ring(&self) -> Rc<RefCell<KillRing>> {
        Rc::clone(&self.kill_ring)
    }

    /// `getPasteMarkers()`: get paste markers for large pastes.
    #[must_use]
    pub fn get_paste_markers(&self) -> &[PasteMarker] {
        &self.paste_markers
    }

    /// `getText()`.
    #[must_use]
    pub fn get_text(&self) -> Vec<u8> {
        self.expand_paste_markers(&implode_lines(&self.lines))
    }

    /// The number of undo snapshots (Rust-only: stands for the reflection
    /// on `$undoStack` in upstream's tests).
    #[must_use]
    pub fn get_undo_stack_count(&self) -> usize {
        self.undo_stack.len()
    }

    // --- Character Jump Mode ---

    /// `getJumpMode()`: `'forward'`, `'backward'` or null.
    #[must_use]
    pub fn get_jump_mode(&self) -> Option<&str> {
        self.jump_mode.as_deref()
    }

    /// `setJumpMode()`.
    pub fn set_jump_mode(&mut self, mode: Option<&str>) {
        self.jump_mode = mode.map(str::to_owned);
    }

    // --- Text Mutation ---

    /// `setText()`: whether the text or the cursor changed.
    pub fn set_text(&mut self, text: &[u8]) -> bool {
        let text = string_utils::sanitize_utf8(text);
        let text = normalize_line_endings(&text);
        let text = string_utils::strip_control_bytes(&text);
        let lines = if text.is_empty() {
            vec![Vec::new()]
        } else {
            explode_lines(&text)
        };
        let needs_reset = lines != self.lines || 0 != self.cursor_line || 0 != self.cursor_col;

        self.lines = lines;
        self.cursor_line = 0;
        self.cursor_col = 0;
        self.undo_stack = Vec::new();
        self.undo_stack_bytes = 0;
        self.redo_stack = Vec::new();
        self.kill_ring.borrow_mut().reset_all();
        self.paste_markers = Vec::new();
        self.paste_count = 0;

        needs_reset
    }

    /// `insertText()`.
    pub fn insert_text(&mut self, text: &[u8]) {
        let text = string_utils::strip_control_bytes(&string_utils::sanitize_utf8(text));
        if text.is_empty() {
            return;
        }

        self.push_undo_snapshot();
        self.kill_ring.borrow_mut().reset_action();

        self.insert_text_at_cursor(&text);
    }

    /// `insertNewLine()`.
    pub fn insert_new_line(&mut self) {
        self.push_undo_snapshot();
        self.kill_ring.borrow_mut().reset_action();

        let current_line = self.line_text(self.cursor_line).to_vec();
        let before_cursor = substr(&current_line, 0, Some(int(self.cursor_col))).to_vec();
        let after_cursor = substr(&current_line, self.cursor_col, None).to_vec();

        self.set_line(self.cursor_line, before_cursor);
        self.splice_lines(self.cursor_line + 1, 0, vec![after_cursor]);

        self.cursor_line += 1;
        self.cursor_col = 0;
    }

    /// `deleteCharBackward()`.
    pub fn delete_char_backward(&mut self) -> bool {
        if 0 == self.cursor_col && 0 == self.cursor_line {
            return false;
        }

        self.push_undo_snapshot();
        self.kill_ring.borrow_mut().reset_action();

        if self.cursor_col > 0 {
            let mut line = self.current_line();
            line.move_cursor_left();
            let col = self.column_outside_paste_markers(line.get_cursor());
            self.delete_up_to(col);
        } else if self.cursor_line > 0 {
            // Merge with previous line
            let current_line = self.line_text(self.cursor_line).to_vec();
            let mut prev_line = self.line_text(self.cursor_line - 1).to_vec();

            self.cursor_col = prev_line.len();
            prev_line.extend_from_slice(&current_line);
            self.set_line(self.cursor_line - 1, prev_line);

            self.splice_lines(self.cursor_line, 1, Vec::new());
            self.cursor_line -= 1;
        }

        true
    }

    /// `deleteCharForward()`.
    pub fn delete_char_forward(&mut self) -> bool {
        let current_line = self.line_text(self.cursor_line).to_vec();

        if self.cursor_col >= current_line.len() && self.cursor_line + 1 >= self.lines.len() {
            return false;
        }

        self.push_undo_snapshot();
        self.kill_ring.borrow_mut().reset_action();

        if self.cursor_col < current_line.len() {
            let mut line = self.current_line();
            line.move_cursor_right();
            let col = self.column_outside_paste_markers(line.get_cursor());
            self.delete_up_to(col);
        } else if self.cursor_line + 1 < self.lines.len() {
            // Merge with next line
            let mut merged = current_line;
            merged.extend_from_slice(self.line_text(self.cursor_line + 1));
            self.set_line(self.cursor_line, merged);
            self.splice_lines(self.cursor_line + 1, 1, Vec::new());
        }

        true
    }

    /// `deleteLine()`.
    pub fn delete_line(&mut self) -> bool {
        if 1 == self.lines.len() && self.lines[0].is_empty() {
            return false;
        }

        self.push_undo_snapshot();
        self.kill_ring.borrow_mut().reset_action();

        if self.lines.len() > 1 {
            self.splice_lines(self.cursor_line, 1, Vec::new());
            if self.cursor_line >= self.lines.len() {
                self.cursor_line = self.cursor_line.saturating_sub(1);
            }
        } else {
            self.lines = vec![Vec::new()];
        }

        self.cursor_col = self.column_on_current_line(int(self.cursor_col));

        true
    }

    /// `deleteToLineEnd()`.
    pub fn delete_to_line_end(&mut self) -> bool {
        let mut line = self.current_line();
        let deleted_text = line.delete_to_end();
        if deleted_text.is_empty() {
            return false;
        }

        self.push_undo_snapshot();
        let expanded = self.expand_paste_markers(&deleted_text);
        self.kill_ring.borrow_mut().add(&expanded, false);
        self.apply_line(&line);

        true
    }

    /// `deleteToLineStart()`.
    pub fn delete_to_line_start(&mut self) -> bool {
        let mut line = self.current_line();
        let deleted_text = line.delete_to_start();
        if deleted_text.is_empty() {
            return false;
        }

        self.push_undo_snapshot();
        let expanded = self.expand_paste_markers(&deleted_text);
        self.kill_ring.borrow_mut().add(&expanded, true);
        self.apply_line(&line);

        true
    }

    /// `deleteWordBackward()`.
    pub fn delete_word_backward(&mut self) -> bool {
        if 0 == self.cursor_col {
            return self.delete_char_backward();
        }

        self.push_undo_snapshot();

        let mut line = self.current_line();
        line.move_word_backward();
        let col = self.column_outside_paste_markers(line.get_cursor());
        let deleted_text = self.delete_up_to(col);
        let expanded = self.expand_paste_markers(&deleted_text);
        self.kill_ring.borrow_mut().add(&expanded, true);

        true
    }

    /// `deleteWordForward()`.
    pub fn delete_word_forward(&mut self) -> bool {
        if self.cursor_col >= self.line_text(self.cursor_line).len() {
            return self.delete_char_forward();
        }

        self.push_undo_snapshot();

        let mut line = self.current_line();
        line.move_word_forward();
        let col = self.column_outside_paste_markers(line.get_cursor());
        let deleted_text = self.delete_up_to(col);
        let expanded = self.expand_paste_markers(&deleted_text);
        self.kill_ring.borrow_mut().add(&expanded, false);

        true
    }

    // --- Cursor Navigation ---

    /// `moveToLineStart()`.
    pub fn move_to_line_start(&mut self) -> bool {
        self.kill_ring.borrow_mut().reset_action();
        if 0 != self.cursor_col {
            self.cursor_col = 0;

            return true;
        }

        false
    }

    /// `moveToLineEnd()`.
    pub fn move_to_line_end(&mut self) -> bool {
        self.kill_ring.borrow_mut().reset_action();
        let line_length = self.line_text(self.cursor_line).len();
        if self.cursor_col != line_length {
            self.cursor_col = line_length;

            return true;
        }

        false
    }

    /// `moveCursorUp($columns)`: pass `i64::MAX` for upstream's default
    /// (`PHP_INT_MAX`).
    pub fn move_cursor_up(&mut self, columns: i64) -> bool {
        self.move_cursor_by_rows(-1, columns)
    }

    /// `moveCursorDown($columns)`: pass `i64::MAX` for upstream's default
    /// (`PHP_INT_MAX`).
    pub fn move_cursor_down(&mut self, columns: i64) -> bool {
        self.move_cursor_by_rows(1, columns)
    }

    /// `moveCursorByRows()`: move the cursor over the rows that the lines
    /// take once wrapped, and keep its column on screen.
    ///
    /// `rows` is the number of rows, negative to move up; `columns` the
    /// width the lines are wrapped to.
    pub fn move_cursor_by_rows(&mut self, rows: i64, columns: i64) -> bool {
        self.kill_ring.borrow_mut().reset_action();
        let mut line = self.cursor_line;
        let mut chunks = TextWrapper::wrap_line_into_chunks(self.line_text(line), columns);
        let mut row: usize = 0;
        while row + 1 < chunks.len() && self.cursor_col >= chunks[row].end_index {
            row += 1;
        }
        let Some(chunk) = chunks.get(row) else {
            return false;
        };
        let mut column = width(substr(
            &chunk.text,
            0,
            Some(int(self.cursor_col) - int(chunk.start_index)),
        ));

        let start_row = row;
        let mut row = int(row) + rows;
        while row < 0 && line > 0 {
            line -= 1;
            chunks = TextWrapper::wrap_line_into_chunks(self.line_text(line), columns);
            row += int(chunks.len());
        }
        while row >= int(chunks.len()) && line + 1 < self.lines.len() {
            row -= int(chunks.len());
            line += 1;
            chunks = TextWrapper::wrap_line_into_chunks(self.line_text(line), columns);
        }
        let row = usize::try_from(row.min(int(chunks.len()) - 1)).unwrap_or(0);

        if line == self.cursor_line && row == start_row {
            return false;
        }

        let Some(chunk) = chunks.get(row) else {
            return false;
        };
        let start = chunk.start_index;
        let mut col = start;
        let mut graphemes = php::grapheme_str_split(&chunk.text);
        if row + 1 < chunks.len() {
            // The end of a row that wraps is the start of the next one
            graphemes.pop();
        }
        for grapheme in graphemes {
            column -= width(grapheme);
            if 0 > column {
                break;
            }
            col += grapheme.len();
        }

        if let Some((range_start, range_end)) = self.paste_marker_range(self.line_text(line), col) {
            // Going down, a marker that starts on a row above is already passed
            col = if rows > 0 && range_start < start {
                range_end
            } else {
                range_start
            };
        }

        self.cursor_line = line;
        self.cursor_col = col;

        true
    }

    /// `moveCursorLeft()`.
    pub fn move_cursor_left(&mut self) -> bool {
        self.kill_ring.borrow_mut().reset_action();
        let mut line = self.current_line();
        if line.move_cursor_left() {
            self.cursor_col = self.column_outside_paste_markers(line.get_cursor());

            return true;
        }

        if self.cursor_line > 0 {
            self.cursor_line -= 1;
            self.cursor_col = self.line_text(self.cursor_line).len();

            return true;
        }

        false
    }

    /// `moveCursorRight()`.
    pub fn move_cursor_right(&mut self) -> bool {
        self.kill_ring.borrow_mut().reset_action();
        let mut line = self.current_line();
        if line.move_cursor_right() {
            self.cursor_col = self.column_outside_paste_markers(line.get_cursor());

            return true;
        }

        if self.cursor_line + 1 < self.lines.len() {
            self.cursor_line += 1;
            self.cursor_col = 0;

            return true;
        }

        false
    }

    /// `moveWordBackwards()`.
    pub fn move_word_backwards(&mut self) -> bool {
        self.kill_ring.borrow_mut().reset_action();
        let old_line = self.cursor_line;
        let old_col = self.cursor_col;

        if 0 == self.cursor_col {
            if self.cursor_line > 0 {
                self.cursor_line -= 1;
                self.cursor_col = self.line_text(self.cursor_line).len();
            }

            return self.cursor_line != old_line || self.cursor_col != old_col;
        }

        let mut line = self.current_line();
        line.move_word_backward();
        self.cursor_col = self.column_outside_paste_markers(line.get_cursor());

        self.cursor_line != old_line || self.cursor_col != old_col
    }

    /// `moveWordForwards()`.
    pub fn move_word_forwards(&mut self) -> bool {
        self.kill_ring.borrow_mut().reset_action();
        let old_line = self.cursor_line;
        let old_col = self.cursor_col;

        if self.cursor_col >= self.line_text(self.cursor_line).len() {
            if self.cursor_line + 1 < self.lines.len() {
                self.cursor_line += 1;
                self.cursor_col = 0;
            }

            return self.cursor_line != old_line || self.cursor_col != old_col;
        }

        let mut line = self.current_line();
        line.move_word_forward();
        self.cursor_col = self.column_outside_paste_markers(line.get_cursor());

        self.cursor_line != old_line || self.cursor_col != old_col
    }

    /// `jumpToChar()`: jump to the first occurrence of a character in the
    /// specified direction (`'forward'` or `'backward'`).
    /// Multi-line search. Case-sensitive. Skips the current cursor position.
    pub fn jump_to_char(&mut self, char: &[u8], direction: &str) -> bool {
        self.kill_ring.borrow_mut().reset_action();
        let is_forward = "forward" == direction;
        let line_count = self.lines.len();

        let line_indexes: Vec<usize> = if is_forward {
            (self.cursor_line..line_count).collect()
        } else {
            (0..=self.cursor_line).rev().collect()
        };

        for line_idx in line_indexes {
            let line = self.line_text(line_idx);
            let is_current_line = line_idx == self.cursor_line;

            let mut idx = if is_current_line {
                if is_forward {
                    let next_byte_offset = php::grapheme_extract(line, self.cursor_col)
                        .map_or(self.cursor_col, |(_, next)| next);
                    strpos(line, char, next_byte_offset)
                } else if 0 == self.cursor_col {
                    None
                } else {
                    strrpos(substr(line, 0, Some(int(self.cursor_col))), char)
                }
            } else if is_forward {
                strpos(line, char, 0)
            } else {
                strrpos(line, char)
            };

            // The text of a paste marker is not part of the document
            while let Some(at) = idx
                && let Some((range_start, range_end)) = self.paste_marker_range(line, at)
            {
                idx = if is_forward {
                    strpos(line, char, range_end)
                } else {
                    strrpos(substr(line, 0, Some(int(range_start))), char)
                };
            }

            if let Some(idx) = idx {
                self.cursor_line = line_idx;
                self.cursor_col = idx;

                return true;
            }
        }

        false
    }

    // --- Undo/Redo ---

    /// `undo()`.
    pub fn undo(&mut self) -> bool {
        let Some(snapshot) = self.undo_stack.pop() else {
            return false;
        };

        self.redo_stack.push(self.create_snapshot());

        self.undo_stack_bytes -= Self::snapshot_bytes(&snapshot);
        self.restore_snapshot(snapshot);
        self.kill_ring.borrow_mut().reset_all();

        true
    }

    /// `redo()`.
    pub fn redo(&mut self) -> bool {
        let Some(redone) = self.redo_stack.pop() else {
            return false;
        };

        let snapshot = self.create_snapshot();
        self.undo_stack_bytes += Self::snapshot_bytes(&snapshot);
        self.undo_stack.push(snapshot);

        self.restore_snapshot(redone);
        self.kill_ring.borrow_mut().reset_all();

        true
    }

    // --- Kill Ring ---

    /// `yank()`.
    pub fn yank(&mut self) -> bool {
        let Some(text) = self.kill_ring.borrow().peek().map(<[u8]>::to_vec) else {
            return false;
        };

        self.push_undo_snapshot();

        let start_line = self.cursor_line;
        let start_col = self.cursor_col;

        self.insert_text_at_cursor(&text);

        self.record_yank(start_line, start_col);

        true
    }

    /// `yankPop()`.
    pub fn yank_pop(&mut self) -> bool {
        if !self.kill_ring.borrow().can_yank_pop() {
            return false;
        }

        self.push_undo_snapshot();
        self.delete_yanked_text();

        let Some(text) = self.kill_ring.borrow_mut().rotate().map(<[u8]>::to_vec) else {
            return false;
        };

        let start_line = self.cursor_line;
        let start_col = self.cursor_col;

        self.insert_text_at_cursor(&text);

        self.record_yank(start_line, start_col);

        true
    }

    // --- Paste Handling ---

    /// `handlePaste()`: handle pasted content.
    ///
    /// Large pastes (>10 lines) create a marker for efficient display.
    pub fn handle_paste(&mut self, content: &[u8]) {
        let content = normalize_line_endings(&string_utils::decode_ctrl_letter_keys(
            &string_utils::sanitize_utf8(content),
        ));
        let content = string_utils::strip_control_bytes(&content);

        if content.is_empty() {
            return;
        }

        let line_count = explode_lines(&content).len();

        // For large pastes, create a marker
        if line_count > 10 {
            self.paste_count += 1;
            let id = random_hex_id();
            let marker =
                format!("[paste #{} +{line_count} lines <{id}>]", self.paste_count).into_bytes();
            self.paste_markers.push(PasteMarker {
                marker: marker.clone(),
                content,
            });
            self.insert_text(&marker);

            return;
        }

        // One paste is one edit: take a single snapshot and insert the whole
        // content in one go, so a later undo takes all of it back at once.
        self.push_undo_snapshot();
        self.kill_ring.borrow_mut().reset_action();

        self.insert_text_at_cursor(&content);
    }

    // --- Internal ---

    /// `$this->lines[$index]`: a line past the end reads as empty, as PHP's
    /// undefined key reads as null.
    fn line_text(&self, index: usize) -> &[u8] {
        self.lines.get(index).map_or(&[], Vec::as_slice)
    }

    /// `$this->lines[$index] = $text`: a line past the end is added.
    fn set_line(&mut self, index: usize, text: Vec<u8>) {
        if index >= self.lines.len() {
            self.lines.resize(index + 1, Vec::new());
        }
        self.lines[index] = text;
    }

    /// `array_splice($this->lines, $offset, $length, $replacement)`.
    fn splice_lines(&mut self, offset: usize, length: usize, replacement: Vec<Vec<u8>>) {
        let offset = offset.min(self.lines.len());
        let end = offset.saturating_add(length).min(self.lines.len());
        self.lines.splice(offset..end, replacement);
    }

    /// `insertTextAtCursor()`.
    fn insert_text_at_cursor(&mut self, text: &[u8]) {
        let text = normalize_line_endings(text);
        let lines = explode_lines(&text);

        let current_line = self.line_text(self.cursor_line).to_vec();
        let before = substr(&current_line, 0, Some(int(self.cursor_col)));
        let after = substr(&current_line, self.cursor_col, None);

        if 1 == lines.len() {
            self.set_line(self.cursor_line, [before, &text, after].concat());
            self.cursor_col += text.len();

            return;
        }

        self.set_line(self.cursor_line, [before, &lines[0]].concat());

        for (i, line) in lines.iter().enumerate().take(lines.len() - 1).skip(1) {
            self.splice_lines(self.cursor_line + i, 0, vec![line.clone()]);
        }

        let last = lines.last().map_or(&[][..], Vec::as_slice);
        let last_line_index = self.cursor_line + lines.len() - 1;
        self.splice_lines(last_line_index, 0, vec![[last, after].concat()]);

        self.cursor_line = last_line_index;
        self.cursor_col = last.len();
    }

    /// `columnOnCurrentLine()`: bring a byte offset onto the current line,
    /// and onto a character boundary within it.
    ///
    /// The cursor is a byte offset into one line, so carrying it to another
    /// line means clamping it to that line's length -- and a length is not a
    /// boundary. Landing between the bytes of a character leaves the next
    /// insert or delete free to cut it in half, which takes the whole document
    /// out of UTF-8.
    fn column_on_current_line(&self, col: i64) -> usize {
        let line = self.line_text(self.cursor_line);

        let Ok(col) = usize::try_from(col) else {
            return 0;
        };
        if col == 0 {
            return 0;
        }

        let length = line.len();
        if col >= length {
            return length;
        }

        let mut offset = 0;
        for grapheme in php::grapheme_str_split(line) {
            if offset + grapheme.len() > col {
                break;
            }
            offset += grapheme.len();
        }

        self.paste_marker_range(line, offset)
            .map_or(offset, |(start, _)| start)
    }

    /// `columnOutsidePasteMarkers()`: keep a move from the cursor to the
    /// given column, on the current line, from ending inside a paste marker.
    ///
    /// The marker stands for the pasted content only as long as it is whole.
    /// The move goes over it when it starts next to it or when only
    /// whitespace lies in between, and stops at its nearest edge otherwise.
    fn column_outside_paste_markers(&self, col: usize) -> usize {
        let line = self.line_text(self.cursor_line);
        let Some((start, end)) = self.paste_marker_range(line, col) else {
            return col;
        };

        let cursor_col = self.cursor_col;
        if col < cursor_col {
            return if has_non_whitespace(substr(line, end, Some(int(cursor_col) - int(end)))) {
                end
            } else {
                start
            };
        }

        if has_non_whitespace(substr(line, cursor_col, Some(int(start) - int(cursor_col)))) {
            start
        } else {
            end
        }
    }

    /// `pasteMarkerRange()`: the start and end offsets of the paste marker
    /// that has the given offset strictly inside it.
    fn paste_marker_range(&self, line: &[u8], offset: usize) -> Option<(usize, usize)> {
        self.paste_markers
            .iter()
            .find_map(|PasteMarker { marker, .. }| {
                let length = marker.len();
                let from = line.len().min((offset + 1).saturating_sub(length));
                strpos(line, marker, from)
                    .filter(|&start| start < offset)
                    .map(|start| (start, start + length))
            })
    }

    /// `deleteUpTo()`: delete the text between the cursor and the given
    /// column of the current line, and return it.
    fn delete_up_to(&mut self, col: usize) -> Vec<u8> {
        let line = self.line_text(self.cursor_line).to_vec();
        let start = self.cursor_col.min(col);
        let end = self.cursor_col.max(col);

        let kept = [substr(&line, 0, Some(int(start))), substr(&line, end, None)].concat();
        self.set_line(self.cursor_line, kept);
        self.cursor_col = start;

        substr(&line, start, Some(int(end) - int(start))).to_vec()
    }

    /// `currentLine()`.
    fn current_line(&self) -> Line {
        Line::new(self.line_text(self.cursor_line), int(self.cursor_col))
    }

    /// `applyLine()`.
    fn apply_line(&mut self, line: &Line) {
        self.set_line(self.cursor_line, line.get_text().to_vec());
        self.cursor_col = line.get_cursor();
    }

    /// `pushUndoSnapshot()`.
    fn push_undo_snapshot(&mut self) {
        let snapshot = self.create_snapshot();
        self.undo_stack_bytes += Self::snapshot_bytes(&snapshot);
        self.undo_stack.push(snapshot);

        if self.undo_stack.len() > 100 {
            let evicted = self.undo_stack.remove(0);
            self.undo_stack_bytes -= Self::snapshot_bytes(&evicted);
        }

        while self.undo_stack_bytes > MAX_UNDO_BYTES && self.undo_stack.len() > 1 {
            let evicted = self.undo_stack.remove(0);
            self.undo_stack_bytes -= Self::snapshot_bytes(&evicted);
        }

        self.redo_stack = Vec::new();
    }

    /// `snapshotBytes()`.
    fn snapshot_bytes(snapshot: &Snapshot) -> usize {
        snapshot.lines.iter().map(Vec::len).sum()
    }

    /// `createSnapshot()`.
    fn create_snapshot(&self) -> Snapshot {
        Snapshot {
            lines: self.lines.clone(),
            cursor_line: self.cursor_line,
            cursor_col: self.cursor_col,
        }
    }

    /// `restoreSnapshot()`.
    fn restore_snapshot(&mut self, snapshot: Snapshot) {
        self.lines = snapshot.lines;
        self.cursor_line = snapshot.cursor_line;
        self.cursor_col = snapshot.cursor_col;
    }

    /// `$this->killRing->recordYank([...])` from the start of the yanked
    /// text to the cursor.
    fn record_yank(&mut self, start_line: usize, start_col: usize) {
        self.kill_ring.borrow_mut().record_yank(YankRange {
            start_line: int(start_line),
            start_col: int(start_col),
            end_line: int(self.cursor_line),
            end_col: int(self.cursor_col),
        });
    }

    /// `deleteYankedText()`.
    fn delete_yanked_text(&mut self) {
        let Some(range) = self.kill_ring.borrow().get_last_yank_range() else {
            return;
        };

        let offset = |value: i64| usize::try_from(value).unwrap_or(0);
        let start_line = offset(range.start_line);
        let start_col = offset(range.start_col);
        let end_line = offset(range.end_line);
        let end_col = offset(range.end_col);

        if start_line == end_line {
            let line = self.line_text(start_line);
            let kept = [
                substr(line, 0, Some(int(start_col))),
                substr(line, end_col, None),
            ]
            .concat();
            self.set_line(start_line, kept);
        } else {
            let start_text = substr(self.line_text(start_line), 0, Some(int(start_col)));
            let end_text = substr(self.line_text(end_line), end_col, None);
            let joined = [start_text, end_text].concat();
            self.set_line(start_line, joined);

            let remove_count = end_line.saturating_sub(start_line);
            self.splice_lines(start_line + 1, remove_count, Vec::new());
        }

        self.cursor_line = start_line;
        self.cursor_col = start_col;
    }

    /// `expandPasteMarkers()`: `strtr()` of each marker to its content.
    fn expand_paste_markers(&self, text: &[u8]) -> Vec<u8> {
        if self.paste_markers.is_empty() {
            return text.to_vec();
        }

        // strtr() tries the longest keys first, and a later duplicate key wins.
        let mut replacements: Vec<&PasteMarker> = Vec::new();
        for paste_marker in &self.paste_markers {
            replacements.retain(|r| r.marker != paste_marker.marker);
            replacements.push(paste_marker);
        }
        replacements.sort_by_key(|r| std::cmp::Reverse(r.marker.len()));

        let mut out = Vec::with_capacity(text.len());
        let mut i = 0;
        while i < text.len() {
            if let Some(replacement) = replacements
                .iter()
                .find(|r| !r.marker.is_empty() && text[i..].starts_with(&r.marker))
            {
                out.extend_from_slice(&replacement.content);
                i += replacement.marker.len();
            } else {
                out.push(text[i]);
                i += 1;
            }
        }
        out
    }
}
