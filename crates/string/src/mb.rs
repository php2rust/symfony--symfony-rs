//! PHP's mbstring functions as symfony/string calls them, on UTF-8:
//! `mb_strtolower()` (with the conditional final sigma), `mb_strtoupper()`,
//! `mb_convert_case()` (title, full and simple fold),
//! `mb_strlen()`, `mb_substr()`, the `mb_*pos()` family and `mb_ord()`.
//! `mb_convert_encoding()` is in [`crate::encoding`].
//!
//! The case mappings are mbstring's own, recorded per code point from the
//! oracle (`case_tables.rs`, generated from `tests/data/case.tsv`); the
//! functions are written from the PHP manual (no php-src, PLAN.md decision
//! 8) and checked against `tests/data/builtins.json`.
//!
//! Upstream: none

use crate::{case_tables as t, php};

fn lookup(table: &'static [(u32, &'static str)], c: char) -> Option<&'static str> {
    table
        .binary_search_by_key(&(c as u32), |&(cp, _)| cp)
        .ok()
        .map(|i| table[i].1)
}

pub(crate) fn in_ranges(table: &[(u32, u32)], cp: u32) -> bool {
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

fn map(s: &str, table: &'static [(u32, &'static str)]) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match lookup(table, c) {
            Some(m) => out.push_str(m),
            None => out.push(c),
        }
    }
    out
}

fn is_cased(c: char) -> bool {
    in_ranges(t::CASED, c as u32)
}

fn is_case_ignorable(c: char) -> bool {
    in_ranges(t::CASE_IGNORABLE, c as u32)
}

/// The lowercase of `chars[i]` as `mb_strtolower()` maps it: a capital
/// sigma becomes final (`ς`) after a cased letter and not before one,
/// case-ignorable characters skipped on both sides.
fn lower_at(chars: &[char], i: usize, out: &mut String) {
    let c = chars[i];
    if c == '\u{3A3}' {
        let before = chars[..i]
            .iter()
            .rev()
            .find(|&&p| !is_case_ignorable(p))
            .is_some_and(|&p| is_cased(p));
        let after = chars[i + 1..]
            .iter()
            .find(|&&n| !is_case_ignorable(n))
            .is_some_and(|&n| is_cased(n));
        out.push(if before && !after {
            '\u{3C2}'
        } else {
            '\u{3C3}'
        });
        return;
    }
    match lookup(t::LOWER, c) {
        Some(m) => out.push_str(m),
        None => out.push(c),
    }
}

/// `mb_strtolower($s, 'UTF-8')`, with the conditional final sigma.
pub fn strtolower(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    for i in 0..chars.len() {
        lower_at(&chars, i, &mut out);
    }
    out
}

/// `mb_convert_case($s, MB_CASE_TITLE, 'UTF-8')`: the title case of a
/// character that follows neither a cased nor a case-ignorable one (or
/// starts the string), the lower case of the others; a case-ignorable
/// character leaves the mode as it was.
pub fn convert_case_title(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut title_mode = true;
    for (i, &c) in chars.iter().enumerate() {
        if title_mode {
            out.push_str(&title_char(c));
        } else {
            lower_at(&chars, i, &mut out);
        }
        if !is_case_ignorable(c) {
            title_mode = !is_cased(c);
        }
    }
    out
}

/// `mb_strtoupper($s, 'UTF-8')`.
pub fn strtoupper(s: &str) -> String {
    map(s, t::UPPER)
}

/// `mb_convert_case($c, MB_CASE_TITLE, 'UTF-8')` for one code point.
pub fn title_char(c: char) -> String {
    lookup(t::TITLE, c).map_or_else(|| c.to_string(), str::to_owned)
}

/// `mb_convert_case($s, MB_CASE_FOLD_SIMPLE, 'UTF-8')`.
pub fn fold_simple(s: &str) -> String {
    map(s, t::FOLD_SIMPLE)
}

/// `mb_convert_case($s, MB_CASE_FOLD, 'UTF-8')`.
pub fn fold(s: &str) -> String {
    map(s, t::FOLD)
}

/// `mb_strlen($s, 'UTF-8')`.
pub fn strlen(s: &str) -> usize {
    s.chars().count()
}

/// Byte offsets of the code points of `s`, and `s.len()` at the end.
fn char_bounds(s: &str) -> Vec<usize> {
    s.char_indices()
        .map(|(i, _)| i)
        .chain(std::iter::once(s.len()))
        .collect()
}

/// `mb_substr($s, $start, $length, 'UTF-8')`.
pub fn substr(s: &str, start: i64, length: Option<i64>) -> &str {
    let bounds = char_bounds(s);
    let (from, to) = php::substr_range(bounds.len() - 1, start, length);
    &s[bounds[from]..bounds[to]]
}

fn chars_ci(s: &str, ci: bool) -> Vec<char> {
    if ci {
        fold_simple(s).chars().collect()
    } else {
        s.chars().collect()
    }
}

/// `mb_strpos($h, $n, $offset, 'UTF-8')` (`mb_stripos()` with `ci`), in
/// code points. `None` for no match and for an offset outside the
/// haystack (a `ValueError`).
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "PHP's int and float conversions, offsets and lengths, as upstream"
)]
pub fn strpos(h: &str, n: &str, offset: i64, ci: bool) -> Option<usize> {
    let (h, n) = (chars_ci(h, ci), chars_ci(n, ci));
    let len = h.len() as i64;
    let offset = if offset < 0 { offset + len } else { offset };
    if offset < 0 || offset > len || n.len() > h.len() {
        return None;
    }
    (offset as usize..=h.len() - n.len()).find(|&i| h[i..i + n.len()] == n[..])
}

/// `mb_strrpos($h, $n, $offset, 'UTF-8')` (`mb_strripos()` with `ci`).
pub fn strrpos(h: &str, n: &str, offset: i64, ci: bool) -> Option<usize> {
    let (h, n) = (chars_ci(h, ci), chars_ci(n, ci));
    let (lo, hi) = php::rpos_bounds(h.len(), n.len(), offset)?;
    if lo > hi {
        return None;
    }
    (lo..=hi).rev().find(|&i| h[i..i + n.len()] == n[..])
}

/// `mb_ord($c, 'UTF-8')` of the first code point.
pub fn ord(s: &str) -> Option<u32> {
    s.chars().next().map(|c| c as u32)
}
