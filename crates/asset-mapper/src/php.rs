//! The PHP built-ins the component calls that the workspace's crates do
//! not offer as such: `preg_replace_callback()` with
//! `PREG_OFFSET_CAPTURE` and a callback that may throw. Written from
//! PHP's documentation; no PHP source is used.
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
