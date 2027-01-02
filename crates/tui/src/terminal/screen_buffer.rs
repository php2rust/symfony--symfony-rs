//! Port of `Symfony\Component\Tui\Terminal\ScreenBuffer`: a small terminal
//! emulator that reads ANSI output and keeps the screen that a user sees.
//!
//! Upstream: symfony/tui Terminal/ScreenBuffer.php

use indexmap::IndexMap;

use crate::ansi::screen_buffer_html_renderer::shows;
use crate::ansi::{AnsiCodeTracker, AnsiUtils};
use crate::php;

/// One screen cell: a grapheme (empty for the continuation cell of a wide
/// character) and the SGR codes active when it was written.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cell {
    /// The grapheme; empty on a wide character's continuation cell.
    pub char: Vec<u8>,
    /// The active codes, such as `"\x1b[1;32m"`, or empty.
    pub style: Vec<u8>,
}

impl Cell {
    fn blank() -> Self {
        Self {
            char: b" ".to_vec(),
            style: Vec::new(),
        }
    }
}

/// One screen row: the cells by column, in PHP's key order (columns that
/// were never written or were erased are absent, like unset keys).
pub type Row = IndexMap<i64, Cell>;

/// The rows by number, in PHP's key order. Rows `0..height`, unless a
/// zero-height buffer was written to (see `scroll_up()`).
pub type Rows = IndexMap<i64, Row>;

/// `ScreenBuffer`.
#[derive(Clone, Debug)]
pub struct ScreenBuffer {
    cells: Rows,
    scrollback: Vec<Row>,
    cursor_row: i64,
    cursor_col: i64,
    width: i64,
    height: i64,
    style_tracker: AnsiCodeTracker,
}

impl Default for ScreenBuffer {
    fn default() -> Self {
        Self::new(80, 24)
    }
}

impl ScreenBuffer {
    /// `new ScreenBuffer($width, $height)`.
    pub fn new(width: i64, height: i64) -> Self {
        let mut buffer = Self {
            cells: Rows::new(),
            scrollback: Vec::new(),
            cursor_row: 0,
            cursor_col: 0,
            width,
            height,
            style_tracker: AnsiCodeTracker::new(),
        };
        buffer.clear();
        buffer
    }

    /// Clears the screen buffer.
    pub fn clear(&mut self) {
        self.cells = (0..self.height).map(|row| (row, Row::new())).collect();
        self.cursor_row = 0;
        self.cursor_col = 0;
        self.style_tracker.reset();
    }

    /// Processes terminal output and updates the screen buffer.
    pub fn write(&mut self, data: &[u8]) {
        let len = data.len();
        let mut i = 0;
        while i < len {
            let char = data[i];
            match char {
                0x1b => {
                    i += self.parse_escape_sequence(data, i);
                    continue;
                }
                b'\r' => self.cursor_col = 0,
                b'\n' => {
                    self.cursor_row += 1;
                    self.cursor_col = 0;
                    if self.cursor_row >= self.height {
                        self.scroll_up();
                        self.cursor_row = self.height - 1;
                    }
                }
                b'\t' => {
                    let spaces = 8 - self.cursor_col.rem_euclid(8);
                    let mut j = 0;
                    while j < spaces && self.cursor_col < self.width {
                        self.put_char(b" ");
                        j += 1;
                    }
                }
                0x08 => {
                    if self.cursor_col > 0 {
                        self.cursor_col -= 1;
                    }
                }
                0x7f => {
                    if self.cursor_col > 0 {
                        self.cursor_col -= 1;
                        let col = self.cursor_col;
                        self.row_entry(self.cursor_row).insert(col, Cell::blank());
                    }
                }
                c if c < 32 => {}
                // Skip bytes that cannot start a UTF-8 character
                0x80..=0xc1 | 0xf5.. => {}
                _ => {
                    match php::grapheme_extract(data, i) {
                        Some((grapheme, next)) => {
                            self.put_char(grapheme);
                            i = next;
                        }
                        None => i += 1,
                    }
                    continue;
                }
            }
            i += 1;
        }
    }

    /// The screen content without styles, up to the last non-empty line.
    pub fn get_screen(&self) -> Vec<u8> {
        let mut result = Vec::new();
        let mut last_non_empty = None;
        for row in 0..self.height {
            let text = self.get_line_text(row);
            let trimmed = php_rtrim(&text).to_vec();
            if !trimmed.is_empty() {
                last_non_empty = Some(result.len());
            }
            result.push(trimmed);
        }
        match last_non_empty {
            Some(last) => result[..=last].join(&b'\n'),
            None => Vec::new(),
        }
    }

    /// The screen content with ANSI styles, up to the last non-empty line.
    pub fn get_styled_screen(&self) -> Vec<u8> {
        let mut result = Vec::new();
        let mut last_non_empty = None;
        for row in 0..self.height {
            let line = self.get_line_styled(row);
            if self.row(row).is_some_and(|cells| cells.values().any(shows)) {
                last_non_empty = Some(result.len());
            }
            result.push(php_rtrim(&line).to_vec());
        }
        match last_non_empty {
            Some(last) => result[..=last].join(&b'\n'),
            None => Vec::new(),
        }
    }

    /// The screen lines, without styles.
    pub fn get_lines(&self) -> Vec<Vec<u8>> {
        (0..self.height)
            .map(|row| self.get_line_text(row))
            .collect()
    }

    /// The lines that scrolled off the top of the screen, oldest first.
    pub fn get_scrollback(&self) -> Vec<Vec<u8>> {
        self.scrollback.iter().map(render_cells).collect()
    }

    /// The cursor row. Rust only: upstream's tests read the private
    /// `$cursorRow` by reflection.
    pub const fn get_cursor_row(&self) -> i64 {
        self.cursor_row
    }

    /// The cells, row by row.
    pub fn get_cells(&self) -> &Rows {
        &self.cells
    }

    /// The screen height.
    pub fn get_height(&self) -> i64 {
        self.height
    }

    fn row(&self, row: i64) -> Option<&Row> {
        self.cells.get(&row)
    }

    /// `$this->cells[$row]`, created empty when it is not set.
    fn row_entry(&mut self, row: i64) -> &mut Row {
        self.cells.entry(row).or_default()
    }

    fn get_line_text(&self, row: i64) -> Vec<u8> {
        self.row(row).map_or_else(Vec::new, render_cells)
    }

    fn get_line_styled(&self, row: i64) -> Vec<u8> {
        let Some(cells) = self.row(row) else {
            return Vec::new();
        };
        let Some(&max_col) = cells.keys().max() else {
            return Vec::new();
        };
        let blank = Cell::blank();
        let mut line = Vec::new();
        let mut last_style: &[u8] = b"";
        for col in 0..=max_col {
            let cell = cells.get(&col).unwrap_or(&blank);
            if cell.char.is_empty() {
                continue;
            }
            if cell.style != last_style {
                if !last_style.is_empty() {
                    line.extend_from_slice(b"\x1b[0m");
                }
                line.extend_from_slice(&cell.style);
                last_style = &cell.style;
            }
            line.extend_from_slice(&cell.char);
        }
        if !last_style.is_empty() {
            line.extend_from_slice(b"\x1b[0m");
        }
        line
    }

    fn put_char(&mut self, char: &[u8]) {
        if self.cursor_row < 0 || self.cursor_row >= self.height {
            return;
        }
        let cursor_col = self.cursor_col;
        let width = self.width;
        let style = self.style_tracker.get_active_codes();
        let char_width = i64::try_from(AnsiUtils::grapheme_width(char)).unwrap_or(i64::MAX);
        let row = self.row_entry(self.cursor_row);

        // Fill the gaps with spaces, unless the row is contiguous up to the
        // cursor (see the upstream comment on erased cells).
        if i64::try_from(row.len()).ok() != Some(cursor_col) {
            for col in 0..cursor_col {
                row.entry(col).or_insert_with(Cell::blank);
            }
        }

        // A wide character that does not fit at the right edge is skipped.
        if char_width > 1 && cursor_col + char_width > width {
            return;
        }

        // Clean up the wide character fragments in the cells written over.
        for w in 0..char_width {
            let col = cursor_col + w;
            let Some(cell) = row.get(&col) else {
                continue;
            };
            if cell.char.is_empty() {
                if col > 0
                    && let Some(left) = row.get_mut(&(col - 1))
                    && !left.char.is_empty()
                    && left.char != b" "
                {
                    *left = Cell::blank();
                }
            } else if cell.char != b" "
                && let Some(right) = row.get_mut(&(col + 1))
                && right.char.is_empty()
            {
                *right = Cell::blank();
            }
        }

        row.insert(
            cursor_col,
            Cell {
                char: char.to_vec(),
                style: style.clone(),
            },
        );
        for w in 1..char_width {
            row.insert(
                cursor_col + w,
                Cell {
                    char: Vec::new(),
                    style: style.clone(),
                },
            );
        }
        self.cursor_col += char_width;
    }

    /// `array_shift()` takes the first row whatever its key and renumbers the
    /// rest from 0; the new row is appended after them.
    fn scroll_up(&mut self) {
        let first = self.cells.shift_remove_index(0).map(|(_, row)| row);
        self.scrollback.push(first.unwrap_or_default());
        let rows = std::mem::take(&mut self.cells).into_values();
        self.cells = (0..).zip(rows).collect();
        let next = i64::try_from(self.cells.len()).unwrap_or(i64::MAX);
        self.cells.insert(next, Row::new());
    }

    fn parse_escape_sequence(&mut self, data: &[u8], start: usize) -> usize {
        let len = data.len();
        if start + 1 >= len {
            return 1;
        }
        let next = data[start + 1];
        if next == b'[' {
            return self.parse_csi_sequence(data, start);
        }
        if matches!(next, b']' | b'P' | b'_' | b'^' | b'X') {
            return parse_string_sequence(data, start);
        }
        if (0x20..=0x2f).contains(&next) {
            let mut j = start + 2;
            while j < len && (0x20..=0x2f).contains(&data[j]) {
                j += 1;
            }
            if j < len && (0x30..=0x7e).contains(&data[j]) {
                return j + 1 - start;
            }
            return len - start;
        }
        if (0x30..=0x7e).contains(&next) {
            return 2;
        }
        1
    }

    fn parse_csi_sequence(&mut self, data: &[u8], start: usize) -> usize {
        let len = data.len();
        let mut i = start + 2;
        let params_start = i;
        while i < len && (0x30..=0x3f).contains(&data[i]) {
            i += 1;
        }
        let params = &data[params_start..i];
        while i < len && (0x20..=0x2f).contains(&data[i]) {
            i += 1;
        }
        if i >= len {
            return i - start;
        }
        let final_byte = data[i];
        let consumed = i - start + 1;

        let param_str = params.strip_prefix(b"?").unwrap_or(params);
        let nums: Vec<i64> = if param_str.is_empty() {
            Vec::new()
        } else {
            param_str.split(|&b| b == b';').map(php::php_int).collect()
        };
        let n = || nums.first().copied().unwrap_or(1).max(1);

        match final_byte {
            b'A' => self.cursor_row = (self.cursor_row.saturating_sub(n())).max(0),
            b'B' => {
                self.cursor_row = (self.height - 1).min(self.cursor_row.saturating_add(n()));
            }
            b'C' => {
                self.cursor_col = (self.width - 1).min(self.cursor_col.saturating_add(n()));
            }
            b'D' => self.cursor_col = (self.cursor_col.saturating_sub(n())).max(0),
            b'G' => {
                let col = nums.first().copied().unwrap_or(1).saturating_sub(1);
                self.cursor_col = col.min(self.width - 1).max(0);
            }
            b'H' | b'f' => {
                let row = nums.first().copied().unwrap_or(1).saturating_sub(1);
                let col = nums.get(1).copied().unwrap_or(1).saturating_sub(1);
                self.cursor_row = row.min(self.height - 1).max(0);
                self.cursor_col = col.min(self.width - 1).max(0);
            }
            b'J' => self.erase_in_display(nums.first().copied().unwrap_or(0)),
            b'K' => self.erase_in_line(nums.first().copied().unwrap_or(0)),
            b'm' => {
                let mut code = b"\x1b[".to_vec();
                code.extend_from_slice(param_str);
                code.push(b'm');
                self.style_tracker.process(&code);
            }
            _ => {}
        }
        consumed
    }

    fn erase_in_display(&mut self, mode: i64) {
        let erased = self.get_erased_cells(0, self.width - 1);
        match mode {
            0 => {
                self.erase_in_line(0);
                for i in self.cursor_row + 1..self.height {
                    self.cells.insert(i, erased.clone());
                }
            }
            1 => {
                for i in 0..self.cursor_row {
                    self.cells.insert(i, erased.clone());
                }
                self.erase_in_line(1);
            }
            2 | 3 => {
                if mode == 3 {
                    self.scrollback.clear();
                }
                for i in 0..self.height {
                    self.cells.insert(i, erased.clone());
                }
            }
            _ => {}
        }
    }

    fn erase_in_line(&mut self, mode: i64) {
        let cursor_col = self.cursor_col;
        let last_col = self.width - 1;
        let erased = match mode {
            0 => self.get_erased_cells(cursor_col, last_col),
            1 => self.get_erased_cells(0, cursor_col.min(last_col)),
            2 => self.get_erased_cells(0, last_col),
            _ => Row::new(),
        };
        let row = self.row_entry(self.cursor_row);
        match mode {
            0 => {
                if cursor_col > 0 && row.get(&cursor_col).is_some_and(|c| c.char.is_empty()) {
                    row.shift_remove(&(cursor_col - 1));
                }
                row.retain(|&col, _| col < cursor_col);
            }
            1 => {
                row.retain(|&col, _| col > cursor_col);
                if row
                    .get(&(cursor_col + 1))
                    .is_some_and(|c| c.char.is_empty())
                {
                    row.shift_remove(&(cursor_col + 1));
                }
            }
            2 => row.clear(),
            _ => {}
        }
        for (col, cell) in erased {
            row.entry(col).or_insert(cell);
        }
    }

    /// The cells left by an erase: spaces with the current background, as
    /// in terminals, or none without a background.
    fn get_erased_cells(&self, first_col: i64, last_col: i64) -> Row {
        let style = self.style_tracker.get_background_code();
        if style.is_empty() {
            return Row::new();
        }

        (first_col..=last_col)
            .map(|col| {
                let cell = Cell {
                    char: b" ".to_vec(),
                    style: style.clone(),
                };
                (col, cell)
            })
            .collect()
    }
}

/// The text of a row of cells, with a space for each absent column and no
/// continuation cells.
fn render_cells(cells: &Row) -> Vec<u8> {
    let Some(&max_col) = cells.keys().max() else {
        return Vec::new();
    };
    let mut line = Vec::new();
    for col in 0..=max_col {
        match cells.get(&col) {
            Some(cell) => line.extend_from_slice(&cell.char),
            None => line.push(b' '),
        }
    }
    line
}

/// `rtrim()` with PHP's default characters.
fn php_rtrim(s: &[u8]) -> &[u8] {
    let end = s
        .iter()
        .rposition(|b| !b" \t\n\r\0\x0B".contains(b))
        .map_or(0, |i| i + 1);
    &s[..end]
}

fn parse_string_sequence(data: &[u8], start: usize) -> usize {
    let len = data.len();
    let mut i = start + 2;
    while i < len {
        if data[i] == 0x07 {
            return i - start + 1;
        }
        if data[i] == 0x1b && i + 1 < len && data[i + 1] == b'\\' {
            return i - start + 2;
        }
        i += 1;
    }
    len - start
}
