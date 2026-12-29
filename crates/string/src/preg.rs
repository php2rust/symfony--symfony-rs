//! PHP's `preg_match()`, `preg_match_all()`, `preg_split()`,
//! `preg_replace()` and `preg_replace_callback()` as symfony/string calls
//! them, on patterns compiled by php-pcre. Written from the PHP manual (no
//! php-src, PLAN.md decision 8).
//!
//! Matches are found left to right; after an empty match the next search
//! first tries for a match that is not empty at the same place, and then
//! starts one character later (one code point under `/u`). A named group is
//! under its name and then under its number. A callback gets the groups by
//! number only.
//!
//! Upstream: none

use php2rs_compatibility_tools::regex::{Groups, MatchError, Pcre, PcreError};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::exception::{Error, Result};

/// `PREG_PATTERN_ORDER`.
pub const PATTERN_ORDER: i64 = 1;
/// `PREG_SET_ORDER`.
pub const SET_ORDER: i64 = 2;
/// `PREG_OFFSET_CAPTURE`.
pub const OFFSET_CAPTURE: i64 = 256;
/// `PREG_UNMATCHED_AS_NULL`.
pub const UNMATCHED_AS_NULL: i64 = 512;
/// `PREG_SPLIT_NO_EMPTY`.
pub const SPLIT_NO_EMPTY: i64 = 1;
/// `PREG_SPLIT_DELIM_CAPTURE`.
pub const SPLIT_DELIM_CAPTURE: i64 = 2;
/// `PREG_SPLIT_OFFSET_CAPTURE`.
pub const SPLIT_OFFSET_CAPTURE: i64 = 4;

/// Where the next search starts.
struct Search {
    at: usize,
    /// The match before was empty and ended here.
    after_empty: bool,
}

impl Search {
    const fn at(at: usize) -> Self {
        Self {
            at,
            after_empty: false,
        }
    }
}

/// A compiled pattern and whether it carries `/u`.
pub struct Regex {
    pcre: Pcre,
    utf8: bool,
}

fn modifiers(pattern: &[u8]) -> &[u8] {
    let Some(&open) = pattern.iter().find(|b| !b.is_ascii_whitespace()) else {
        return &[];
    };
    let close = match open {
        b'(' => b')',
        b'{' => b'}',
        b'[' => b']',
        b'<' => b'>',
        other => other,
    };
    match pattern.iter().rposition(|&b| b == close) {
        Some(at) if at > 0 => &pattern[at + 1..],
        _ => &[],
    }
}

impl Regex {
    /// Compiles a delimited pattern. A pattern PHP rejects is an
    /// `InvalidArgumentException` (upstream turns the warning into one);
    /// one php-pcre does not translate is refused.
    pub fn new(pattern: &[u8], function: &str) -> Result<Self> {
        let pcre = Pcre::new(pattern).map_err(|e| match e {
            PcreError::Compile(m) => Error::invalid(format!("{function}(): {m}")),
            PcreError::Unsupported(m) => Error::Unsupported(m),
        })?;
        Ok(Self {
            utf8: modifiers(pattern).contains(&b'u'),
            pcre,
        })
    }

    fn step(&self, subject: &[u8], at: usize) -> usize {
        if self.utf8 {
            let mut next = at + 1;
            while next < subject.len() && subject[next] & 0xc0 == 0x80 {
                next += 1;
            }
            next
        } else {
            at + 1
        }
    }

    fn check_subject(&self, subject: &[u8], function: &str) -> Result<()> {
        if self.utf8 && std::str::from_utf8(subject).is_err() {
            return Err(Error::runtime(format!(
                "{function} failed with error: Malformed UTF-8 characters, possibly incorrectly encoded"
            )));
        }
        Ok(())
    }

    /// Every match from `offset`, at most `limit`.
    pub fn all(&self, subject: &[u8], offset: usize, limit: Option<usize>) -> Result<Vec<Groups>> {
        if offset == 0 && limit.is_none() {
            // Checks once that the subject is UTF-8, not at each match
            return self
                .pcre
                .captures_all(subject)
                .map_err(|e| Error::runtime(format!("Matching failed with error: {e}")));
        }
        let mut found = Vec::new();
        let mut search = Search::at(offset);
        while limit.is_none_or(|l| found.len() < l) {
            let Some(groups) = self
                .next(subject, &mut search)
                .map_err(|e| Error::runtime(format!("Matching failed with error: {e}")))?
            else {
                break;
            };
            found.push(groups);
        }
        Ok(found)
    }

    /// The next match.
    fn next(
        &self,
        subject: &[u8],
        search: &mut Search,
    ) -> std::result::Result<Option<Groups>, MatchError> {
        while search.at <= subject.len() {
            let groups = if search.after_empty {
                self.pcre.captures_not_empty_at(subject, search.at)?
            } else {
                self.pcre.captures_from(subject, search.at)?
            };
            if let Some(groups) = groups
                && let Some(Some((start, end))) = groups.first().copied()
            {
                *search = Search {
                    at: end,
                    after_empty: start == end,
                };
                return Ok(Some(groups));
            }
            if !search.after_empty {
                break;
            }
            *search = Search::at(self.step(subject, search.at));
        }
        Ok(None)
    }

    /// The first match from `offset`.
    pub fn first(&self, subject: &[u8], offset: usize) -> Result<Option<Groups>> {
        Ok(self.all(subject, offset, Some(1))?.into_iter().next())
    }

    /// `preg_replace_callback($pattern, $callback, $subject, $limit)`.
    pub fn replace_callback(
        &self,
        subject: &[u8],
        limit: Option<usize>,
        mut callback: impl FnMut(&[Option<&[u8]>]) -> Result<Vec<u8>>,
    ) -> Result<Vec<u8>> {
        self.check_subject(subject, "Matching")?;
        let mut out = Vec::with_capacity(subject.len());
        let mut last = 0;
        for groups in self.all(subject, 0, limit)? {
            let Some((start, end)) = groups[0] else {
                continue;
            };
            let texts: Vec<Option<&[u8]>> = groups
                .iter()
                .map(|g| g.map(|(s, e)| &subject[s..e]))
                .collect();
            out.extend_from_slice(&subject[last..start]);
            out.extend(callback(&texts)?);
            last = end;
        }
        out.extend_from_slice(&subject[last..]);
        Ok(out)
    }

    /// `preg_replace($pattern, $replacement, $subject, $limit)`: `$n`,
    /// `${n}` and `\n` (n up to 99) name groups; an unmatched or missing
    /// group is empty.
    pub fn replace(
        &self,
        subject: &[u8],
        replacement: &[u8],
        limit: Option<usize>,
    ) -> Result<Vec<u8>> {
        self.replace_callback(subject, limit, |groups| Ok(expand(replacement, groups)))
    }

    /// `preg_split($pattern, $subject, $limit, $flags)`: the pieces, each
    /// with its byte offset (-1 for a group that took no part in the match).
    #[expect(
        clippy::cast_possible_wrap,
        reason = "PHP's int and float conversions, offsets and lengths, as upstream"
    )]
    pub fn split(&self, subject: &[u8], limit: i64, flags: i64) -> Result<Vec<(Vec<u8>, i64)>> {
        self.check_subject(subject, "Splitting")?;
        let no_empty = flags & SPLIT_NO_EMPTY != 0;
        let delim_capture = flags & SPLIT_DELIM_CAPTURE != 0;
        // Each byte ends two matches at most, the second of them empty
        let limit = usize::try_from(limit)
            .ok()
            .filter(|&limit| limit > 0 && limit <= 2 * subject.len() + 2);
        let mut pieces: Vec<(Vec<u8>, i64)> = Vec::new();
        let mut cuts = 0;
        let mut last = 0;
        let failed = |e| Error::runtime(format!("Splitting failed with error: {e}"));
        let mut search = Search::at(0);
        let mut all = match limit {
            // Checks once that the subject is UTF-8, not at each match
            None => Some(self.pcre.captures_all(subject).map_err(failed)?.into_iter()),
            Some(_) => None,
        };
        while limit.is_none_or(|l| cuts + 1 < l) {
            let groups = match &mut all {
                Some(all) => all.next(),
                None => self.next(subject, &mut search).map_err(failed)?,
            };
            let Some(groups) = groups else { break };
            let Some((start, end)) = groups[0] else { break };
            if !(no_empty && start == last) {
                pieces.push((subject[last..start].to_vec(), last as i64));
                cuts += 1;
            }
            if delim_capture {
                let matched = groups.iter().rposition(Option::is_some).unwrap_or(0);
                for group in &groups[1..=matched] {
                    let (piece, at) =
                        group.map_or((&[][..], -1), |(s, e)| (&subject[s..e], s as i64));
                    if !(no_empty && piece.is_empty()) {
                        pieces.push((piece.to_vec(), at));
                    }
                }
            }
            last = end;
        }
        if !(no_empty && last == subject.len()) {
            pieces.push((subject[last..].to_vec(), last as i64));
        }
        Ok(pieces)
    }
}

fn expand(replacement: &[u8], groups: &[Option<&[u8]>]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    let digits_at = |j: usize| -> (usize, usize) {
        let mut n = 0;
        let mut k = j;
        while k < replacement.len() && k < j + 2 && replacement[k].is_ascii_digit() {
            n = n * 10 + usize::from(replacement[k] - b'0');
            k += 1;
        }
        (n, k)
    };
    while i < replacement.len() {
        let c = replacement[i];
        let next = replacement.get(i + 1).copied();
        if (c == b'$' || c == b'\\') && next.is_some_and(|b| b.is_ascii_digit()) {
            let (n, k) = digits_at(i + 1);
            if let Some(Some(g)) = groups.get(n) {
                out.extend_from_slice(g);
            }
            i = k;
        } else if c == b'$'
            && next == Some(b'{')
            && replacement.get(i + 2).is_some_and(u8::is_ascii_digit)
        {
            let (n, k) = digits_at(i + 2);
            if replacement.get(k) == Some(&b'}') {
                if let Some(Some(g)) = groups.get(n) {
                    out.extend_from_slice(g);
                }
                i = k + 1;
            } else {
                out.push(c);
                i += 1;
            }
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

#[expect(
    clippy::cast_possible_wrap,
    reason = "PHP's int and float conversions, offsets and lengths, as upstream"
)]
fn group_value(subject: &[u8], group: Option<(usize, usize)>, offset_capture: bool) -> Value {
    let text = match group {
        Some((s, e)) => Value::string(subject[s..e].to_vec()),
        None => Value::Null,
    };
    if !offset_capture {
        return text;
    }
    let mut pair = PhpArray::new();
    pair.insert(0, text);
    pair.insert(1, Value::Int(group.map_or(-1, |(s, _)| s as i64)));
    Value::Array(pair)
}

#[expect(
    clippy::cast_possible_wrap,
    reason = "PHP's int and float conversions, offsets and lengths, as upstream"
)]
fn groups_array(regex: &Regex, subject: &[u8], groups: &Groups, offset_capture: bool) -> PhpArray {
    let mut array = PhpArray::new();
    for ((i, group), name) in groups.iter().enumerate().zip(regex.pcre.group_names()) {
        let value = group_value(subject, *group, offset_capture);
        if let Some(name) = name.map(Key::from_bytes)
            // Of the groups that share a name (`/J`), the one that matched
            && (group.is_some() || !array.contains_key(&name))
        {
            array.insert(name, value.clone());
        }
        array.insert(i as i64, value);
    }
    array
}

/// `preg_match()` or, with `PREG_PATTERN_ORDER` or `PREG_SET_ORDER` in
/// `flags`, `preg_match_all()`, always with `PREG_UNMATCHED_AS_NULL`
/// (symfony/string adds it): the `$matches` array.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "PHP's int and float conversions, offsets and lengths, as upstream"
)]
pub fn matches(regex: &Regex, subject: &[u8], flags: i64, offset: i64) -> Result<Value> {
    regex.check_subject(subject, "Matching")?;
    let offset_capture = flags & OFFSET_CAPTURE != 0;
    let len = subject.len() as i64;
    let offset = if offset < 0 {
        (len + offset).max(0)
    } else {
        offset
    };
    if offset > len {
        return Err(Error::runtime(
            "Matching failed with error: Internal error".to_owned(),
        ));
    }
    let offset = offset as usize;
    if regex.utf8 && subject.get(offset).is_some_and(|b| b & 0xc0 == 0x80) {
        return Err(Error::runtime(
            "Matching failed with error: The offset did not correspond to the beginning of a valid UTF-8 code point"
                .to_owned(),
        ));
    }
    if flags & (PATTERN_ORDER | SET_ORDER) == 0 {
        return Ok(Value::Array(match regex.first(subject, offset)? {
            Some(groups) => groups_array(regex, subject, &groups, offset_capture),
            None => PhpArray::new(),
        }));
    }
    let found = regex.all(subject, offset, None)?;
    let mut out = PhpArray::new();
    if flags & SET_ORDER != 0 {
        for (i, groups) in found.iter().enumerate() {
            out.insert(
                i as i64,
                Value::Array(groups_array(regex, subject, groups, offset_capture)),
            );
        }
        return Ok(Value::Array(out));
    }
    for (g, name) in regex.pcre.group_names().into_iter().enumerate() {
        let mut column = PhpArray::new();
        for (i, groups) in found.iter().enumerate() {
            column.insert(
                i as i64,
                group_value(subject, groups.get(g).copied().flatten(), offset_capture),
            );
        }
        if let Some(name) = name {
            out.insert(Key::from_bytes(name), Value::Array(column.clone()));
        }
        out.insert(g as i64, Value::Array(column));
    }
    Ok(Value::Array(out))
}
