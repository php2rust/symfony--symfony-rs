//! The PHP functions the component calls, on strings: `trim()`, the
//! `ctype_*()` tests, and compiled `preg_*()` patterns.
//!
//! Upstream: none

use php2rs_compatibility_tools::regex::Pcre;

/// A `preg_*()` pattern compiled once: `pcre!("/^\d+$/")`.
macro_rules! pcre {
    ($pattern:expr) => {{
        static PATTERN: std::sync::LazyLock<Option<php2rs_compatibility_tools::regex::Pcre>> =
            std::sync::LazyLock::new(|| $crate::php::compile(&$pattern));
        PATTERN.as_ref()
    }};
}
pub(crate) use pcre;

/// Compiles a `preg_*()` pattern, `None` where PHP warns that it does not
/// compile.
pub fn compile(pattern: &str) -> Option<Pcre> {
    Pcre::new(pattern.as_bytes()).ok()
}

/// `preg_match($pattern, $subject)`, false where PHP returns `false`.
pub fn preg_match(pattern: Option<&Pcre>, subject: &str) -> bool {
    pattern.is_some_and(|pattern| pattern.is_match(subject.as_bytes()).unwrap_or(false))
}

/// `preg_match($pattern, $subject, $matches)`: the groups, `""` for a
/// group that did not take part.
pub fn preg_captures(pattern: Option<&Pcre>, subject: &str) -> Option<Vec<String>> {
    let groups = pattern?.captures_from(subject.as_bytes(), 0).ok()??;
    // PHP drops the trailing groups that did not take part
    let last = groups.iter().rposition(Option::is_some).unwrap_or(0);
    Some(
        groups[..=last]
            .iter()
            .map(|group| {
                group
                    .and_then(|(start, end)| subject.get(start..end))
                    .unwrap_or_default()
                    .to_owned()
            })
            .collect(),
    )
}

/// The characters `trim()` strips.
const fn is_trimmed(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\0' | '\u{b}')
}

/// `trim($s)`.
pub fn trim(s: &str) -> &str {
    s.trim_matches(is_trimmed)
}

/// `ltrim($s, $chars)` for one character.
pub fn ltrim_char(s: &str, c: char) -> &str {
    s.trim_start_matches(c)
}

/// `ctype_space()` of one byte.
pub const fn is_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'\x0b' | b'\x0c')
}

/// `ctype_alnum($c) || '_' === $c` of one byte.
pub const fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// `substr($s, $start, $length)` at byte offsets, empty where the
/// offsets do not fall on characters.
pub fn substr(s: &str, start: usize, length: Option<usize>) -> &str {
    let end = length.map_or(s.len(), |length| start.saturating_add(length).min(s.len()));
    s.get(start.min(s.len())..end).unwrap_or_default()
}
