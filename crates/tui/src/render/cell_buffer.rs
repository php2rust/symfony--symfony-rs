//! `Symfony\Component\Tui\Render\CellBuffer`: a 2D grid of terminal cells
//! for efficient compositing and rendering.
//!
//! Each cell stores: character (grapheme), display width, foreground color,
//! background color, and text attributes (bold, italic, etc.).
//!
//! ## Usage
//!
//! Create a buffer, write ANSI-styled lines into regions, then serialize
//! back to ANSI strings.
//!
//! Upstream: symfony/tui Render/CellBuffer.php

use php2rs_compatibility_tools::value::numeric::float_to_string;

use crate::ansi::ansi_code_tracker::colon_color;
use crate::ansi::ansi_utils::{self, TAB_WIDTH};
use crate::exception::{Exception, Result};
use crate::php;

/// `CellBuffer::ATTR_BOLD`.
pub const ATTR_BOLD: u8 = 1;
/// `CellBuffer::ATTR_DIM`.
pub const ATTR_DIM: u8 = 2;
/// `CellBuffer::ATTR_ITALIC`.
pub const ATTR_ITALIC: u8 = 4;
/// `CellBuffer::ATTR_UNDERLINE`.
pub const ATTR_UNDERLINE: u8 = 8;
/// `CellBuffer::ATTR_BLINK`.
pub const ATTR_BLINK: u8 = 16;
/// `CellBuffer::ATTR_REVERSE`.
pub const ATTR_REVERSE: u8 = 32;
/// `CellBuffer::ATTR_STRIKETHROUGH`.
pub const ATTR_STRIKETHROUGH: u8 = 64;

/// The SGR state of a cell: foreground and background color codes (e.g.
/// "38;2;255;0;0", or "" for default) and the attribute bitmask.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Sgr {
    fg: String,
    bg: String,
    attrs: u8,
}

impl Sgr {
    fn is_default(&self) -> bool {
        self.fg.is_empty() && self.bg.is_empty() && self.attrs == 0
    }
}

/// One cell of the grid.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Cell {
    /// Character/grapheme, with the zero-width graphemes that joined it.
    char: Vec<u8>,
    /// Display width: 1 for normal, 2 for CJK, 0 for continuation.
    width: usize,
    sgr: Sgr,
}

impl Cell {
    fn blank() -> Self {
        Self {
            char: vec![b' '],
            width: 1,
            sgr: Sgr::default(),
        }
    }
}

/// A number of an SGR sequence. PHP reads the digits into an int, which
/// turns into a float once it overflows.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Code {
    Int(i64),
    Float(f64),
}

impl Code {
    /// `$num * 10 + \ord($ch) - 48`.
    #[expect(
        clippy::cast_precision_loss,
        reason = "PHP's int to float conversion on overflow, which rounds the same way"
    )]
    fn push_digit(self, digit: u8) -> Self {
        let ord = i64::from(digit);
        let ord_float = f64::from(digit);
        match self {
            Self::Int(num) => match num.checked_mul(10) {
                None => Self::Float(num as f64 * 10.0 + ord_float - 48.0),
                Some(tens) => match tens.checked_add(ord) {
                    None => Self::Float(tens as f64 + ord_float - 48.0),
                    Some(sum) => Self::Int(sum - 48),
                },
            },
            Self::Float(num) => Self::Float(num * 10.0 + ord_float - 48.0),
        }
    }

    /// The int, where `===` compares with one.
    fn int(self) -> Option<i64> {
        match self {
            Self::Int(num) => Some(num),
            Self::Float(_) => None,
        }
    }

    /// `(string)` of the number.
    fn to_php_string(self) -> String {
        match self {
            Self::Int(num) => num.to_string(),
            Self::Float(num) => float_to_string(num),
        }
    }
}

/// A parameter of an SGR sequence: a number, or one with colons, kept as is.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Param<'a> {
    Number(Code),
    Colons(&'a [u8]),
}

impl Param<'_> {
    /// The int, where `===` compares with one.
    fn int(self) -> Option<i64> {
        match self {
            Self::Number(code) => code.int(),
            Self::Colons(_) => None,
        }
    }

    /// The parameter in a string concatenation.
    fn to_php_string(self) -> String {
        match self {
            Self::Number(code) => code.to_php_string(),
            Self::Colons(param) => String::from_utf8_lossy(param).into_owned(),
        }
    }
}

/// The cursor position found while parsing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CursorPosition {
    /// `row`.
    pub row: usize,
    /// `col`: the cell index.
    pub col: usize,
}

/// `CellBuffer`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellBuffer {
    width: usize,
    height: usize,
    /// Indexed by (row * width + col).
    cells: Vec<Cell>,
    /// Whether a wide character has been placed, so writes have to repair
    /// cell pairs.
    has_wide_chars: bool,
    cursor: Option<CursorPosition>,
}

impl CellBuffer {
    /// `new CellBuffer($width, $height)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` when a dimension is below 1.
    pub fn new(width: i64, height: i64) -> Result<Self> {
        let invalid = || {
            Exception::InvalidArgument(format!(
                "CellBuffer dimensions must be at least 1x1, got {width}x{height}"
            ))
        };
        if width < 1 || height < 1 {
            return Err(invalid());
        }
        let (Ok(w), Ok(h)) = (usize::try_from(width), usize::try_from(height)) else {
            return Err(invalid());
        };
        let size = w.checked_mul(h).ok_or_else(invalid)?;

        Ok(Self {
            width: w,
            height: h,
            cells: vec![Cell::blank(); size],
            has_wide_chars: false,
            cursor: None,
        })
    }

    /// `getWidth()`.
    #[must_use]
    pub fn get_width(&self) -> usize {
        self.width
    }

    /// `getHeight()`.
    #[must_use]
    pub fn get_height(&self) -> usize {
        self.height
    }

    /// Put a character with its style into a cell; with `transparent`, a
    /// style with no background keeps the cell's background.
    fn put(&mut self, idx: usize, char: &[u8], width: usize, sgr: &Sgr, transparent: bool) {
        let cell = &mut self.cells[idx];
        cell.char.clear();
        cell.char.extend_from_slice(char);
        cell.width = width;
        cell.sgr.fg.clone_from(&sgr.fg);
        if !(transparent && sgr.bg.is_empty()) {
            cell.sgr.bg.clone_from(&sgr.bg);
        }
        cell.sgr.attrs = sgr.attrs;
    }

    /// Write ANSI-formatted lines into the buffer at the given position.
    ///
    /// Lines are parsed: ANSI escape codes are interpreted and stored as
    /// cell attributes; visible characters are placed into the grid.
    ///
    /// When `transparent` is true, cells with no explicit background
    /// preserve the existing buffer background (transparency). Cells that are
    /// plain spaces with default fg/bg/attrs are fully transparent and leave
    /// the buffer cell entirely unchanged.
    #[expect(clippy::too_many_lines, reason = "mirrors the single PHP method")]
    pub fn write_ansi_lines<L: AsRef<[u8]>>(
        &mut self,
        lines: &[L],
        start_row: i64,
        start_col: i64,
        transparent: bool,
    ) {
        let width = self.width;
        let Ok(start_col) = usize::try_from(start_col.max(0)) else {
            return;
        };

        for (line_index, line) in lines.iter().enumerate() {
            let line = line.as_ref();
            let row =
                i64::try_from(line_index).map_or(i64::MAX, |index| start_row.saturating_add(index));
            let Ok(row) = usize::try_from(row) else {
                continue;
            };
            if row >= self.height {
                continue;
            }

            // Reset SGR state at the start of each line.
            // Widget render methods produce independent lines, each with their
            // own SGR codes; state must not leak between lines.
            let mut sgr = Sgr::default();

            let mut col = start_col;
            let mut i = 0;
            let len = line.len();
            let row_offset = row * width;
            let has_high_byte = line.iter().any(|&b| b >= 0x80);

            while i < len && col < width {
                let ord = line[i];

                // Fast path: ASCII printable (0x20-0x7E), most common case.
                // A following high byte may be a combining mark that belongs
                // to this character, so leave that case to grapheme_extract().
                if (0x20..=0x7e).contains(&ord)
                    && (!has_high_byte || line.get(i + 1).is_none_or(|&next| next < 0x80))
                {
                    // In transparent mode, skip fully unstyled spaces (fully transparent cell)
                    if transparent && ord == b' ' && sgr.is_default() {
                        col += 1;
                        i += 1;
                        continue;
                    }
                    if self.has_wide_chars {
                        self.blank_wide_char_at(row_offset, col);
                    }
                    self.put(row_offset + col, &[ord], 1, &sgr, transparent);
                    col += 1;
                    i += 1;
                    continue;
                }

                // Escape sequence
                if ord == 0x1b {
                    let next = line.get(i + 1).copied();

                    if next == Some(b'[') {
                        // CSI sequence: ESC [ <param bytes 0x30-0x3F>* <intermediate bytes 0x20-0x2F>* <final byte 0x40-0x7E>
                        let mut j = i + 2;
                        while j < len && (0x30..=0x3f).contains(&line[j]) {
                            j += 1;
                        }
                        while j < len && (0x20..=0x2f).contains(&line[j]) {
                            j += 1;
                        }
                        if j >= len || !(0x40..=0x7e).contains(&line[j]) {
                            // Malformed CSI, skip ESC and [ entirely
                            i = j;
                            continue;
                        }
                        // Only parse SGR (ends with 'm')
                        if line[j] == b'm' {
                            parse_sgr_inline(&line[i + 2..j], &mut sgr);
                        }
                        i = j + 1;
                        continue;
                    }

                    if next == Some(b'_') {
                        // APC sequence: ESC _ ... BEL or ESC _ ... ST
                        let Some(apc_end) = string_end(line, i + 2) else {
                            i += 1;
                            continue;
                        };
                        // Check for cursor marker: ESC _ p i : c
                        if i + 5 < len && &line[i + 2..i + 6] == b"pi:c" {
                            self.cursor = Some(CursorPosition { row, col });
                        }
                        i = apc_end;
                        continue;
                    }

                    // String sequences: OSC (ESC ]), DCS (ESC P), PM (ESC ^), SOS (ESC X)
                    if matches!(next, Some(b']' | b'P' | b'^' | b'X')) {
                        i = string_end(line, i + 2).unwrap_or(i + 1);
                        continue;
                    }

                    let Some(next) = next else {
                        i += 1;
                        continue;
                    };

                    // nF announced sequences: ESC + intermediate bytes (0x20-0x2F)+ + final byte (0x30-0x7E)
                    if (0x20..=0x2f).contains(&next) {
                        let mut j = i + 2;
                        while j < len && (0x20..=0x2f).contains(&line[j]) {
                            j += 1;
                        }
                        i = if j < len && (0x30..=0x7e).contains(&line[j]) {
                            j + 1
                        } else {
                            i + 1
                        };
                        continue;
                    }

                    // Fe (0x40-0x5F), Fp (0x30-0x3F), Fs (0x60-0x7E) two-byte sequences
                    if (0x30..=0x7e).contains(&next) {
                        i += 2;
                        continue;
                    }

                    // Unknown escape, skip ESC byte
                    i += 1;
                    continue;
                }

                // Tab
                if ord == b'\t' {
                    for _ in 0..TAB_WIDTH {
                        if col >= width {
                            break;
                        }
                        if transparent && sgr.is_default() {
                            col += 1;
                            continue;
                        }
                        if self.has_wide_chars {
                            self.blank_wide_char_at(row_offset, col);
                        }
                        self.put(row_offset + col, b" ", 1, &sgr, transparent);
                        col += 1;
                    }
                    i += 1;
                    continue;
                }

                // Other control characters, skip
                if ord < 0x20 {
                    i += 1;
                    continue;
                }

                // Bytes that cannot start a UTF-8 character, skip
                if matches!(ord, 0x80..=0xc1 | 0xf5..) {
                    i += 1;
                    continue;
                }

                // Multi-byte / Unicode: use grapheme_extract for correctness
                let Some((grapheme, next_pos)) = php::grapheme_extract(line, i) else {
                    i += 1;
                    continue;
                };

                // Calculate display width
                let char_width = ansi_utils::grapheme_width(grapheme);

                // A zero-width grapheme gets no cell of its own: it joins the character before it, and is dropped at the start of a row
                if char_width == 0 {
                    if col > 0 {
                        let mut lead = row_offset + col - 1;
                        while lead > row_offset && self.cells[lead].width == 0 {
                            lead -= 1;
                        }
                        self.cells[lead].char.extend_from_slice(grapheme);
                    }
                    i = next_pos;
                    continue;
                }

                // Check if it fits
                if col + char_width > width {
                    while col < width {
                        if self.has_wide_chars {
                            self.blank_wide_char_at(row_offset, col);
                        }
                        self.put(row_offset + col, b" ", 1, &sgr, transparent);
                        col += 1;
                    }
                    i = next_pos;
                    continue;
                }

                // Place the character
                if self.has_wide_chars {
                    for w in 0..char_width {
                        if col + w < width {
                            self.blank_wide_char_at(row_offset, col + w);
                        }
                    }
                }
                self.has_wide_chars = self.has_wide_chars || char_width > 1;
                self.put(row_offset + col, grapheme, char_width, &sgr, transparent);

                // For wide characters, mark continuation cell(s)
                for w in 1..char_width {
                    if col + w < width {
                        self.put(row_offset + col + w, b"", 0, &sgr, transparent);
                    }
                }

                col += char_width;
                i = next_pos;
            }
        }
    }

    /// Turn the wide character covering the given cell into blanks.
    ///
    /// A wide character owns a lead cell and one continuation cell. Writing
    /// into either of them without clearing the other leaves a lead without
    /// its continuation, or a continuation without its lead, and the row then
    /// renders with the wrong number of columns.
    fn blank_wide_char_at(&mut self, row_offset: usize, col: usize) {
        if self.cells[row_offset + col].width == 1 {
            return;
        }

        let mut start = col;
        while start > 0 && self.cells[row_offset + start].width == 0 {
            start -= 1;
        }

        let end = start + self.cells[row_offset + start].width.max(1);
        for c in start..end.min(self.width) {
            let cell = &mut self.cells[row_offset + c];
            cell.char.clear();
            cell.char.push(b' ');
            cell.width = 1;
        }
    }

    /// Get the cursor position found during parsing, if any.
    #[must_use]
    pub fn get_cursor_position(&self) -> Option<CursorPosition> {
        self.cursor
    }

    /// Clear the cursor position.
    pub fn clear_cursor_position(&mut self) {
        self.cursor = None;
    }

    /// Serialize the buffer back to ANSI-formatted strings.
    ///
    /// Produces optimized output: only emits SGR changes when the style
    /// actually changes between cells.
    #[must_use]
    pub fn to_lines(&self) -> Vec<Vec<u8>> {
        self.cells
            .chunks(self.width)
            .map(|row| {
                let mut line = Vec::new();
                let mut current = &Sgr::default();

                // Skip continuation cells (part of a wide character)
                for cell in row.iter().filter(|cell| cell.width != 0) {
                    // Emit SGR change if needed
                    if cell.sgr != *current {
                        build_sgr(&cell.sgr, &mut line);
                        current = &cell.sgr;
                    }

                    line.extend_from_slice(&cell.char);
                }

                // Reset at end of line
                if !current.is_default() {
                    line.extend_from_slice(b"\x1b[0m");
                }

                line
            })
            .collect()
    }
}

/// The end of a string sequence whose content starts at `from`: after its
/// BEL or ST (ESC \), or `None` when it is not terminated.
fn string_end(line: &[u8], from: usize) -> Option<usize> {
    let mut j = from;
    while j < line.len() {
        if line[j] == 0x07 {
            return Some(j + 1);
        }
        if line[j] == 0x1b && line.get(j + 1) == Some(&b'\\') {
            return Some(j + 2);
        }
        j += 1;
    }
    None
}

/// Build an SGR escape sequence from cell attributes.
///
/// Always emits a full reset + set to avoid state accumulation issues.
fn build_sgr(sgr: &Sgr, out: &mut Vec<u8>) {
    // Fast path: reset to default (no style)
    if sgr.is_default() {
        out.extend_from_slice(b"\x1b[0m");
        return;
    }

    out.extend_from_slice(b"\x1b[0");
    for (attr, code) in [
        (ATTR_BOLD, b";1"),
        (ATTR_DIM, b";2"),
        (ATTR_ITALIC, b";3"),
        (ATTR_UNDERLINE, b";4"),
        (ATTR_BLINK, b";5"),
        (ATTR_REVERSE, b";7"),
        (ATTR_STRIKETHROUGH, b";9"),
    ] {
        if sgr.attrs & attr != 0 {
            out.extend_from_slice(code);
        }
    }
    for color in [&sgr.fg, &sgr.bg] {
        if !color.is_empty() {
            out.push(b';');
            out.extend_from_slice(color.as_bytes());
        }
    }
    out.push(b'm');
}

/// Parse the parameters of an SGR sequence (between "\x1b[" and 'm') into
/// the state.
#[expect(
    clippy::too_many_lines,
    reason = "upstream's method, one branch for each code"
)]
fn parse_sgr_inline(params: &[u8], sgr: &mut Sgr) {
    // Fast path: \x1b[0m or \x1b[m, pure reset
    if params.is_empty() || params == b"0" {
        *sgr = Sgr::default();
        return;
    }

    // Parse semicolon-delimited integers, skipping other bytes; parameters
    // with colons are kept as is
    let codes: Vec<Param<'_>> = params
        .split(|&ch| ch == b';')
        .map(|param| {
            if param.contains(&b':') {
                return Param::Colons(param);
            }
            Param::Number(
                param
                    .iter()
                    .filter(|ch| ch.is_ascii_digit())
                    .fold(Code::Int(0), |num, &ch| num.push_digit(ch)),
            )
        })
        .collect();

    let count = codes.len();
    let int_at = |at: usize| codes.get(at).and_then(|code| code.int());
    let mut i = 0;

    while i < count {
        if let Param::Colons(param) = codes[i] {
            if param.starts_with(b"4:") {
                // Underline styles: 4:0 is none, the others are drawn as a plain underline
                if param == b"4:0" {
                    sgr.attrs &= !ATTR_UNDERLINE;
                } else {
                    sgr.attrs |= ATTR_UNDERLINE;
                }
            } else {
                match colon_color(param) {
                    Some(38) => sgr.fg = codes[i].to_php_string(),
                    Some(48) => sgr.bg = codes[i].to_php_string(),
                    _ => {}
                }
            }
        }

        // A float is past every range below.
        if let Some(c) = codes[i].int() {
            match c {
                0 => *sgr = Sgr::default(),
                // Attributes
                1..=9 => {
                    sgr.attrs |= match c {
                        1 => ATTR_BOLD,
                        2 => ATTR_DIM,
                        3 => ATTR_ITALIC,
                        4 => ATTR_UNDERLINE,
                        5 => ATTR_BLINK,
                        7 => ATTR_REVERSE,
                        9 => ATTR_STRIKETHROUGH,
                        _ => 0,
                    };
                }
                // Attribute off
                22..=29 => {
                    sgr.attrs &= match c {
                        22 => !(ATTR_BOLD | ATTR_DIM),
                        23 => !ATTR_ITALIC,
                        24 => !ATTR_UNDERLINE,
                        25 => !ATTR_BLINK,
                        27 => !ATTR_REVERSE,
                        29 => !ATTR_STRIKETHROUGH,
                        _ => !0,
                    };
                }
                30..=37 | 90..=97 => sgr.fg = c.to_string(),
                39 => sgr.fg.clear(),
                40..=47 | 100..=107 => sgr.bg = c.to_string(),
                49 => sgr.bg.clear(),
                38 | 48 if i + 1 < count => {
                    let color = if int_at(i + 1) == Some(5) && i + 2 < count {
                        let color = format!("{c};5;{}", codes[i + 2].to_php_string());
                        i += 2;
                        Some(color)
                    } else if int_at(i + 1) == Some(2) && i + 4 < count {
                        let color = format!(
                            "{c};2;{};{};{}",
                            codes[i + 2].to_php_string(),
                            codes[i + 3].to_php_string(),
                            codes[i + 4].to_php_string()
                        );
                        i += 4;
                        Some(color)
                    } else {
                        None
                    };
                    if let Some(color) = color {
                        if c == 38 {
                            sgr.fg = color;
                        } else {
                            sgr.bg = color;
                        }
                    }
                }
                // Underline colors are not stored: skip their parameters
                58 => {
                    i += match int_at(i + 1) {
                        Some(5) => 2,
                        Some(2) => 4,
                        _ => 0,
                    };
                }
                _ => {}
            }
        }

        i += 1;
    }
}
