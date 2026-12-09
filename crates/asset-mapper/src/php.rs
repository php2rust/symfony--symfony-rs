//! The PHP built-ins the component calls that the workspace's crates do
//! not offer as such: `preg_replace_callback()` with
//! `PREG_OFFSET_CAPTURE` and a callback that may throw, and the
//! importmap renderer's escaping (`htmlspecialchars()` with flags,
//! `addslashes()`, `addcslashes()`, `strtr()`). Written from PHP's
//! documentation; no PHP source is used.
//!
//! Upstream: none

use php_pcre::{Groups, Pcre};

use crate::exception::{Class, Error, Result};

/// `preg_replace_callback($pattern, $callback, $subject, -1, $count,
/// PREG_OFFSET_CAPTURE)`: `callback` gets the subject and the byte
/// ranges of the groups (`None` for a group that did not take part).
/// A matching error is `preg_replace_callback()`'s null, as
/// [`MatchFailed`] with `preg_last_error_msg()`.
pub fn preg_replace_callback(
    pattern: &Pcre,
    subject: &[u8],
    mut callback: impl FnMut(&[u8], &Groups) -> Result<Vec<u8>>,
) -> std::result::Result<Result<Vec<u8>>, MatchFailed> {
    let mut out = Vec::with_capacity(subject.len());
    let mut last = 0;
    let mut pos = 0;
    while pos <= subject.len() {
        let groups = match pattern.captures_from(subject, pos) {
            Ok(Some(groups)) => groups,
            Ok(None) => break,
            Err(e) => return Err(MatchFailed(e.0)),
        };
        let Some((start, end)) = groups[0] else {
            break;
        };
        out.extend_from_slice(&subject[last..start]);
        match callback(subject, &groups) {
            Ok(replacement) => out.extend(replacement),
            Err(e) => return Ok(Err(e)),
        }
        last = end;
        pos = if end == start { end + 1 } else { end };
    }
    out.extend_from_slice(&subject[last.min(subject.len())..]);
    Ok(Ok(out))
}

/// `preg_last_error_msg()` after a failed `preg_*` call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchFailed(pub String);

/// The text of group `n`, or `None`.
pub fn group<'a>(subject: &'a [u8], groups: &Groups, n: usize) -> Option<&'a [u8]> {
    groups
        .get(n)
        .copied()
        .flatten()
        .map(|(start, end)| &subject[start..end])
}

/// A pattern compiled once; a pattern the translation refuses is a bug
/// in this port, reported as a `\LogicException` where it is used.
pub fn compile(pattern: &[u8]) -> Result<Pcre> {
    Pcre::new(pattern).map_err(|e| Error::new(Class::PhpLogic, e.to_string()))
}

/// Which quotes `htmlspecialchars()` writes as entities.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quotes {
    /// `ENT_COMPAT`: `"` only.
    Double,
    /// `ENT_NOQUOTES`: neither.
    None,
}

/// `htmlspecialchars($string, $quotes [| ENT_SUBSTITUTE], 'UTF-8')`:
/// `& < >` (and `"` for [`Quotes::Double`]) as entities, existing
/// entities encoded again. Text that is not UTF-8 is `''`, or with
/// `substitute` (`ENT_SUBSTITUTE`) has each invalid sequence replaced
/// by U+FFFD.
pub fn htmlspecialchars(text: &[u8], quotes: Quotes, substitute: bool) -> Vec<u8> {
    let valid;
    let text = match std::str::from_utf8(text) {
        Ok(_) => text,
        Err(_) if substitute => {
            valid = String::from_utf8_lossy(text).into_owned().into_bytes();
            &valid
        }
        Err(_) => return Vec::new(),
    };
    let mut out = Vec::with_capacity(text.len());
    for &b in text {
        match b {
            b'&' => out.extend_from_slice(b"&amp;"),
            b'<' => out.extend_from_slice(b"&lt;"),
            b'>' => out.extend_from_slice(b"&gt;"),
            b'"' if quotes == Quotes::Double => out.extend_from_slice(b"&quot;"),
            b => out.push(b),
        }
    }
    out
}
/// `addslashes($string)`: a backslash before `'`, `"`, `\` and NUL
/// (written `\0`).
/// (written `\\0`).
pub fn addslashes(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    for &b in text {
        match b {
            b'\'' | b'"' | b'\\' => {
                out.push(b'\\');
                out.push(b);
            }
            0 => out.extend_from_slice(b"\\0"),
            b => out.push(b),
        }
    }
    out
}

/// `addcslashes($string, $characters)` for printable characters (no
/// `..` range): a backslash before each.
pub fn addcslashes(text: &[u8], characters: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    for &b in text {
        if characters.contains(&b) {
            out.push(b'\\');
        }
        out.push(b);
    }
    out
}

/// `strtr($string, $pairs)` with one-byte keys.
pub fn strtr_bytes(text: &[u8], pairs: &[(u8, &[u8])]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    for &b in text {
        match pairs.iter().find(|(from, _)| *from == b) {
            Some((_, to)) => out.extend_from_slice(to),
            None => out.push(b),
        }
    }
    out
}
