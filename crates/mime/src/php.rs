//! PHP functions the e-mail part of the component calls that `php-value`
//! does not have: `quoted_printable_encode()` (its behaviour learned from
//! PHP 8.4 and recorded in `tests/data/quoted_printable_encode.json`),
//! `strip_tags()` (learned from 4,925 answers of PHP 8.4,
//! `tests/data/strip_tags.json`) and `str_replace()` with arrays.
//!
//! Upstream: none

pub(crate) mod charset;
pub(crate) mod html_entity;

/// `str_replace([$search...], [$replace...], $subject)`: each pair in
/// turn over the result of the previous one.
pub(crate) fn str_replace(subject: &[u8], pairs: &[(&[u8], &[u8])]) -> Vec<u8> {
    let mut out = subject.to_vec();
    for &(search, replace) in pairs {
        if search.is_empty() {
            continue;
        }
        let mut next = Vec::with_capacity(out.len());
        let mut i = 0;
        while i < out.len() {
            if out[i..].starts_with(search) {
                next.extend_from_slice(replace);
                i += search.len();
            } else {
                next.push(out[i]);
                i += 1;
            }
        }
        out = next;
    }
    out
}

/// The longest line `quoted_printable_encode()` writes before a soft
/// break.
const MAX_LINE: usize = 75;

/// `quoted_printable_encode($string)` (RFC 2045): a CRLF pair is kept,
/// a control character, DEL, a byte above 0x7F, `=` and a space before CR
/// are written as `=XX`, and a soft break (`=\r\n`) keeps lines within 75
/// characters (an encoded byte breaks earlier, by the length of the rest
/// of the UTF-8 sequence it would start).
pub fn quoted_printable_encode(string: &[u8]) -> Vec<u8> {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = Vec::with_capacity(string.len() * 3);
    let mut line = 0usize;
    let mut i = 0;
    while i < string.len() {
        let c = string[i];
        let next = string.get(i + 1).copied();
        if c == b'\r' && next == Some(b'\n') {
            out.extend_from_slice(b"\r\n");
            i += 2;
            line = 0;
            continue;
        }
        let encode =
            c.is_ascii_control() || c >= 0x80 || c == b'=' || (c == b' ' && next == Some(b'\r'));
        if encode {
            // the line counts the three characters first; a soft break
            // keeps room for the rest of a UTF-8 sequence (a byte above
            // 0xF4 never breaks)
            line += 3;
            let break_line = match c {
                0x00..=0x7f => line > MAX_LINE,
                0x80..=0xdf => line + 3 > MAX_LINE,
                0xe0..=0xef => line + 6 > MAX_LINE,
                0xf0..=0xf4 => line + 9 > MAX_LINE,
                _ => false,
            };
            if break_line {
                out.extend_from_slice(b"=\r\n");
                line = 3;
            }
            out.push(b'=');
            out.push(HEX[usize::from(c >> 4)]);
            out.push(HEX[usize::from(c & 0x0f)]);
        } else {
            if line + 1 > MAX_LINE {
                out.extend_from_slice(b"=\r\n");
                line = 0;
            }
            out.push(c);
            line += 1;
        }
        i += 1;
    }
    out
}

/// Where `strip_tags()` is in its input.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TagState {
    Text,
    /// In an HTML tag, `depth` `<` deep.
    Tag,
    /// In `<?...?>`; `opener` is the `?` that cannot end it.
    Php,
    /// In `<!...>`.
    Declaration,
    /// In `<!--...-->`.
    Comment,
}

/// PHP's `isspace()`.
fn is_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

/// `strip_tags($string)`, no tag allowed: text outside tags is kept, NUL
/// bytes are dropped everywhere. A `<` followed by whitespace is text. An
/// HTML tag ends at the `>` that closes its outermost `<` (a `<` inside
/// one opens a nested level, unless whitespace follows it), not counting
/// what is between quotes; `<?` ends at `?>` (from a tag: not at the
/// `?>` its own `?` makes), `<!` at `>` outside quotes, `<!--` at a `>`
/// after `--` (`<!-->` ends at once). An unclosed tag runs to the end.
pub fn strip_tags(string: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(string.len());
    let mut state = TagState::Text;
    let mut depth = 0_usize;
    let mut quote = None;
    let mut opener = None;
    let mut i = 0;
    while i < string.len() {
        let c = string[i];
        let next = string.get(i + 1).copied();
        let prev = |back: usize| i.checked_sub(back).and_then(|j| string.get(j)).copied();
        if c == 0 {
            i += 1;
            continue;
        }
        match state {
            TagState::Text if c == b'<' => match next {
                Some(n) if is_space(n) => out.push(c),
                Some(b'?') => {
                    state = TagState::Php;
                    opener = None;
                    quote = None;
                    i += 1;
                }
                Some(b'!') => {
                    quote = None;
                    i += 1;
                    if string.get(i + 1..i + 3) == Some(b"--".as_slice()) {
                        state = TagState::Comment;
                        i += 2;
                    } else {
                        state = TagState::Declaration;
                    }
                }
                _ => {
                    state = TagState::Tag;
                    depth = 1;
                    quote = None;
                }
            },
            TagState::Text => out.push(c),
            TagState::Tag | TagState::Php | TagState::Declaration if quote.is_some() => {
                if quote == Some(c) {
                    quote = None;
                }
            }
            TagState::Tag | TagState::Php | TagState::Declaration if c == b'"' || c == b'\'' => {
                quote = Some(c);
            }
            TagState::Tag => match c {
                b'<' if !next.is_some_and(is_space) => depth += 1,
                b'?' if prev(1) == Some(b'<') => {
                    state = TagState::Php;
                    opener = Some(i);
                }
                b'>' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        state = TagState::Text;
                    }
                }
                _ => {}
            },
            TagState::Php => {
                if c == b'>' && prev(1) == Some(b'?') && opener != i.checked_sub(1) {
                    state = TagState::Text;
                }
            }
            TagState::Declaration => {
                if c == b'>' {
                    state = TagState::Text;
                }
            }
            TagState::Comment => {
                if c == b'>' && prev(1) == Some(b'-') && prev(2) == Some(b'-') {
                    state = TagState::Text;
                }
            }
        }
        i += 1;
    }
    out
}

/// `Clock::get()->now()`; the current time without the Clock component
/// (feature `clock`, PHP's `class_exists(Clock::class)`).
pub(crate) fn clock_now() -> php2rs_compatibility_tools::date::DateTimeImmutable {
    #[cfg(feature = "clock")]
    return php2rs_rustfony_clock::Clock::get().now();
    #[cfg(not(feature = "clock"))]
    php2rs_compatibility_tools::date::DateTimeImmutable::now()
}

/// `Clock::get()->now()->getTimestamp()`; `time()` without the Clock
/// component.
pub(crate) fn clock_time() -> i64 {
    #[cfg(feature = "clock")]
    return clock_now().get_timestamp();
    #[cfg(not(feature = "clock"))]
    php2rs_compatibility_tools::value::clock::time()
}
