//! The PHP functions symfony/tui calls, on PHP's byte strings:
//! `mb_strwidth()`, `mb_strlen()`, `mb_scrub()`, `grapheme_str_split()`,
//! `grapheme_extract()` and the PCRE character classes of `AnsiUtils`, with the oracle's
//! per code point answers (`tables.rs`).
//!
//! Written from the PHP manual and the oracle's answers (no php-src,
//! PLAN.md decision 8).
//!
//! Upstream: none

use std::sync::LazyLock;
use std::time::Instant;

use symfony_string::{AbstractString, CodePointString};

use crate::tables;

fn in_ranges(table: &[(u32, u32)], c: char) -> bool {
    let cp = c as u32;
    table
        .binary_search_by(|&(lo, hi)| {
            if hi < cp {
                std::cmp::Ordering::Less
            } else if lo > cp {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

/// One unit of a byte string as mbstring reads it: a character, or an
/// invalid sequence (a maximal subpart, as `mb_scrub()` replaces it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unit<'a> {
    Char(char, &'a [u8]),
    Invalid(&'a [u8]),
}

/// The units of `bytes`, in order.
pub(crate) fn units(bytes: &[u8]) -> Vec<Unit<'_>> {
    let mut units = Vec::new();
    for chunk in bytes.utf8_chunks() {
        let valid = chunk.valid();
        let mut at = 0;
        for c in valid.chars() {
            let len = c.len_utf8();
            units.push(Unit::Char(c, &valid.as_bytes()[at..at + len]));
            at += len;
        }
        if !chunk.invalid().is_empty() {
            units.push(Unit::Invalid(chunk.invalid()));
        }
    }
    units
}

/// `preg_match('//u', $bytes)`: whether the bytes are valid UTF-8.
pub(crate) fn is_utf8(bytes: &[u8]) -> bool {
    std::str::from_utf8(bytes).is_ok()
}

/// `mb_scrub($bytes, 'UTF-8')`: each invalid sequence replaced by `?`.
pub(crate) fn mb_scrub(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    for chunk in bytes.utf8_chunks() {
        out.push_str(chunk.valid());
        if !chunk.invalid().is_empty() {
            out.push('?');
        }
    }
    out
}

/// `mb_strlen($bytes, 'UTF-8')`.
pub(crate) fn mb_strlen(bytes: &[u8]) -> usize {
    units(bytes).len()
}

/// `mb_strwidth($bytes, 'UTF-8')`: two columns for the characters
/// mbstring calls wide, one for every other character and every invalid
/// sequence.
pub(crate) fn mb_strwidth(bytes: &[u8]) -> usize {
    units(bytes)
        .iter()
        .map(|unit| match unit {
            Unit::Char(c, _) if in_ranges(tables::MB_WIDE, *c) => 2,
            _ => 1,
        })
        .sum()
}

/// `preg_match('/[<class>]/u', $bytes)` for a recorded class: false on
/// invalid UTF-8, as PCRE refuses it.
fn class_match(bytes: &[u8], table: &[(u32, u32)]) -> bool {
    std::str::from_utf8(bytes).is_ok_and(|s| s.chars().any(|c| in_ranges(table, c)))
}

/// `preg_match(AnsiUtils::MISMEASURED_BY_MB_STRWIDTH, $bytes)`.
pub(crate) fn has_mismeasured(bytes: &[u8]) -> bool {
    class_match(bytes, tables::MISMEASURED)
}

/// `preg_match('/[(){}...\p{Po}]/u', $bytes)` of `AnsiUtils::isPunctuation()`.
pub(crate) fn has_punctuation(bytes: &[u8]) -> bool {
    class_match(bytes, tables::PUNCTUATION)
}

/// `preg_match('/\s/u', $bytes)`.
pub(crate) fn has_whitespace(bytes: &[u8]) -> bool {
    class_match(bytes, tables::WHITESPACE)
}

/// `preg_match(TextWrapper::CJK_PATTERN, $bytes)`.
pub(crate) fn has_cjk(bytes: &[u8]) -> bool {
    class_match(bytes, tables::CJK)
}

/// `preg_match('/^[\p{Han}\p{Hiragana}\p{Katakana}\p{Hangul}\p{Bopomofo}]/u', $bytes)`:
/// false on invalid UTF-8, where `preg_match()` fails.
pub(crate) fn starts_with_cjk(bytes: &[u8]) -> bool {
    std::str::from_utf8(bytes)
        .ok()
        .and_then(|s| s.chars().next())
        .is_some_and(|c| in_ranges(tables::CJK, c))
}

/// Whether `/\w/u` matches the character.
#[expect(dead_code, reason = "for WordNavigator.php, not ported yet")]
pub(crate) fn is_word_char(c: char) -> bool {
    in_ranges(tables::WORD, c)
}

/// Whether `/\s/u` matches the character.
#[expect(dead_code, reason = "for WordNavigator.php, not ported yet")]
pub(crate) fn is_whitespace_char(c: char) -> bool {
    in_ranges(tables::WHITESPACE, c)
}

/// Whether `KeyParser::isNonLatinLetterOrDigit()` is true for the character:
/// a letter, mark or digit of a script other than Latin, Common or Inherited.
pub(crate) fn is_non_latin_letter_or_digit(c: char) -> bool {
    in_ranges(tables::NON_LATIN, c)
}

/// `new CodePointString($s)->width(false)`.
pub(crate) fn code_point_width(s: &str) -> usize {
    CodePointString::new(s).width(false)
}

/// `grapheme_str_split($bytes)`: the grapheme clusters, an invalid
/// sequence counting as one character (it takes the marks after it).
pub(crate) fn grapheme_str_split(bytes: &[u8]) -> Vec<&[u8]> {
    if let Ok(s) = std::str::from_utf8(bytes) {
        return symfony_string::intl::str_split(s)
            .into_iter()
            .map(str::as_bytes)
            .collect();
    }

    // Read each invalid sequence as U+FFFD, and map the boundaries back.
    let mut text = String::with_capacity(bytes.len() + 8);
    let mut offsets = Vec::with_capacity(bytes.len() + 1);
    let mut at = 0;
    for unit in units(bytes) {
        let (c, raw) = match unit {
            Unit::Char(c, raw) => (c, raw),
            Unit::Invalid(raw) => ('\u{FFFD}', raw),
        };
        offsets.push((text.len(), at));
        text.push(c);
        at += raw.len();
    }
    offsets.push((text.len(), at));

    let bounds = symfony_string::intl::boundaries(&text);
    let byte_at = |text_at: usize| {
        offsets
            .binary_search_by_key(&text_at, |&(t, _)| t)
            .map_or(bytes.len(), |i| offsets[i].1)
    };
    bounds
        .windows(2)
        .map(|w| &bytes[byte_at(w[0])..byte_at(w[1])])
        .collect()
}

/// Whether a character can start at the byte, for `grapheme_extract()`:
/// ASCII or a UTF-8 lead byte (C2 to F4).
fn starts_character(b: u8) -> bool {
    b < 0x80 || (0xc2..=0xf4).contains(&b)
}

/// Whether the byte is a C0 control or DEL, which a grapheme never spans
/// (only CR LF is one grapheme).
fn is_control(b: u8) -> bool {
    b < 0x20 || b == 0x7f
}

/// `grapheme_extract($bytes, 1, GRAPHEME_EXTR_COUNT, $start, $next)`:
/// the grapheme and `$next`, or `None` where PHP returns false.
///
/// As the oracle shows: a start that is not on a character (a continuation
/// byte, C0, C1 or F5 to FF) moves forward to the next byte that can start
/// one, but `$next` is counted from the start that was given, so the
/// caller reads part of the grapheme again. An invalid sequence counts as
/// one character, like U+FFFD.
pub(crate) fn grapheme_extract(bytes: &[u8], start: usize) -> Option<(&[u8], usize)> {
    let from = start
        + bytes
            .get(start..)?
            .iter()
            .position(|&b| starts_character(b))?;
    let rest = &bytes[from..];
    let len = match rest {
        [b'\r', b'\n', ..] => 2,
        [b, ..] if is_control(*b) => 1,
        // ASCII before ASCII is always a boundary.
        [b, next, ..] if *b < 0x80 && *next < 0x80 => 1,
        _ => {
            let run = rest
                .iter()
                .position(|&b| is_control(b))
                .unwrap_or(rest.len());
            // Split a window of the run, wide enough that the first
            // boundary does not depend on where the window cuts.
            let mut window = run.min(64);
            loop {
                let first = grapheme_str_split(&rest[..window])
                    .first()
                    .map_or(0, |g| g.len());
                if window == run || first + 4 <= window {
                    break first;
                }
                window = run.min(window * 2);
            }
        }
    };
    (len > 0).then(|| (&rest[..len], start + len))
}

/// `max($a, $b)` of two floats: `$b` unless `$a >= $b`, so a NAN second
/// argument wins, as in PHP.
pub(crate) fn max(a: f64, b: f64) -> f64 {
    if a >= b { a } else { b }
}

/// `min($a, $b)` of two floats: `$b` unless `$a <= $b`, so a NAN second
/// argument wins, as in PHP.
pub(crate) fn min(a: f64, b: f64) -> f64 {
    if a <= b { a } else { b }
}

/// `(int) floor($value)`: out of the int range, PHP wraps modulo 2^64.
pub(crate) fn int_floor(value: f64) -> i64 {
    php2rs_compatibility_tools::value::numeric::float_to_int(value.floor())
}

/// `hrtime(true) / 1e9`: seconds on a monotonic clock, counted from the
/// first reading. Under a mocked clock (`php2rs_compatibility_tools::value::clock`), the mocked
/// seconds, as symfony/phpunit-bridge's `ClockMock::hrtime()` gives them.
pub(crate) fn hrtime() -> f64 {
    static ORIGIN: LazyLock<Instant> = LazyLock::new(Instant::now);
    if php2rs_compatibility_tools::value::clock::is_mocked() {
        return php2rs_compatibility_tools::value::clock::microtime();
    }
    ORIGIN.elapsed().as_secs_f64()
}

/// PHP's `(int)` cast of a string: leading whitespace, an optional sign,
/// then the leading digits; saturates like PHP does on overflow.
pub(crate) fn php_int(s: &[u8]) -> i64 {
    let s = s.trim_ascii_start();
    let (negative, digits) = match s.first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    let mut value: i64 = 0;
    for &b in digits.iter().take_while(|b| b.is_ascii_digit()) {
        value = value.saturating_mul(10).saturating_add(i64::from(b - b'0'));
    }
    if negative { -value } else { value }
}

/// The characters `trim()` strips by default: " \t\n\r\0\x0B".
const TRIM_CHARS: &[u8] = b" \t\n\r\0\x0B";

/// `trim($s)`.
pub(crate) fn trim(s: &[u8]) -> &[u8] {
    rtrim(ltrim(s))
}

/// `ltrim($s)`.
pub(crate) fn ltrim(s: &[u8]) -> &[u8] {
    let start = s
        .iter()
        .position(|b| !TRIM_CHARS.contains(b))
        .unwrap_or(s.len());
    &s[start..]
}

/// `rtrim($s)`.
pub(crate) fn rtrim(s: &[u8]) -> &[u8] {
    let end = s
        .iter()
        .rposition(|b| !TRIM_CHARS.contains(b))
        .map_or(0, |end| end + 1);
    &s[..end]
}

/// `preg_replace('/[\r\n]+/', ' ', $text)`.
pub(crate) fn to_single_line(text: &[u8]) -> Vec<u8> {
    let mut result = Vec::with_capacity(text.len());
    let mut in_break = false;
    for &b in text {
        if b == b'\r' || b == b'\n' {
            if !in_break {
                result.push(b' ');
                in_break = true;
            }
        } else {
            result.push(b);
            in_break = false;
        }
    }
    result
}
