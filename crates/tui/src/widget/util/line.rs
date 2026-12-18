//! `Symfony\Component\Tui\Widget\Util\Line`: a grapheme-aware single-line
//! text buffer with cursor position.
//!
//! Encapsulates text content and a byte-offset cursor. Every editing method
//! mutates internal state and returns whether the operation had an effect,
//! letting the caller decide whether to invalidate, push undo snapshots,
//! etc.
//!
//! Both `InputWidget` (single-line) and `EditorWidget` (multi-line, per-line)
//! delegate grapheme-level operations here.
//!
//! Upstream: symfony/tui Widget/Util/Line.php

use super::word_navigator;
use crate::php;

/// `Line`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Line {
    text: Vec<u8>,
    cursor: usize,
}

/// `max(0, min($cursor, $len))`.
fn clamp(cursor: i64, len: usize) -> usize {
    usize::try_from(cursor).map_or(0, |cursor| cursor.min(len))
}

impl Line {
    /// `new Line($text, $cursor)`: the cursor is clamped to the text.
    #[must_use]
    pub fn new(text: impl Into<Vec<u8>>, cursor: i64) -> Self {
        let text = text.into();
        let cursor = clamp(cursor, text.len());
        Self { text, cursor }
    }

    /// `getText()`.
    #[must_use]
    pub fn get_text(&self) -> &[u8] {
        &self.text
    }

    /// `getCursor()`: a byte offset.
    #[must_use]
    pub fn get_cursor(&self) -> usize {
        self.cursor
    }

    /// `setText()`: the cursor moves back to the end of a shorter text.
    pub fn set_text(&mut self, text: impl Into<Vec<u8>>) {
        self.text = text.into();
        self.cursor = self.cursor.min(self.text.len());
    }

    /// `setCursor()`: the cursor is clamped to the text.
    pub fn set_cursor(&mut self, cursor: i64) {
        self.cursor = clamp(cursor, self.text.len());
    }

    /// Insert text at the cursor position.
    pub fn insert(&mut self, insertion: &[u8]) {
        self.text
            .splice(self.cursor..self.cursor, insertion.iter().copied());
        self.cursor += insertion.len();
    }

    /// Delete one grapheme backward (backspace).
    pub fn delete_char_backward(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }

        let Some(last_grapheme) = php::grapheme_str_split(&self.text[..self.cursor])
            .last()
            .map(|grapheme| grapheme.len())
        else {
            return false;
        };

        self.text.drain(self.cursor - last_grapheme..self.cursor);
        self.cursor -= last_grapheme;

        true
    }

    /// Delete one grapheme forward (delete key).
    pub fn delete_char_forward(&mut self) -> bool {
        if self.cursor >= self.text.len() {
            return false;
        }

        let Some(first_grapheme) = php::grapheme_str_split(&self.text[self.cursor..])
            .first()
            .map(|grapheme| grapheme.len())
        else {
            return false;
        };

        self.text.drain(self.cursor..self.cursor + first_grapheme);

        true
    }

    /// Move one grapheme to the left.
    pub fn move_cursor_left(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }

        let Some(last_grapheme) = php::grapheme_str_split(&self.text[..self.cursor])
            .last()
            .map(|grapheme| grapheme.len())
        else {
            return false;
        };

        self.cursor -= last_grapheme;

        true
    }

    /// Move one grapheme to the right.
    pub fn move_cursor_right(&mut self) -> bool {
        if self.cursor >= self.text.len() {
            return false;
        }

        let Some(first_grapheme) = php::grapheme_str_split(&self.text[self.cursor..])
            .first()
            .map(|grapheme| grapheme.len())
        else {
            return false;
        };

        self.cursor += first_grapheme;

        true
    }

    /// Move cursor to the beginning of the line.
    pub fn move_cursor_to_start(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }

        self.cursor = 0;

        true
    }

    /// Move cursor to the end of the line.
    pub fn move_cursor_to_end(&mut self) -> bool {
        let end = self.text.len();
        if self.cursor == end {
            return false;
        }

        self.cursor = end;

        true
    }

    /// Move cursor one word backward.
    pub fn move_word_backward(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }

        let new_cursor = word_navigator::skip_word_backward(&self.text, self.cursor);
        if self.cursor == new_cursor {
            return false;
        }

        self.cursor = new_cursor;

        true
    }

    /// Move cursor one word forward.
    pub fn move_word_forward(&mut self) -> bool {
        if self.cursor >= self.text.len() {
            return false;
        }

        let new_cursor = word_navigator::skip_word_forward(&self.text, self.cursor);
        if self.cursor == new_cursor {
            return false;
        }

        self.cursor = new_cursor;

        true
    }

    /// Delete one word backward and return the deleted text.
    pub fn delete_word_backward(&mut self) -> Vec<u8> {
        if self.cursor == 0 {
            return Vec::new();
        }

        let delete_from = word_navigator::skip_word_backward(&self.text, self.cursor);
        let deleted_text = self.text.drain(delete_from..self.cursor).collect();
        self.cursor = delete_from;

        deleted_text
    }

    /// Delete one word forward and return the deleted text.
    pub fn delete_word_forward(&mut self) -> Vec<u8> {
        if self.cursor >= self.text.len() {
            return Vec::new();
        }

        let delete_to = word_navigator::skip_word_forward(&self.text, self.cursor);

        self.text.drain(self.cursor..delete_to).collect()
    }

    /// Delete from cursor to end of line and return the deleted text.
    pub fn delete_to_end(&mut self) -> Vec<u8> {
        self.text.split_off(self.cursor)
    }

    /// Delete from start of line to cursor and return the deleted text.
    pub fn delete_to_start(&mut self) -> Vec<u8> {
        let deleted_text = self.text.drain(..self.cursor).collect();
        self.cursor = 0;

        deleted_text
    }
}
