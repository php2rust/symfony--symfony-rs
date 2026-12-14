//! `AbstractHeader::PHRASE_PATTERN` (RFC 2822's `phrase`) as a matcher:
//! the pattern calls itself for nested comments (`(?1)`), which
//! `php-pcre` does not run, so its grammar is matched here, with the same
//! character classes.
//!
//! Upstream: none

/// The positions reachable from a set of positions, without repeats.
type Ends = Vec<usize>;

fn push(ends: &mut Ends, end: usize) {
    if !ends.contains(&end) {
        ends.push(end);
    }
}

fn is_wsp(b: u8) -> bool {
    b == b' ' || b == b'\t'
}

/// `(?:(?:[ \t]*(?:\r\n))?[ \t])`: folding white space.
fn fws(s: &[u8], i: usize) -> Ends {
    let mut ends = Vec::new();
    if s.get(i).copied().is_some_and(is_wsp) {
        push(&mut ends, i + 1);
    }
    let mut j = i;
    while s.get(j).copied().is_some_and(is_wsp) {
        j += 1;
    }
    if s.get(j..j + 2) == Some(b"\r\n") && s.get(j + 2).copied().is_some_and(is_wsp) {
        push(&mut ends, j + 3);
    }
    ends
}

/// `[\x01-\x08\x0B\x0C\x0E-\x19\x7F]`: the controls both `ctext` and
/// `qtext` take.
fn is_no_ws_ctl(b: u8) -> bool {
    matches!(b, 0x01..=0x08 | 0x0B | 0x0C | 0x0E..=0x19 | 0x7F)
}

fn is_ctext(b: u8) -> bool {
    is_no_ws_ctl(b) || matches!(b, 0x21..=0x27 | 0x2A..=0x5B | 0x5D..=0x7E)
}

fn is_qtext(b: u8) -> bool {
    is_no_ws_ctl(b) || matches!(b, 0x21 | 0x23..=0x5B | 0x5D..=0x7E)
}

fn is_atext(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"!#$%&'*+-/=?^_`{}|~".contains(&b)
}

/// The pattern's `quoted-pair`. Upstream writes it as `(?:\\[\x00-...])`
/// in a single-quoted PHP string, where `\\` is one backslash: PCRE gets
/// `\[` (a literal `[`), then the bytes `\x00 - \x08 \x0B \x0C \x0E -
/// \x7F` and `]` one after the other, not a backslash and a class. So a
/// backslash never makes a quoted pair; this 10-byte sequence does
/// (recorded: `"Fab\"ien"` is not a phrase in PHP).
fn quoted_pair(s: &[u8], i: usize) -> Option<usize> {
    const LITERAL: &[u8] = b"[\x00-\x08\x0B\x0C\x0E-\x7F]";
    s.get(i..)
        .is_some_and(|rest| rest.starts_with(LITERAL))
        .then_some(i + LITERAL.len())
}

/// Every position reachable from `start` by repeating `step` (zero or
/// more times).
fn star(start: &[usize], step: impl Fn(usize) -> Ends) -> Ends {
    let mut reach: Ends = start.to_vec();
    let mut k = 0;
    while k < reach.len() {
        for end in step(reach[k]) {
            push(&mut reach, end);
        }
        k += 1;
    }
    reach
}

/// `\((?:FWS|ctext|quoted-pair|comment)*FWS?\)`.
fn comment(s: &[u8], i: usize) -> Ends {
    if s.get(i) != Some(&b'(') {
        return Vec::new();
    }
    let reach = star(&[i + 1], |p| {
        let mut ends = fws(s, p);
        if s.get(p).copied().is_some_and(is_ctext) {
            push(&mut ends, p + 1);
        }
        if let Some(end) = quoted_pair(s, p) {
            push(&mut ends, end);
        }
        for end in comment(s, p) {
            push(&mut ends, end);
        }
        ends
    });
    let mut ends = Vec::new();
    for p in reach {
        for q in std::iter::once(p).chain(fws(s, p)) {
            if s.get(q) == Some(&b')') {
                push(&mut ends, q + 1);
            }
        }
    }
    ends
}

/// `FWS? comment`.
fn fws_comment(s: &[u8], p: usize) -> Ends {
    let mut ends = comment(s, p);
    for q in fws(s, p) {
        for end in comment(s, q) {
            push(&mut ends, end);
        }
    }
    ends
}

/// `CFWS?`: `(?:(?:FWS? comment)*(?:(?:FWS? comment)|FWS))?`.
fn opt_cfws(s: &[u8], i: usize) -> Ends {
    let reach = star(&[i], |p| fws_comment(s, p));
    let mut ends = vec![i];
    for p in reach {
        for end in fws_comment(s, p).into_iter().chain(fws(s, p)) {
            push(&mut ends, end);
        }
    }
    ends
}

/// `atom`: `CFWS? atext+ CFWS?`.
fn atom(s: &[u8], i: usize) -> Ends {
    let mut ends = Vec::new();
    for p in opt_cfws(s, i) {
        let mut q = p;
        while s.get(q).copied().is_some_and(is_atext) {
            q += 1;
            for end in opt_cfws(s, q) {
                push(&mut ends, end);
            }
        }
    }
    ends
}

/// `quoted-string`: `CFWS? " (FWS? (qtext|quoted-pair))* FWS? " CFWS?`.
fn quoted_string(s: &[u8], i: usize) -> Ends {
    let mut ends = Vec::new();
    for p in opt_cfws(s, i) {
        if s.get(p) != Some(&b'"') {
            continue;
        }
        let reach = star(&[p + 1], |q| {
            let mut ends = Vec::new();
            for r in std::iter::once(q).chain(fws(s, q)) {
                if s.get(r).copied().is_some_and(is_qtext) {
                    push(&mut ends, r + 1);
                }
                if let Some(end) = quoted_pair(s, r) {
                    push(&mut ends, end);
                }
            }
            ends
        });
        for q in reach {
            for r in std::iter::once(q).chain(fws(s, q)) {
                if s.get(r) == Some(&b'"') {
                    for end in opt_cfws(s, r + 1) {
                        push(&mut ends, end);
                    }
                }
            }
        }
    }
    ends
}

/// `preg_match('/^'.PHRASE_PATTERN.'$/D', $string)`: one or more words
/// (atoms or quoted strings), the whole string.
pub fn is_phrase(s: &[u8]) -> bool {
    let word = |p: usize| {
        let mut ends = atom(s, p);
        for end in quoted_string(s, p) {
            push(&mut ends, end);
        }
        ends
    };
    let first = word(0);
    star(&first, word).contains(&s.len())
}
