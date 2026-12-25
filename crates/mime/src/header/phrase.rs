//! `AbstractHeader::PHRASE_REGEX` (RFC 2822's `phrase`) as a matcher. The
//! pattern has possessive quantifiers only, so each rule has one end, and
//! a rule is a function that gives it.
//!
//! Upstream: none

fn is_wsp(b: u8) -> bool {
    b == b' ' || b == b'\t'
}

/// `(?:[ \t]*+\r\n)?[ \t]`: folding white space.
fn fws(s: &[u8], i: usize) -> Option<usize> {
    let rest = s.get(i..)?;
    let spaces = rest.iter().take_while(|&&b| is_wsp(b)).count();
    match rest.get(spaces..) {
        Some([b'\r', b'\n', b' ' | b'\t', ..]) => Some(i + spaces + 3),
        _ => (spaces > 0).then_some(i + 1),
    }
}

/// `[\x01-\x08\x0B\x0C\x0E-\x19]`: the controls both `ctext` and `qtext`
/// take.
fn is_control(b: u8) -> bool {
    matches!(b, 0x01..=0x08 | 0x0B | 0x0C | 0x0E..=0x19)
}

fn is_atext(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"!#$%&'*+-/=?^_`{}|~".contains(&b)
}

/// `\((?:ctext++|\r\n[ \t]|comment)*+\)`. A nested comment that does not
/// end leaves its `(`, where the outer one cannot end either.
fn comment(s: &[u8], mut i: usize) -> Option<usize> {
    let mut depth = 0usize;
    loop {
        match s.get(i..)? {
            [b'(', ..] => depth += 1,
            [b')', ..] if depth == 1 => return Some(i + 1),
            [b')', ..] if depth > 1 => depth -= 1,
            _ if depth == 0 => return None,
            [b'\r', b'\n', b' ' | b'\t', ..] => i += 2,
            [b, ..] if is_control(*b) || is_wsp(*b) => {}
            [0x21..=0x27 | 0x2a..=0x5b | 0x5d..=0x7f, ..] => {}
            _ => return None,
        }
        i += 1;
    }
}

/// `(?:fws?+comment)*+fws?+`.
fn cfws(s: &[u8], mut i: usize) -> usize {
    loop {
        let after = fws(s, i).unwrap_or(i);
        match comment(s, after) {
            Some(end) => i = end,
            None => return after,
        }
    }
}

/// `"(?:fws?+qtext)*+fws?+"`.
fn quoted_string(s: &[u8], i: usize) -> Option<usize> {
    if s.get(i) != Some(&b'"') {
        return None;
    }
    let mut i = i + 1;
    loop {
        let after = fws(s, i).unwrap_or(i);
        match *s.get(after)? {
            b'"' => return Some(after + 1),
            b if is_control(b) || matches!(b, 0x21 | 0x23..=0x5B | 0x5D..=0x7F) => i = after + 1,
            _ => return None,
        }
    }
}

/// `cfws(?:atext++|quoted-string)cfws`.
fn word(s: &[u8], i: usize) -> Option<usize> {
    let start = cfws(s, i);
    let atom = s[start..].iter().take_while(|&&b| is_atext(b)).count();
    let end = if atom > 0 {
        start + atom
    } else {
        quoted_string(s, start)?
    };
    Some(cfws(s, end))
}

/// `preg_match(self::PHRASE_REGEX, $string)`: one or more words, the whole
/// string.
pub fn is_phrase(s: &[u8]) -> bool {
    let mut end = 0;
    while end < s.len() {
        match word(s, end) {
            Some(next) => end = next,
            None => return false,
        }
    }
    !s.is_empty()
}
