//! Port of `Symfony\Component\Tui\Ansi\TextWrapper`: word wrapping that
//! keeps ANSI codes.
//!
//! Upstream: symfony/tui Ansi/TextWrapper.php

use crate::ansi::{AnsiCodeTracker, AnsiUtils};
use crate::php;

/// A chunk of a line, with its byte range in the line (`wrapLineIntoChunks()`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chunk {
    /// `['text']`.
    pub text: Vec<u8>,
    /// `['start_index']`.
    pub start_index: usize,
    /// `['end_index']`.
    pub end_index: usize,
}

#[derive(Clone, Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the keys of the PHP token array"
)]
struct Token {
    text: Vec<u8>,
    width: usize,
    is_whitespace: bool,
    has_ansi: bool,
}

/// `rtrim($s)`.
pub(crate) fn rtrim(s: &[u8]) -> &[u8] {
    let end = s
        .iter()
        .rposition(|b| !matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0 | 0x0b))
        .map_or(0, |p| p + 1);
    &s[..end]
}

/// `preg_match(TextWrapper::CJK_PATTERN, $s)`.
pub(crate) fn has_cjk(s: &[u8]) -> bool {
    php::has_cjk(s)
}

/// The prefix `SGR_OFF_PATTERN` matches: SGR sequences that only turn
/// attributes off, like `\e[0m`, `\e[24m` or `\e[39;49m`.
fn sgr_off_prefix(s: &[u8]) -> usize {
    let mut at = 0;
    loop {
        let rest = &s[at..];
        if !rest.starts_with(b"\x1b[") {
            return at;
        }
        let Some(end) = rest[2..].iter().position(|&b| b == b'm') else {
            return at;
        };
        let params = &rest[2..2 + end];
        let off = params.split(|&b| b == b';').all(|field| {
            matches!(
                field,
                b"" | b"0"
                    | b"22"
                    | b"23"
                    | b"24"
                    | b"25"
                    | b"27"
                    | b"28"
                    | b"29"
                    | b"39"
                    | b"49"
                    | b"59"
                    | b"4:0"
            )
        });
        if !off {
            return at;
        }
        at += 2 + end + 1;
    }
}

/// `TextWrapper`.
pub struct TextWrapper;

impl TextWrapper {
    /// `TextWrapper::wrapLineIntoChunks($line, $width)`: a single line (no
    /// newlines) wrapped into chunks that carry their position in the line.
    pub fn wrap_line_into_chunks(line: &[u8], width: i64) -> Vec<Chunk> {
        let whole = || {
            vec![Chunk {
                text: line.to_vec(),
                start_index: 0,
                end_index: line.len(),
            }]
        };
        if line.is_empty() {
            return whole();
        }
        if width <= 0 {
            return whole();
        }
        let width = usize::try_from(width).unwrap_or(usize::MAX);

        if AnsiUtils::visible_width(line) <= width {
            return whole();
        }

        let graphemes = php::grapheme_str_split(line);
        let mut chunks = Vec::new();
        let mut current_width: usize = 0;
        let mut chunk_start: usize = 0;

        // Wrap opportunity: the byte position after the last whitespace
        // before a non-whitespace grapheme (where a line break is allowed).
        let mut wrap_opp_index: Option<usize> = None;
        let mut wrap_opp_width: usize = 0;

        let mut byte_offset: usize = 0;
        let count = graphemes.len();
        let line_has_cjk = has_cjk(line);
        let is_ws = |g: &[u8]| g == b" " || g == b"\t";

        for i in 0..count {
            let grapheme = graphemes[i];
            let g_width = AnsiUtils::visible_width(grapheme);
            let is_whitespace = is_ws(grapheme);

            // Overflow: current grapheme would exceed the width limit.
            if current_width + g_width > width {
                if let Some(opp) = wrap_opp_index {
                    // Backtrack to last wrap opportunity (word boundary).
                    chunks.push(Chunk {
                        text: line[chunk_start..opp].to_vec(),
                        start_index: chunk_start,
                        end_index: opp,
                    });
                    chunk_start = opp;
                    current_width -= wrap_opp_width;
                }

                if current_width + g_width > width && chunk_start < byte_offset {
                    // Force-break at current position.
                    chunks.push(Chunk {
                        text: line[chunk_start..byte_offset].to_vec(),
                        start_index: chunk_start,
                        end_index: byte_offset,
                    });
                    chunk_start = byte_offset;
                    current_width = 0;
                }
                wrap_opp_index = None;
            }

            current_width += g_width;
            byte_offset += grapheme.len();

            let next_is_word = i + 1 < count && !is_ws(graphemes[i + 1]);
            if is_whitespace && next_is_word {
                wrap_opp_index = Some(byte_offset);
                wrap_opp_width = current_width;
            } else if line_has_cjk
                && !is_whitespace
                && next_is_word
                && (has_cjk(grapheme) || has_cjk(graphemes[i + 1]))
            {
                // Or between two graphemes when either is CJK
                wrap_opp_index = Some(byte_offset);
                wrap_opp_width = current_width;
            }
        }

        chunks.push(Chunk {
            text: line[chunk_start..].to_vec(),
            start_index: chunk_start,
            end_index: line.len(),
        });

        chunks
    }

    /// `TextWrapper::wrapTextWithAnsi($text, $width)`: the text wrapped to
    /// lines of at most `width` columns, active codes carried across
    /// breaks; no padding.
    pub fn wrap_text_with_ansi(text: &[u8], width: i64) -> Vec<Vec<u8>> {
        if text.is_empty() {
            return vec![Vec::new()];
        }

        if width <= 0 {
            return split_lines(text);
        }

        if !text.contains(&b'\n') && !text.contains(&b'\r') {
            return wrap_single_line(text, width);
        }

        let mut result: Vec<Vec<u8>> = Vec::new();
        let mut tracker = AnsiCodeTracker::new();

        for input_line in split_lines(text) {
            // The previous line gets the line end reset, like a wrapped line
            if let Some(last) = result.last_mut() {
                last.extend(tracker.get_line_end_reset());
            }

            let mut line = if result.is_empty() {
                Vec::new()
            } else {
                tracker.get_active_codes()
            };
            line.extend_from_slice(&input_line);
            result.extend(wrap_single_line(&line, width));

            if input_line.contains(&0x1b) {
                tracker.process_text(&input_line);
            }
        }

        if result.is_empty() {
            vec![Vec::new()]
        } else {
            result
        }
    }
}

fn wrap_single_line(line: &[u8], width: i64) -> Vec<Vec<u8>> {
    if line.is_empty() {
        return vec![Vec::new()];
    }

    let uwidth = usize::try_from(width).unwrap_or(0);
    if AnsiUtils::visible_width(line) <= uwidth {
        return vec![line.to_vec()];
    }

    let mut wrapped: Vec<Vec<u8>> = Vec::new();
    let mut tracker = AnsiCodeTracker::new();

    let mut current_line: Vec<u8> = Vec::new();
    let mut current_visible_length: usize = 0;

    for mut token in split_into_tokens_with_ansi(line) {
        // Token itself is too long - break it character by character
        if token.width > uwidth && !token.is_whitespace {
            if !current_line.is_empty() {
                // Trim before adding the reset, which would keep the trailing spaces from being trimmed
                let mut done = rtrim(&current_line).to_vec();
                done.extend(tracker.get_line_end_reset());
                wrapped.push(done);
                current_line.clear();
            }

            let (broken_lines, last_width) = break_long_word(&token.text, uwidth, &mut tracker);
            let last_index = broken_lines.len().saturating_sub(1);
            for broken in &broken_lines[..last_index] {
                wrapped.push(rtrim(broken).to_vec());
            }
            current_line = broken_lines.get(last_index).cloned().unwrap_or_default();
            current_visible_length = last_width;
            continue;
        }

        let total_needed = current_visible_length + token.width;

        if total_needed > uwidth && current_visible_length > 0 {
            // The codes of this whitespace can end the style of the previous word, so they end this line
            let ending: Vec<u8> = if token.is_whitespace && token.has_ansi {
                tracker.process_text(&token.text);
                token.has_ansi = false;
                token
                    .text
                    .iter()
                    .copied()
                    .filter(|&b| b != b' ' && b != b'\t')
                    .collect()
            } else {
                Vec::new()
            };

            let mut line_to_wrap = rtrim(&current_line).to_vec();
            line_to_wrap.extend(ending);
            line_to_wrap.extend(tracker.get_line_end_reset());
            wrapped.push(line_to_wrap);

            if token.is_whitespace {
                // Don't start new line with whitespace: the active codes are added with the next token, if any
                current_line.clear();
                current_visible_length = 0;
            } else {
                current_line = tracker.get_active_codes();
                current_line.extend_from_slice(&token.text);
                current_visible_length = token.width;
            }
        } else {
            if current_line.is_empty() {
                current_line = tracker.get_active_codes();
            }
            current_line.extend_from_slice(&token.text);
            current_visible_length += token.width;
        }

        if token.has_ansi {
            tracker.process_text(&token.text);
        }
    }

    if !current_line.is_empty() {
        wrapped.push(rtrim(&current_line).to_vec());
    }

    if wrapped.is_empty() {
        return vec![Vec::new()];
    }

    // Trailing whitespace kept before an ANSI reset can push a line past the
    // requested width; clamp each line.
    wrapped
        .iter()
        .map(|line| AnsiUtils::truncate_to_width(line, width, b"", false))
        .collect()
}

#[expect(clippy::too_many_lines, reason = "one upstream method, kept whole")]
fn split_into_tokens_with_ansi(text: &[u8]) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut current: Vec<u8> = Vec::new();
    let mut pending_ansi: Vec<u8> = Vec::new();
    let mut in_whitespace = false;
    let mut current_width: usize = 0;
    let mut needs_unicode_width = false;
    let mut current_has_ansi = false;
    let mut i = 0;
    let len = text.len();

    let push = |tokens: &mut Vec<Token>,
                current: &[u8],
                width: usize,
                unicode: bool,
                ws: bool,
                ansi: bool| {
        tokens.push(Token {
            text: current.to_vec(),
            width: if unicode {
                AnsiUtils::visible_width(current)
            } else {
                width
            },
            is_whitespace: ws,
            has_ansi: ansi,
        });
    };

    while i < len {
        let char = text[i];

        if char == 0x1b
            && let Some(code) = AnsiUtils::extract_ansi_code(text, i)
        {
            pending_ansi.extend_from_slice(code.code);
            i += code.length;
            continue;
        }

        let char_is_space = char == b' ' || char == b'\t';

        if char_is_space != in_whitespace && !current.is_empty() {
            push(
                &mut tokens,
                &current,
                current_width,
                needs_unicode_width,
                in_whitespace,
                current_has_ansi,
            );
            current.clear();
            current_width = 0;
            needs_unicode_width = false;
            current_has_ansi = false;
        }

        if !pending_ansi.is_empty() {
            current.append(&mut pending_ansi);
            current_has_ansi = true;
        }

        in_whitespace = char_is_space;

        // Bulk-consume consecutive printable ASCII non-space chars
        if !needs_unicode_width && (b'!'..=b'~').contains(&char) {
            let run_start = i;
            i += 1;
            while i < len && (b'!'..=b'~').contains(&text[i]) {
                i += 1;
            }
            current.extend_from_slice(&text[run_start..i]);
            current_width += i - run_start;
            continue;
        }

        current.push(char);

        if char == b'\t' {
            current_width += 3;
        } else if (b' '..=b'~').contains(&char) {
            current_width += 1;
        } else {
            needs_unicode_width = true;
        }

        i += 1;
    }

    if !pending_ansi.is_empty() {
        current.append(&mut pending_ansi);
        current_has_ansi = true;
    }

    if !current.is_empty() {
        push(
            &mut tokens,
            &current,
            current_width,
            needs_unicode_width,
            in_whitespace,
            current_has_ansi,
        );
    }

    if !has_cjk(text) {
        return tokens;
    }

    let mut split = Vec::new();
    for token in tokens {
        if token.is_whitespace || !has_cjk(&token.text) {
            split.push(token);
        } else {
            split.extend(split_cjk_token(&token.text));
        }
    }

    split
}

/// A word split into one token per CJK grapheme, as a line can break
/// between any two of them.
fn split_cjk_token(word: &[u8]) -> Vec<Token> {
    let mut pieces: Vec<Vec<u8>> = Vec::new();
    let mut current: Vec<u8> = Vec::new();
    let mut pending_ansi: Vec<u8> = Vec::new();
    let length = word.len();
    let mut i = 0;

    while i < length {
        if word[i] == 0x1b
            && let Some(code) = AnsiUtils::extract_ansi_code(word, i)
        {
            pending_ansi.extend_from_slice(code.code);
            i += code.length;
            continue;
        }

        let end = word[i + 1..]
            .iter()
            .position(|&b| b == 0x1b)
            .map_or(length, |p| p + i + 1);
        let text = &word[i..end];
        i = end;

        for grapheme in php::grapheme_str_split(text) {
            if has_cjk(grapheme) {
                if !current.is_empty() {
                    pieces.push(std::mem::take(&mut current));
                }
                let mut piece = std::mem::take(&mut pending_ansi);
                piece.extend_from_slice(grapheme);
                pieces.push(piece);
            } else {
                current.append(&mut pending_ansi);
                current.extend_from_slice(grapheme);
            }
        }
    }

    // Trailing ANSI codes stay attached to the last piece
    if !current.is_empty() || pieces.is_empty() {
        current.append(&mut pending_ansi);
        pieces.push(current);
    } else if let Some(last) = pieces.last_mut() {
        last.append(&mut pending_ansi);
    }

    // A style that ends between two pieces ends with the first one
    for k in 1..pieces.len() {
        let off = sgr_off_prefix(&pieces[k]);
        if off > 0 {
            let moved: Vec<u8> = pieces[k].drain(..off).collect();
            pieces[k - 1].extend(moved);
        }
    }

    pieces
        .into_iter()
        .map(|piece| Token {
            width: AnsiUtils::visible_width(&piece),
            is_whitespace: false,
            has_ansi: piece.contains(&0x1b),
            text: piece,
        })
        .collect()
}

/// A long word broken into lines (`breakLongWord()`): the lines and the
/// width of the last one.
fn break_long_word(
    word: &[u8],
    width: usize,
    tracker: &mut AnsiCodeTracker,
) -> (Vec<Vec<u8>>, usize) {
    enum Segment<'a> {
        Ansi(&'a [u8]),
        Grapheme(&'a [u8]),
    }

    let mut lines = Vec::new();
    let mut current_line = tracker.get_active_codes();
    let mut current_width: usize = 0;

    let mut i = 0;
    let word_len = word.len();
    let mut segments = Vec::new();

    while i < word_len {
        if word[i] == 0x1b
            && let Some(code) = AnsiUtils::extract_ansi_code(word, i)
        {
            segments.push(Segment::Ansi(code.code));
            i += code.length;
            continue;
        }

        let end = word[i + 1..]
            .iter()
            .position(|&b| b == 0x1b)
            .map_or(word_len, |p| p + i + 1);
        for grapheme in php::grapheme_str_split(&word[i..end]) {
            segments.push(Segment::Grapheme(grapheme));
        }
        i = end;
    }

    let mut pending_ansi: Vec<u8> = Vec::new();
    for segment in segments {
        let grapheme = match segment {
            Segment::Ansi(code) => {
                pending_ansi.extend_from_slice(code);
                continue;
            }
            Segment::Grapheme(grapheme) => grapheme,
        };
        if grapheme.is_empty() {
            continue;
        }

        let grapheme_width = AnsiUtils::grapheme_width(grapheme);

        if current_width + grapheme_width > width {
            // Codes that only turn styles off end this line, the others start the next one
            let off = sgr_off_prefix(&pending_ansi);
            if off > 0 {
                let ending: Vec<u8> = pending_ansi.drain(..off).collect();
                current_line.extend_from_slice(&ending);
                tracker.process_text(&ending);
            }
            // Turn off the styles that would bleed into the padding
            current_line.extend(tracker.get_line_end_reset());
            lines.push(std::mem::replace(
                &mut current_line,
                tracker.get_active_codes(),
            ));
            current_width = 0;
        }

        current_line.extend_from_slice(&pending_ansi);
        current_line.extend_from_slice(grapheme);
        current_width += grapheme_width;
        tracker.process_text(&pending_ansi);
        pending_ansi.clear();
    }

    current_line.extend_from_slice(&pending_ansi);
    tracker.process_text(&pending_ansi);

    if !current_line.is_empty() {
        lines.push(current_line);
    }

    if lines.is_empty() {
        return (vec![Vec::new()], 0);
    }

    (lines, current_width)
}

/// The lines of the text, at CRLF, CR and LF line endings (`splitLines()`).
pub(crate) fn split_lines(text: &[u8]) -> Vec<Vec<u8>> {
    let mut lines = Vec::new();
    let mut current = Vec::new();
    let mut i = 0;
    while i < text.len() {
        match text[i] {
            b'\r' => {
                lines.push(std::mem::take(&mut current));
                if text.get(i + 1) == Some(&b'\n') {
                    i += 1;
                }
            }
            b'\n' => lines.push(std::mem::take(&mut current)),
            b => current.push(b),
        }
        i += 1;
    }
    lines.push(current);
    lines
}
