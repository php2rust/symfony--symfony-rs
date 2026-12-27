//! Port of `Symfony\Component\Tui\Ansi\AnsiUtils`: measuring, slicing and
//! stripping text that holds ANSI escape sequences.
//!
//! Upstream: symfony/tui Ansi/AnsiUtils.php

use crate::php;
use crate::style::CursorShape;

/// `AnsiUtils::CURSOR_MARKER_PREFIX`: the start of the APC marker a focused
/// widget emits where the hardware cursor goes (`ESC _ pi:c ; N BEL`, N
/// the DECSCUSR shape).
pub const CURSOR_MARKER_PREFIX: &[u8] = b"\x1b_pi:c;";

/// `AnsiUtils::SEGMENT_RESET`: full SGR reset and OSC 8 reset.
pub const SEGMENT_RESET: &[u8] = b"\x1b[0m\x1b]8;;\x07";

/// `AnsiUtils::TAB_WIDTH`: the columns a tab takes.
pub const TAB_WIDTH: usize = 3;

/// An escape sequence found by [`extract_ansi_code`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnsiCode<'a> {
    /// `['code']`.
    pub code: &'a [u8],
    /// `['length']`.
    pub length: usize,
}

/// A slice and its width, as [`slice_with_width`] returns them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slice {
    /// `['text']`.
    pub text: Vec<u8>,
    /// `['width']`.
    pub width: usize,
}

fn is_csi_param(b: u8) -> bool {
    (0x30..=0x3f).contains(&b)
}

fn is_intermediate(b: u8) -> bool {
    (0x20..=0x2f).contains(&b)
}

fn is_final(b: u8) -> bool {
    (0x40..=0x7e).contains(&b)
}

/// `preg_match('/^[\x20-\x7E]*$/', $s)`.
fn is_printable_ascii(s: &[u8]) -> bool {
    s.iter().all(|b| (0x20..=0x7e).contains(b))
}

/// The inline CSI fast path: the end of `ESC [ params final` at `at`, when
/// no intermediate byte comes between.
fn csi_fast_end(s: &[u8], at: usize) -> Option<usize> {
    if s.get(at + 1) != Some(&b'[') {
        return None;
    }
    let mut j = at + 2;
    while j < s.len() && is_csi_param(s[j]) {
        j += 1;
    }
    (j < s.len() && is_final(s[j])).then_some(j + 1)
}

fn find_esc(s: &[u8], from: usize) -> Option<usize> {
    s.get(from..)?
        .iter()
        .position(|&b| b == 0x1b)
        .map(|p| p + from)
}

/// `AnsiUtils::cursorMarker($shape)`.
pub fn cursor_marker(shape: CursorShape) -> Vec<u8> {
    let mut marker = CURSOR_MARKER_PREFIX.to_vec();
    marker.extend_from_slice(shape.value().to_string().as_bytes());
    marker.push(0x07);
    marker
}

/// The length of the escape sequence `ALL_ESC_PATTERN` matches at `at`
/// (the regex `stripAnsiCodes()` and `visibleWidth()` remove).
fn all_esc_match(s: &[u8], at: usize) -> Option<usize> {
    let next = *s.get(at + 1)?;
    // CSI
    if next == b'[' {
        let mut j = at + 2;
        while j < s.len() && is_csi_param(s[j]) {
            j += 1;
        }
        while j < s.len() && is_intermediate(s[j]) {
            j += 1;
        }
        if j < s.len() && is_final(s[j]) {
            return Some(j + 1 - at);
        }
    }
    // String sequences
    if matches!(next, b'P' | b']' | b'_' | b'^' | b'X') {
        let mut j = at + 2;
        while j < s.len() && s[j] != 0x07 && s[j] != 0x1b {
            j += 1;
        }
        if j < s.len() {
            if s[j] == 0x07 {
                return Some(j + 1 - at);
            }
            if s.get(j + 1) == Some(&b'\\') {
                return Some(j + 2 - at);
            }
        }
    }
    // nF
    if is_intermediate(next) {
        let mut j = at + 1;
        while j < s.len() && is_intermediate(s[j]) {
            j += 1;
        }
        if j < s.len() && (0x30..=0x7e).contains(&s[j]) {
            return Some(j + 1 - at);
        }
    }
    // Two-byte
    (0x30..=0x7e).contains(&next).then_some(2)
}

/// `preg_replace(ALL_ESC_PATTERN, '', $s)`.
fn strip_all_esc(s: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if s[i] == 0x1b
            && let Some(length) = all_esc_match(s, i)
        {
            i += length;
            continue;
        }
        out.push(s[i]);
        i += 1;
    }
    out
}

/// `AnsiUtils::visibleWidth($str)`: the columns the text takes, escape
/// sequences left out.
pub fn visible_width(s: &[u8]) -> usize {
    if s.is_empty() {
        return 0;
    }

    let len = s.len();

    // Ultra-fast path: pure printable ASCII (0x20-0x7E) with no ESC, no tabs, no non-ASCII
    if is_printable_ascii(s) {
        return len;
    }

    // Fast path for ASCII + ANSI: jump between ESC sequences
    let mut fast_width = 0;
    let mut fast_path = true;
    let mut i = 0;
    while i < len {
        let esc_pos = find_esc(s, i);
        let seg_end = esc_pos.unwrap_or(len);

        if seg_end > i {
            let segment = &s[i..seg_end];
            if is_printable_ascii(segment) {
                fast_width += segment.len();
            } else if segment.contains(&b'\t') {
                #[expect(
                    clippy::naive_bytecount,
                    reason = "short segments; no dependency for it"
                )]
                let tab_count = segment.iter().filter(|&&b| b == b'\t').count();
                fast_width += segment.len() - tab_count + tab_count * TAB_WIDTH;
                let without_tabs: Vec<u8> =
                    segment.iter().copied().filter(|&b| b != b'\t').collect();
                if !without_tabs.is_empty() && !is_printable_ascii(&without_tabs) {
                    fast_path = false;
                    break;
                }
            } else {
                fast_path = false;
                break;
            }
        }

        let Some(esc_pos) = esc_pos else {
            break;
        };

        if let Some(end) = csi_fast_end(s, esc_pos) {
            i = end;
            continue;
        }
        let Some(ansi) = extract_ansi_code(s, esc_pos) else {
            fast_path = false;
            break;
        };
        i = esc_pos + ansi.length;
    }

    if fast_path {
        return fast_width;
    }

    let mut clean: Vec<u8> = Vec::with_capacity(len);
    for &b in s {
        if b == b'\t' {
            clean.extend_from_slice(&[b' '; TAB_WIDTH]);
        } else {
            clean.push(b);
        }
    }

    if clean.contains(&0x1b) {
        clean = strip_all_esc(&clean);
    }

    if clean.is_empty() {
        return 0;
    }

    // Replace each invalid sequence by a character, so that it counts a column as with mb_strwidth()
    let clean = if php::is_utf8(&clean) {
        clean
    } else {
        php::mb_scrub(&clean).into_bytes()
    };

    // Use the grapheme widths when mb_strwidth() cannot measure the text.
    if php::has_mismeasured(&clean) {
        return php::grapheme_str_split(&clean)
            .into_iter()
            .map(grapheme_width)
            .sum();
    }

    php::mb_strwidth(&clean)
}

/// `AnsiUtils::stripAnsiCodes($str)`.
pub fn strip_ansi_codes(s: &[u8]) -> Vec<u8> {
    if !s.contains(&0x1b) {
        return s.to_vec();
    }

    strip_all_esc(s)
}

/// `AnsiUtils::extractAnsiCode($str, $pos)`: the escape sequence starting
/// at `pos` (CSI, string sequences, nF and two-byte sequences).
pub fn extract_ansi_code(s: &[u8], pos: usize) -> Option<AnsiCode<'_>> {
    let len = s.len();
    if pos >= len || s[pos] != 0x1b || pos + 1 >= len {
        return None;
    }

    let found = |end: usize| {
        Some(AnsiCode {
            code: &s[pos..end],
            length: end - pos,
        })
    };
    let next = s[pos + 1];

    // CSI sequence: ESC [ <parameter bytes 0x30-0x3F>* <intermediate bytes 0x20-0x2F>* <final byte 0x40-0x7E>
    if next == b'[' {
        let mut j = pos + 2;
        while j < len && is_csi_param(s[j]) {
            j += 1;
        }
        if j < len && is_final(s[j]) {
            return found(j + 1);
        }
        if j < len && is_intermediate(s[j]) {
            while j < len && is_intermediate(s[j]) {
                j += 1;
            }
            if j < len && is_final(s[j]) {
                return found(j + 1);
            }
        }

        return None;
    }

    // String sequences: OSC (ESC ]), DCS (ESC P), APC (ESC _), PM (ESC ^), SOS (ESC X)
    // All terminated by BEL (0x07) or ST (ESC \)
    if matches!(next, b']' | b'P' | b'_' | b'^' | b'X') {
        let mut j = pos + 2;
        while j < len {
            while j < len && s[j] != 0x07 && s[j] != 0x1b {
                j += 1;
            }
            if j >= len {
                break;
            }
            if s[j] == 0x07 {
                return found(j + 1);
            }
            if s.get(j + 1) == Some(&b'\\') {
                return found(j + 2);
            }
            j += 1;
        }

        return None;
    }

    // nF announced sequences: ESC + intermediate bytes (0x20-0x2F)+ + final byte (0x30-0x7E)
    if is_intermediate(next) {
        let mut j = pos + 2;
        while j < len && is_intermediate(s[j]) {
            j += 1;
        }
        if j < len && (0x30..=0x7e).contains(&s[j]) {
            return found(j + 1);
        }

        return None;
    }

    // Fe (0x40-0x5F), Fp (0x30-0x3F), Fs (0x60-0x7E) two-byte sequences
    if (0x30..=0x7e).contains(&next) {
        return found(pos + 2);
    }

    None
}

/// `AnsiUtils::truncateToWidth($text, $maxWidth, $ellipsis, $pad)`: the
/// text cut to `max_width` columns, ending with the ellipsis when cut.
pub fn truncate_to_width(text: &[u8], max_width: i64, ellipsis: &[u8], pad: bool) -> Vec<u8> {
    let text_visible_width = to_i64(visible_width(text));

    if text_visible_width <= max_width {
        let mut out = text.to_vec();
        if pad {
            out.extend(spaces(max_width - text_visible_width));
        }
        return out;
    }

    let ellipsis_width = to_i64(visible_width(ellipsis));
    let target_width = max_width - ellipsis_width;

    if target_width <= 0 {
        return if ellipsis.is_empty() || max_width <= 0 {
            Vec::new()
        } else {
            truncate_to_width(ellipsis, max_width, b"", pad)
        };
    }

    // Fast path: pure printable ASCII
    if text_visible_width == to_i64(text.len()) && is_printable_ascii(text) {
        let take = usize::try_from(target_width).unwrap_or(0).min(text.len());
        let mut truncated = text[..take].to_vec();
        truncated.extend_from_slice(ellipsis);
        if pad {
            truncated.extend(spaces(max_width - target_width - ellipsis_width));
        }
        return truncated;
    }

    let result = slice_by_column(text, 0, target_width, false);

    // Close a hyperlink the cut left open and reset styling, so that neither leaks into the ellipsis
    let mut truncated = result.clone();
    truncated.extend(close_open_hyperlink(&result));
    truncated.extend_from_slice(b"\x1b[0m");
    truncated.extend_from_slice(ellipsis);

    if pad {
        let truncated_width = to_i64(visible_width(&truncated));
        truncated.extend(spaces(max_width - truncated_width));
    }

    truncated
}

fn spaces(n: i64) -> impl Iterator<Item = u8> {
    std::iter::repeat_n(b' ', usize::try_from(n).unwrap_or(0))
}

fn to_i64(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

/// `AnsiUtils::sliceByColumn($line, $startCol, $length, $strict)`: the
/// columns `start_col` to `start_col + length` of the line, with the
/// escape sequences that apply to them.
pub fn slice_by_column(line: &[u8], start_col: i64, length: i64, strict: bool) -> Vec<u8> {
    if start_col == 0 && !strict {
        return slice_prefix(line, length);
    }

    slice_with_width(line, start_col, length, strict).text
}

/// `AnsiUtils::sliceWithWidth($line, $startCol, $length, $strict)`.
pub fn slice_with_width(line: &[u8], start_col: i64, length: i64, strict: bool) -> Slice {
    if length <= 0 {
        return Slice {
            text: Vec::new(),
            width: 0,
        };
    }

    let end_col = start_col + length;
    let mut result: Vec<u8> = Vec::new();
    let mut result_width: usize = 0;
    let mut current_col: i64 = 0;
    let mut i = 0;
    let mut pending_ansi: Vec<u8> = Vec::new();
    let line_len = line.len();

    let flush = |result: &mut Vec<u8>, pending: &mut Vec<u8>| {
        if !pending.is_empty() {
            result.append(pending);
        }
    };

    while i < line_len {
        if line[i] == 0x1b {
            let code = csi_fast_end(line, i)
                .map(|end| &line[i..end])
                .or_else(|| extract_ansi_code(line, i).map(|a| a.code));
            if let Some(code) = code {
                if current_col >= start_col && current_col < end_col {
                    // Flush first: pendingAnsi holds codes seen before startCol and must
                    // stay ahead of any code encountered once we're inside the range.
                    flush(&mut result, &mut pending_ansi);
                    result.extend_from_slice(code);
                } else if current_col < start_col {
                    pending_ansi.extend_from_slice(code);
                }
                i += code.len();
                continue;
            }
        }

        let text_end = find_esc(line, i + 1).unwrap_or(line_len);
        let segment = &line[i..text_end];
        let seg_len = to_i64(segment.len());

        if is_printable_ascii(segment) {
            // ASCII fast path: each byte is exactly 1 column wide
            let seg_end_col = current_col + seg_len;

            // A segment before the start is skipped.
            if seg_end_col <= start_col {
            } else if current_col >= start_col && seg_end_col <= end_col {
                flush(&mut result, &mut pending_ansi);
                result.extend_from_slice(segment);
                result_width += segment.len();
            } else {
                let skip_chars = (start_col - current_col).max(0);
                let take_chars = (seg_len - skip_chars).min(end_col - current_col.max(start_col));

                if take_chars > 0 {
                    flush(&mut result, &mut pending_ansi);
                    let from = usize::try_from(skip_chars).unwrap_or(0);
                    let to = from + usize::try_from(take_chars).unwrap_or(0);
                    result.extend_from_slice(&segment[from..to.min(segment.len())]);
                    result_width += to - from;
                }
            }
            current_col = seg_end_col;
        } else {
            // Take the whole segment when it fits, unless mb_strwidth() would mismeasure it
            let seg_width = to_i64(if php::has_mismeasured(segment) {
                visible_width(segment)
            } else {
                php::mb_strwidth(segment)
            });
            if current_col >= start_col && current_col + seg_width <= end_col {
                flush(&mut result, &mut pending_ansi);
                result.extend_from_slice(segment);
                result_width += usize::try_from(seg_width).unwrap_or(0);
                current_col += seg_width;
            } else {
                // Per-grapheme path for boundary-spanning segments
                for grapheme in php::grapheme_str_split(segment) {
                    let w = if grapheme == b"\t" {
                        TAB_WIDTH
                    } else {
                        grapheme_width(grapheme)
                    };
                    let wi = to_i64(w);
                    let in_range = current_col >= start_col && current_col < end_col;
                    let fits = !strict || current_col + wi <= end_col;

                    if in_range && fits {
                        flush(&mut result, &mut pending_ansi);
                        result.extend_from_slice(grapheme);
                        result_width += w;
                    }
                    current_col += wi;

                    if current_col >= end_col {
                        break;
                    }
                }
            }
        }

        i = text_end;

        if current_col >= end_col {
            break;
        }
    }

    Slice {
        text: result,
        width: result_width,
    }
}

/// A token of [`walk_cells`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell<'a> {
    /// `['text']`: the grapheme, or the escape sequence.
    pub text: &'a [u8],
    /// `['col']`: the column the token starts at.
    pub col: i64,
    /// `['width']`: the display width of the cell, 0 for escape sequences.
    pub width: i64,
    /// `['bg']`: whether an SGR background is active at this point.
    pub bg: bool,
}

/// `preg_match('/^[\x20-\x7E]*+$/', $s)`, whose `$` also matches before a
/// final line feed.
fn is_printable_ascii_line(s: &[u8]) -> bool {
    is_printable_ascii(s.strip_suffix(b"\n").unwrap_or(s))
}

/// The iterator of [`walk_cells`].
#[derive(Clone, Debug)]
pub struct WalkCells<'a> {
    line: &'a [u8],
    at: usize,
    col: i64,
    bg: bool,
    /// The cells of the text segment being walked.
    segment: std::collections::VecDeque<(&'a [u8], i64)>,
}

impl<'a> Iterator for WalkCells<'a> {
    type Item = Cell<'a>;

    fn next(&mut self) -> Option<Cell<'a>> {
        if self.segment.is_empty() {
            if *self.line.get(self.at)? == 0x1b {
                // An ESC byte that opens no complete sequence passes through
                let text = if let Some(ansi) = extract_ansi_code(self.line, self.at) {
                    self.bg = sgr_sets_background(ansi.code, self.bg);
                    self.at += ansi.length;
                    ansi.code
                } else {
                    self.at += 1;
                    &self.line[self.at - 1..self.at]
                };
                return Some(Cell {
                    text,
                    col: self.col,
                    width: 0,
                    bg: self.bg,
                });
            }

            let text_end = find_esc(self.line, self.at).unwrap_or(self.line.len());
            let segment = &self.line[self.at..text_end];
            self.at = text_end;
            if is_printable_ascii_line(segment) {
                // ASCII fast path: every byte is one cell of one column
                self.segment.extend(segment.chunks(1).map(|byte| (byte, 1)));
            } else {
                self.segment.extend(
                    php::grapheme_str_split(segment)
                        .into_iter()
                        .map(|grapheme| {
                            let width = if grapheme == b"\t" {
                                TAB_WIDTH
                            } else {
                                grapheme_width(grapheme)
                            };
                            (grapheme, to_i64(width))
                        }),
                );
            }
        }

        let (text, width) = self.segment.pop_front()?;
        let col = self.col;
        self.col += width;
        Some(Cell {
            text,
            col,
            width,
            bg: self.bg,
        })
    }
}

/// `AnsiUtils::walkCells()`: split a rendered line into escape sequences
/// and visible cells.
///
/// It walks the line in one pass and gives one token per escape sequence
/// and per grapheme cluster. The `text` of every token, concatenated, gives
/// back the line, so a caller can rebuild it while changing only some cells.
///
/// Escape sequences that are not SGR (cursor moves, erase, OSC hyperlinks,
/// APC markers) never affect `bg` and pass through like any other
/// zero-width token.
#[must_use]
pub const fn walk_cells(line: &[u8]) -> WalkCells<'_> {
    WalkCells {
        line,
        at: 0,
        col: 0,
        bg: false,
        segment: std::collections::VecDeque::new(),
    }
}

/// `AnsiUtils::sliceToWidth()`: extract a range of columns from a line,
/// exactly `length` columns wide.
///
/// Unlike [`slice_by_column`], the result always measures exactly `length`
/// columns: a wide character cut by a boundary becomes spaces for the
/// columns that fall inside the range, and a line shorter than the range is
/// padded with spaces. Adjacent slices of the same line therefore cover
/// every column exactly once.
///
/// Escape sequences before the range are carried into the slice, so the
/// active style is preserved; sequences past the range are dropped.
#[must_use]
pub fn slice_to_width(line: &[u8], start_col: i64, length: i64) -> Vec<u8> {
    if length <= 0 {
        return Vec::new();
    }

    // Fast path: pure printable ASCII maps one byte to one column
    if is_printable_ascii_line(line) {
        let len = to_i64(line.len());
        // `substr()` counts a negative offset from the end
        let start = if start_col < 0 {
            (len + start_col).max(0)
        } else {
            start_col.min(len)
        };
        let end = start.saturating_add(length).min(len);
        let mut result: Vec<u8> = line
            .iter()
            .skip(usize::try_from(start).unwrap_or(usize::MAX))
            .take(usize::try_from(end - start).unwrap_or(0))
            .copied()
            .collect();
        result.extend(spaces(length - (end - start)));
        return result;
    }

    let end_col = start_col.saturating_add(length);
    let mut result = Vec::new();
    let mut result_width = 0;
    let mut pending_ansi = Vec::new();

    for token in walk_cells(line) {
        if token.col >= end_col {
            break;
        }

        if token.width == 0 {
            if token.col >= start_col {
                result.append(&mut pending_ansi);
                result.extend_from_slice(token.text);
            } else {
                pending_ansi.extend_from_slice(token.text);
            }
            continue;
        }

        let cell_end = token.col + token.width;
        if cell_end <= start_col {
            continue;
        }

        result.append(&mut pending_ansi);

        if token.col >= start_col && cell_end <= end_col {
            result.extend_from_slice(token.text);
            result_width += token.width;
        } else {
            // The cell straddles a boundary of the range: it cannot be
            // split, so its columns inside the range become spaces
            let overlap = cell_end.min(end_col) - token.col.max(start_col);
            result.extend(spaces(overlap));
            result_width += overlap;
        }
    }

    result.extend(spaces(length - result_width));
    result
}

/// `AnsiUtils::sgrSetsBackground()`: the background state after a sequence:
/// true when it sets a background color, false when it resets it, and
/// `current` for anything that is not an SGR sequence or does not touch the
/// background.
fn sgr_sets_background(seq: &[u8], current: bool) -> bool {
    // Only SGR sequences (CSI ... m) touch colors
    let Some(params) = seq
        .strip_prefix(b"\x1b[")
        .and_then(|seq| seq.strip_suffix(b"m"))
    else {
        return current;
    };

    if params.is_empty() {
        return false; // bare ESC [ m is SGR 0, a full reset
    }

    let mut state = current;
    let parts: Vec<&[u8]> = params.split(|b| *b == b';').collect();
    let mut at = 0;
    while let Some(part) = parts.get(at) {
        match php::php_int(part) {
            // Extended color: N;5;I (256-color) or N;2;R;G;B (truecolor).
            // Only 48 sets a background, but the payload of 38 (foreground)
            // and 58 (underline) has to be skipped just the same: a zero
            // channel would otherwise be read as SGR 0
            n @ (38 | 48 | 58) => {
                if n == 48 {
                    state = true;
                }
                at += match parts.get(at + 1) {
                    Some(&b"5") => 2, // skip N and 5; the step below advances past I
                    Some(&b"2") => 4, // skip N, 2, R and G; the step below advances past B
                    _ => 0,
                };
            }
            // SGR 0 (full reset) or SGR 49 (default background)
            0 | 49 => state = false,
            // Standard (40-47) and bright (100-107) background colors
            40..=47 | 100..=107 => state = true,
            _ => {}
        }
        at += 1;
    }

    state
}

/// `AnsiUtils::graphemeWidth($grapheme)`: the columns one grapheme takes.
pub fn grapheme_width(grapheme: &[u8]) -> usize {
    if php::mb_strlen(grapheme) == 1 {
        return if grapheme.len() == 1 || !php::has_mismeasured(grapheme) {
            php::mb_strwidth(grapheme)
        } else {
            php::code_point_width(&php::mb_scrub(grapheme))
        };
    }

    // CodePointString rejects malformed UTF-8: replace the invalid sequences
    // the way visibleWidth() does.
    php::code_point_width(&php::mb_scrub(grapheme))
}

/// `AnsiUtils::isWhitespace($char)`.
pub fn is_whitespace(char: &[u8]) -> bool {
    php::has_whitespace(char)
}

/// `AnsiUtils::isPunctuation($char)`: connector punctuation, such as `_`,
/// belongs to the word it joins.
pub fn is_punctuation(char: &[u8]) -> bool {
    php::has_punctuation(char)
}

/// `AnsiUtils::reapplyBackgroundAfterResets($text, $backgroundCode)`: the
/// background code again after each SGR sequence that resets it.
pub fn reapply_background_after_resets(text: &[u8], background_code: &[u8]) -> Vec<u8> {
    if !text.contains(&0x1b) {
        return text.to_vec();
    }

    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        // /\x1b\[([\d;]*)m/
        if text[i] == 0x1b && text.get(i + 1) == Some(&b'[') {
            let mut j = i + 2;
            while j < text.len() && (text[j].is_ascii_digit() || text[j] == b';') {
                j += 1;
            }
            if text.get(j) == Some(&b'm') {
                let params = &text[i + 2..j];
                out.extend_from_slice(&text[i..=j]);
                if params.is_empty()
                    || params == b"0"
                    || params
                        .split(|&b| b == b';')
                        .any(|p| p == b"0" || p == b"49")
                {
                    out.extend_from_slice(background_code);
                }
                i = j + 1;
                continue;
            }
        }
        out.push(text[i]);
        i += 1;
    }
    out
}

/// `AnsiUtils::containsImage($line)`: Kitty or iTerm2 image sequences.
pub fn contains_image(line: &[u8]) -> bool {
    contains(line, b"\x1b_G") || contains(line, b"\x1b]1337;File=")
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// The prefix of `length` columns (`slicePrefix()`).
fn slice_prefix(line: &[u8], length: i64) -> Vec<u8> {
    if length <= 0 {
        return Vec::new();
    }

    let mut result = Vec::new();
    let mut current_col: i64 = 0;
    let mut i = 0;
    let line_len = line.len();

    while i < line_len && current_col < length {
        if line[i] == 0x1b {
            let code = csi_fast_end(line, i)
                .map(|end| &line[i..end])
                .or_else(|| extract_ansi_code(line, i).map(|a| a.code));
            if let Some(code) = code {
                result.extend_from_slice(code);
                i += code.len();
                continue;
            }
        }

        let text_end = find_esc(line, i + 1).unwrap_or(line_len);
        let segment = &line[i..text_end];
        let seg_len = to_i64(segment.len());

        if is_printable_ascii(segment) {
            let take = seg_len.min(length - current_col);
            result.extend_from_slice(&segment[..usize::try_from(take).unwrap_or(0)]);
            current_col += take;
        } else {
            let seg_width = to_i64(if php::has_mismeasured(segment) {
                visible_width(segment)
            } else {
                php::mb_strwidth(segment)
            });
            if current_col + seg_width <= length {
                result.extend_from_slice(segment);
                current_col += seg_width;
            } else {
                for grapheme in php::grapheme_str_split(segment) {
                    let w = to_i64(if grapheme == b"\t" {
                        TAB_WIDTH
                    } else {
                        grapheme_width(grapheme)
                    });
                    if current_col + w > length {
                        // Breaking would leave the outer scan running and let a later
                        // segment contribute columns the prefix never reached.
                        return result;
                    }
                    result.extend_from_slice(grapheme);
                    current_col += w;
                }
            }
        }

        i = text_end;
    }

    result
}

/// The sequence closing the OSC 8 hyperlink left open at the end of the
/// text, if any (`closeOpenHyperlink()`).
fn close_open_hyperlink(text: &[u8]) -> Vec<u8> {
    // /\x1b\]8;[^;\x07\x1b]*;([^\x07\x1b]*)(\x07|\x1b\\)/, last match
    let mut last: Option<(&[u8], &[u8])> = None;
    let mut i = 0;
    while let Some(at) = text
        .get(i..)
        .and_then(|rest| rest.windows(4).position(|w| w == b"\x1b]8;"))
    {
        let start = i + at;
        let mut j = start + 4;
        while j < text.len() && !matches!(text[j], b';' | 0x07 | 0x1b) {
            j += 1;
        }
        let matched = if text.get(j) == Some(&b';') {
            let uri_start = j + 1;
            let mut k = uri_start;
            while k < text.len() && !matches!(text[k], 0x07 | 0x1b) {
                k += 1;
            }
            match text.get(k) {
                Some(0x07) => Some((&text[uri_start..k], &text[k..=k], k + 1)),
                Some(0x1b) if text.get(k + 1) == Some(&b'\\') => {
                    Some((&text[uri_start..k], &text[k..k + 2], k + 2))
                }
                _ => None,
            }
        } else {
            None
        };
        match matched {
            Some((uri, terminator, end)) => {
                last = Some((uri, terminator));
                i = end;
            }
            None => i = start + 1,
        }
    }

    match last {
        Some((uri, terminator)) if !uri.is_empty() => {
            let mut close = b"\x1b]8;;".to_vec();
            close.extend_from_slice(terminator);
            close
        }
        _ => Vec::new(),
    }
}
