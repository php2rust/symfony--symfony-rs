//! Port of Symfony\Component\Finder\Gitignore.php.
//!
//! Upstream's `preg_*` calls run on its own patterns through pcre.rs.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//! Authors: Michael Voříšek, Ahmed Abdou.
//!
//! Upstream: symfony/finder Gitignore.php

use std::sync::LazyLock;

use crate::exception::Error;
use crate::pcre::{Pcre, preg_quote};

pub(crate) struct Patterns {
    pub(crate) newline: Pcre,
    trailing_spaces: Pcre,
    parts: Pcre,
    double_star: Pcre,
    star: Pcre,
    question: Pcre,
    bracket_item: Pcre,
}

/// git's character classes only match ASCII characters, and its "space"
/// class matches neither vertical tabs nor form feeds.
const CHARACTER_CLASSES: [(&[u8], &[u8]); 12] = [
    (b"alnum", b"0-9A-Za-z"),
    (b"alpha", b"A-Za-z"),
    (b"blank", br"\t\x20"),
    (b"cntrl", br"\x00-\x1F\x7F"),
    (b"digit", b"0-9"),
    (b"graph", br"\x21-\x7E"),
    (b"lower", b"a-z"),
    (b"print", br"\x20-\x7E"),
    (b"punct", br"\x21-\x2F\x3A-\x40\x5B-\x60\x7B-\x7E"),
    (b"space", br"\t\n\r\x20"),
    (b"upper", b"A-Z"),
    (b"xdigit", b"0-9A-Fa-f"),
];

/// An item of a bracket expression: a `[:class:]`, or a character
/// optionally followed by "-" and the end of a range.
const BRACKET_ITEM: &str = r"(?>\[:[^\]]*:\]|(?:\\.|[^\\])(?:-(?:\\.|[^\\\]]))?)";

pub(crate) static PATTERNS: LazyLock<Result<Patterns, Error>> = LazyLock::new(|| {
    let parts = format!(r"~(\\.|\[[!^]?+{BRACKET_ITEM}(?:(?!\]){BRACKET_ITEM})*+\])~s");
    Ok(Patterns {
        // git skips a UTF-8 BOM at the start of the file
        newline: Pcre::new(br"~^\xEF\xBB\xBF|\r\n?|\n~")?,
        trailing_spaces: Pcre::new(br"~(?<!\\)((?:\\\\)*+) +$~")?,
        parts: Pcre::new(parts.as_bytes())?,
        double_star: Pcre::new(br"~(?<=^|/|\\x2F)(?:(?:\\\*){2,}(/|$|(?=\\x2F)))+~")?,
        star: Pcre::new(br"~(?:\\\*)+~")?,
        question: Pcre::new(br"~\\\?~")?,
        bracket_item: Pcre::new(br"~\[:([^\]]*):\]|(\\?+.)(?:-(\\?+.))?~s")?,
    })
});

pub(crate) fn patterns() -> Result<&'static Patterns, Error> {
    PATTERNS.as_ref().map_err(Clone::clone)
}

#[expect(clippy::needless_pass_by_value, reason = "a map_err() callback")]
fn matching(e: crate::pcre::MatchError) -> Error {
    Error::Runtime(e.to_string())
}

/// `preg_split($pattern, $subject)` (no limit, no flags), or with
/// `PREG_SPLIT_DELIM_CAPTURE` when `captures` is set.
pub(crate) fn preg_split(
    pattern: &Pcre,
    subject: &[u8],
    captures: bool,
) -> Result<Vec<Vec<u8>>, Error> {
    let mut parts = Vec::new();
    let mut last = 0;
    let mut pos = 0;
    while pos <= subject.len() {
        let Some(groups) = pattern.captures_from(subject, pos).map_err(matching)? else {
            break;
        };
        let Some((start, end)) = groups[0] else { break };
        if end == start {
            // an empty match splits nothing; try one byte further
            if start >= subject.len() {
                break;
            }
            pos = start + 1;
            continue;
        }
        parts.push(subject[last..start].to_vec());
        if captures {
            for (s, e) in groups.iter().skip(1).flatten() {
                parts.push(subject[*s..*e].to_vec());
            }
        }
        last = end;
        pos = end;
    }
    parts.push(subject[last..].to_vec());
    Ok(parts)
}

/// Gitignore matches against text.
pub struct Gitignore;

impl Gitignore {
    /// `Gitignore::toRegex($gitignoreFileContent)`: a regexp equivalent
    /// to the gitignore patterns
    /// (<https://git-scm.com/docs/gitignore#_pattern_format>).
    pub fn to_regex(content: &[u8]) -> Result<Vec<u8>, Error> {
        Self::build_regex(content, false)
    }

    /// `Gitignore::toRegexMatchingNegatedPatterns($gitignoreFileContent)`.
    pub fn to_regex_matching_negated_patterns(content: &[u8]) -> Result<Vec<u8>, Error> {
        Self::build_regex(content, true)
    }

    fn build_regex(content: &[u8], inverted: bool) -> Result<Vec<u8>, Error> {
        let p = patterns()?;
        let lines = preg_split(&p.newline, content, false)?;
        let mut res = Self::line_to_regex(b"")?;
        let mut alternatives: Vec<Vec<u8>> = Vec::new();
        for line in lines {
            // only a line starting with "#" is a comment, and only trailing spaces are stripped
            if line.starts_with(b"#") {
                continue;
            }
            let line = p.trailing_spaces.replace(&line, b"$1").map_err(matching)?;
            let (line, is_negative) = match line.strip_prefix(b"!") {
                Some(rest) => (rest.to_vec(), true),
                None => (line, false),
            };
            if !line.is_empty() {
                if is_negative ^ inverted {
                    // a negative pattern only cancels the patterns before it, so it opens a new nesting level
                    let mut r = b"(?!".to_vec();
                    r.extend(Self::line_to_regex(&line)?);
                    r.extend_from_slice(b"$)");
                    r.extend(Self::alternate(res, &mut alternatives));
                    res = r;
                } else {
                    alternatives.push(Self::line_to_regex(&line)?);
                }
            }
        }
        let mut out = b"~^(?:".to_vec();
        out.extend(Self::alternate(res, &mut alternatives));
        out.extend_from_slice(b")~s");
        Ok(out)
    }

    /// Consecutive patterns share a single group, so deep nesting stays
    /// proportional to the number of negative patterns.
    fn alternate(res: Vec<u8>, alternatives: &mut Vec<Vec<u8>>) -> Vec<u8> {
        if alternatives.is_empty() {
            return res;
        }
        let mut regex = b"(?:".to_vec();
        regex.extend(res);
        for a in alternatives.drain(..) {
            regex.push(b'|');
            regex.extend(a);
        }
        regex.push(b')');
        regex
    }

    fn line_to_regex(line: &[u8]) -> Result<Vec<u8>, Error> {
        if line.is_empty() {
            return Ok(b"$f".to_vec()); // always false
        }
        let p = patterns()?;
        let mut line = line;
        let slash = line.iter().position(|&c| c == b'/');
        let is_absolute = match slash {
            Some(pos) if line.len() - 1 != pos => {
                if pos == 0 {
                    line = &line[1..];
                }
                true
            }
            _ => false,
        };
        let mut regex = Vec::new();
        // bracket expressions are read as git's wildmatch.c does: a "]" right after "[", "[!" or "[^" is a character, not the end
        for (i, part) in preg_split(&p.parts, line, true)?.iter().enumerate() {
            if i % 2 == 0 {
                if part.contains(&b'[') || part.ends_with(b"\\") {
                    return Ok(b"$f".to_vec()); // an unterminated bracket expression or a trailing backslash never matches
                }
                regex.extend(preg_quote(part, Some(b'~')));
            } else if let [b'\\', escaped, ..] = part[..] {
                // escaped characters are written in hex so that the replacements below leave them alone
                regex.extend(format!(r"\x{escaped:02X}").bytes());
            } else if let Some(class) = Self::bracket_to_regex(part)? {
                regex.extend(class);
            } else {
                return Ok(b"$f".to_vec()); // an unknown character class never matches
            }
        }
        // consecutive asterisks only match slashes when they form a whole path segment
        let regex = p
            .double_star
            .replace(&regex, b"(?:(?:(?!//).(?<!//))+$1)?")
            .map_err(matching)?;
        let regex = p.star.replace(&regex, b"[^/]*").map_err(matching)?;
        let regex = p.question.replace(&regex, b"[^/]").map_err(matching)?;
        let mut out = if is_absolute {
            Vec::new()
        } else {
            b"(?:[^/]+/)*".to_vec()
        };
        out.extend(regex);
        if !line.ends_with(b"/") {
            out.extend_from_slice(b"(?:$|/)");
        }
        Ok(out)
    }

    /// Reads a bracket expression as git's wildmatch.c does, or returns
    /// `None` when it uses an unknown character class.
    ///
    /// A range that ends before its start only matches its start, and no
    /// bracket expression matches a slash.
    fn bracket_to_regex(bracket: &[u8]) -> Result<Option<Vec<u8>>, Error> {
        let is_negated = matches!(bracket.get(1), Some(b'!' | b'^'));
        let mut is_known = true;
        let items = &bracket[if is_negated { 2 } else { 1 }..bracket.len() - 1];
        let class = patterns()?
            .bracket_item
            .replace_callback(items, |m| {
                let last = |i: usize| m.get(i).copied().flatten().and_then(<[u8]>::last);
                let Some(from) = last(2) else {
                    let name = m.get(1).copied().flatten().unwrap_or_default();
                    let class = CHARACTER_CLASSES.iter().find(|(known, _)| *known == name);
                    is_known &= class.is_some();
                    return class.map_or_else(Vec::new, |(_, class)| class.to_vec());
                };
                match last(3) {
                    Some(to) if from < to => format!(r"\x{from:02X}-\x{to:02X}"),
                    _ => format!(r"\x{from:02X}"),
                }
                .into_bytes()
            })
            .map_err(matching)?;
        let open: &[u8] = if is_negated { b"(?!/)[^" } else { b"(?!/)[" };
        Ok(is_known.then(|| [open, &class, b"]"].concat()))
    }
}
