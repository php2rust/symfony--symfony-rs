//! Port of Symfony\Component\AssetMapper\Compiler\Parser\JavaScriptImportScanner.php:
//! finds the modules that some JavaScript code imports.
//!
//! The code is not parsed. The scanner only skips the comments, strings,
//! template literals and regular expressions, so that it never reads their
//! content as import statements.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Compiler/Parser/JavaScriptImportScanner.php

use std::borrow::Cow;

const SPACES: &[u8] = b" \t\n\r\x0B\x0C";
const DELIMITERS: &[u8] = b" \t\n\r\x0B\x0C!\"#%&'()*+,-./:;<=>?@[\\]^`{|}~";
const PAREN_KEYWORDS: [&[u8]; 4] = [b"if", b"for", b"while", b"with"];
const EXPRESSION_KEYWORDS: [&[u8]; 14] = [
    b"await",
    b"case",
    b"default",
    b"delete",
    b"do",
    b"else",
    b"in",
    b"instanceof",
    b"new",
    b"return",
    b"throw",
    b"typeof",
    b"void",
    b"yield",
];
const UNICODE_SPACES: &str = "\u{A0}\u{1680}\u{2000}\u{2001}\u{2002}\u{2003}\u{2004}\u{2005}\u{2006}\u{2007}\u{2008}\u{2009}\u{200A}\u{2028}\u{2029}\u{202F}\u{205F}\u{3000}\u{FEFF}";

/// A module specifier found by [`JavaScriptImportScanner::scan`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModuleSpecifier<'a> {
    /// The offset of the text in the code.
    pub offset: usize,
    /// The text between the quotes.
    pub text: &'a [u8],
    /// `import(...)`, not a statement.
    pub is_dynamic: bool,
}

/// `final class JavaScriptImportScanner`.
#[derive(Clone, Copy, Debug)]
pub struct JavaScriptImportScanner;

/// The offsets of the quotes of a specifier.
#[derive(Clone, Copy)]
struct Quotes {
    open: usize,
    close: usize,
    is_dynamic: bool,
}

impl JavaScriptImportScanner {
    /// `scan($code)`: the module specifiers, in the code's order.
    pub fn scan(source: &[u8]) -> Vec<ModuleSpecifier<'_>> {
        let mut imports = Vec::new();
        let mut keywords = source
            .windows(6)
            .enumerate()
            .filter(|(_, word)| matches!(*word, b"import" | b"export"))
            .map(|(offset, _)| offset);
        let Some(mut next) = keywords.next() else {
            return imports;
        };

        let code = with_plain_spaces(source);
        let code = Code(&code);
        let mut parens = Vec::new();
        let mut braces = Vec::new();
        let mut is_keyword_paren = false;
        let mut division = None;

        // `last.start` is where the code that follows the last token begins,
        // `last.end` is the offset of the last byte of that token
        let mut i = if source.starts_with(b"#!") {
            code.find(0, b"\n\r")
        } else {
            0
        };
        let mut last = LastToken {
            start: i,
            end: None,
        };

        loop {
            while next < i {
                match keywords.next() {
                    Some(keyword) => next = keyword,
                    None => return imports,
                }
            }

            let mut p = code.find(i, b"'\"`/(){}").min(next);

            if p == next {
                i = p + 6;

                let before = p.checked_sub(1).and_then(|before| code.at(before));
                if before.is_some_and(|c| c == b'#' || is_word(c))
                    || code.at(i).is_some_and(is_word)
                {
                    continue;
                }

                if !code.is_member_access(code.last_token(p, last))
                    && let Some(found) = code.find_specifier(&mut i, source[p] == b'e')
                {
                    imports.push(ModuleSpecifier {
                        offset: found.open + 1,
                        text: &source[found.open + 1..found.close],
                        is_dynamic: found.is_dynamic,
                    });
                }

                last = LastToken {
                    start: i,
                    end: Some(i - 1),
                };
                continue;
            }

            match code.0[p] {
                b'(' => {
                    let word = code.word_ending_at(code.last_token(p, last));
                    parens.push(PAREN_KEYWORDS.contains(&word));
                }
                b')' => is_keyword_paren = parens.pop().unwrap_or(false),
                b'{' => braces.push(false),
                // a substitution ends, its template literal continues
                c @ (b'}' | b'`') => {
                    if c == b'`' || braces.pop().unwrap_or(false) {
                        let (end, is_substitution) = code.skip_template(p + 1);
                        p = end;
                        if is_substitution {
                            braces.push(true);
                        }
                    }
                }
                b'/' => {
                    let q = code.last_token(p, last);

                    let after = code.skip_spaces(p);
                    if p < after {
                        i = after;
                        last = LastToken { start: i, end: q };
                        continue;
                    }

                    let regex = code
                        .is_regex_allowed_after(q, division, is_keyword_paren)
                        .then(|| code.skip_regex(p))
                        .flatten();
                    match regex {
                        Some(end) => p = end,
                        None => division = Some(p),
                    }
                }
                _ => p = code.skip_string(p).0,
            }

            i = p + 1;
            last = LastToken {
                start: i,
                end: Some(p),
            };
        }
    }
}

/// The code with its Unicode spaces as plain ones; spaces of the same
/// length preserve the offsets.
fn with_plain_spaces(source: &[u8]) -> Cow<'_, [u8]> {
    let mut code = Cow::Borrowed(source);
    for space in UNICODE_SPACES.chars() {
        let mut buffer = [0; 4];
        let bytes = space.encode_utf8(&mut buffer).as_bytes();
        let mut from = 0;
        while let Some(at) = source[from..]
            .windows(bytes.len())
            .position(|window| window == bytes)
        {
            let end = from + at + bytes.len();
            code.to_mut()[from + at..end].fill(b' ');
            from = end;
        }
    }
    code
}

fn is_word(c: u8) -> bool {
    !DELIMITERS.contains(&c)
}

/// The last token that is not in the code from `start` on.
#[derive(Clone, Copy)]
struct LastToken {
    start: usize,
    end: Option<usize>,
}

/// The code, with the scanner's private methods. An offset that may be
/// before the code is an `Option`.
struct Code<'a>(&'a [u8]);

impl<'a> Code<'a> {
    fn at(&self, offset: usize) -> Option<u8> {
        self.0.get(offset).copied()
    }

    /// The offset of the first of `bytes` from `offset` on, or the end.
    fn find(&self, offset: usize, bytes: &[u8]) -> usize {
        let rest = self.0.get(offset..).unwrap_or_default();
        rest.iter()
            .position(|c| bytes.contains(c))
            .map_or(self.0.len(), |i| offset + i)
    }

    /// `findSpecifier($code, $i, $isExport)`: looks for the module
    /// specifier of the statement that starts with an "import" or "export"
    /// keyword. `i` is the offset that follows the keyword, moved after the
    /// part of the statement that is read.
    fn find_specifier(&self, i: &mut usize, is_export: bool) -> Option<Quotes> {
        let mut j = self.skip_spaces(*i);
        let mut c = self.at(j);

        if is_export {
            if !matches!(c, Some(b'*' | b'{')) {
                return None;
            }
        } else if c == Some(b'(') {
            let open = self.skip_spaces(j + 1);
            let close = self.find_plain_string_end(open)?;
            let after = self.at(self.skip_spaces(close + 1));
            return matches!(after, Some(b')' | b',')).then_some(Quotes {
                open,
                close,
                is_dynamic: true,
            });
        }

        let mut last: &[u8] = b"";
        loop {
            let token = j;
            match c? {
                b'"' | b'\'' if last != b"as" => {
                    if last != b"from" && !last.is_empty() {
                        return None;
                    }
                    return self.find_plain_string_end(j).map(|close| Quotes {
                        open: j,
                        close,
                        is_dynamic: false,
                    });
                }
                b'"' | b'\'' => {
                    let (end, is_closed) = self.skip_string(j);
                    if !is_closed {
                        return None;
                    }
                    j = end;
                    last = b"\"";
                }
                b'{' => {
                    j = self.skip_named_bindings(j)?;
                    last = b"{";
                }
                b'*' | b',' => last = &self.0[token..=token],
                _ => {
                    j = self.word_end(j)?;
                    last = &self.0[token..=j];
                }
            }

            *i = j + 1;
            j = self.skip_spaces(*i);
            c = self.at(j);
        }
    }

    /// The offset of the last byte of the word that starts at `offset`;
    /// `None` when there is no word.
    fn word_end(&self, offset: usize) -> Option<usize> {
        let end = self.find(offset, DELIMITERS);
        (end > offset).then(|| end - 1)
    }

    /// `findLastToken($code, $offset, $start, $prev)`: the offset of the
    /// last byte that is not a space in the code that precedes `offset`.
    fn last_token(&self, offset: usize, last: LastToken) -> Option<usize> {
        (last.start..offset)
            .rev()
            .find(|&i| !SPACES.contains(&self.0[i]))
            .or(last.end)
    }

    /// `isMemberAccess($code, $offset)`.
    fn is_member_access(&self, offset: Option<usize>) -> bool {
        offset.is_some_and(|i| self.0[i] == b'.' && (i == 0 || self.0[i - 1] != b'.'))
    }

    /// `getWordEndingAt($code, $end)`: the name or the keyword that ends at
    /// the given offset, unless it is the name of a property.
    fn word_ending_at(&self, end: Option<usize>) -> &'a [u8] {
        let Some(end) = end else {
            return b"";
        };
        let before = self.0[..=end].iter().rposition(|&c| !is_word(c));
        if self.is_member_access(before) {
            return b"";
        }
        &self.0[before.map_or(0, |i| i + 1)..=end]
    }

    /// `isRegexAllowedAfter($code, $offset, $division, $isKeywordParen)`:
    /// whether a slash that follows the token ending at the given offset
    /// can start a regular expression.
    fn is_regex_allowed_after(
        &self,
        offset: Option<usize>,
        division: Option<usize>,
        is_keyword_paren: bool,
    ) -> bool {
        let Some(at) = offset else {
            return true;
        };
        let before = at.checked_sub(1).map(|before| self.0[before]);
        match self.0[at] {
            b')' => is_keyword_paren,
            b']' | b'"' | b'\'' | b'`' => false,
            b'/' => offset == division,
            b'.' => before == Some(b'.'),
            c @ (b'+' | b'-') => before != Some(c),
            c => !is_word(c) || EXPRESSION_KEYWORDS.contains(&self.word_ending_at(offset)),
        }
    }

    /// `skipSpaces($code, $i)`: skips spaces and comments.
    fn skip_spaces(&self, mut i: usize) -> usize {
        loop {
            while self.at(i).is_some_and(|c| SPACES.contains(&c)) {
                i += 1;
            }

            match self.0.get(i..i + 2) {
                Some(b"//") => i = self.find(i + 2, b"\n\r"),
                Some(b"/*") => {
                    let comment = &self.0[i + 2..];
                    match comment.windows(2).position(|end| end == b"*/") {
                        Some(end) => i += 2 + end + 2,
                        None => return self.0.len(),
                    }
                }
                _ => return i,
            }
        }
    }

    /// `skipString($code, $i, $isClosed)`: the offset of the last byte of
    /// the string that starts at the given offset, and whether it is closed.
    fn skip_string(&self, start: usize) -> (usize, bool) {
        let quote = self.0[start];
        let mut i = start + 1;

        while i < self.0.len() {
            i = self.find(i, &[quote, b'\\', b'\n', b'\r']);

            match self.at(i) {
                Some(c) if c == quote => return (i, true),
                Some(b'\\') => {
                    let is_line_break = self.0[i + 1..].starts_with(b"\r\n");
                    i += if is_line_break { 3 } else { 2 };
                }
                _ => return (i - 1, false),
            }
        }

        (self.0.len() - 1, false)
    }

    /// `skipTemplate($code, $i, $isSubstitution)`: the offset of the
    /// backtick that closes a template literal, or of the brace that opens
    /// its next substitution, and whether it is a substitution.
    fn skip_template(&self, mut i: usize) -> (usize, bool) {
        while i < self.0.len() {
            i = self.find(i, b"`\\$");

            match self.at(i) {
                Some(b'`') => return (i, false),
                Some(b'$') if self.at(i + 1) == Some(b'{') => return (i + 1, true),
                Some(b'\\') => i += 2,
                _ => i += 1,
            }
        }

        (self.0.len(), false)
    }

    /// `skipRegex($code, $i)`: the offset of the last byte of the regular
    /// expression that starts at the given offset.
    fn skip_regex(&self, start: usize) -> Option<usize> {
        let mut is_class = false;
        let mut i = start + 1;

        loop {
            i = self.find(i, if is_class { b"]\\\n\r" } else { b"/[\\\n\r" });

            match self.at(i)? {
                b'/' => return Some(self.find(i + 1, DELIMITERS) - 1),
                b'[' | b']' => is_class = !is_class,
                b'\\' => {
                    i += 1;
                    if matches!(self.at(i)?, b'\n' | b'\r') {
                        return None;
                    }
                }
                _ => return None,
            }
            i += 1;
        }
    }

    /// `skipNamedBindings($code, $i)`: the offset of the brace that closes
    /// the list of names that starts at the given offset; `None` when the
    /// list is invalid.
    fn skip_named_bindings(&self, start: usize) -> Option<usize> {
        let mut i = self.skip_spaces(start + 1);

        loop {
            match self.at(i)? {
                b'}' => return Some(i),
                b'"' | b'\'' => {
                    let (end, is_closed) = self.skip_string(i);
                    if !is_closed {
                        return None;
                    }
                    i = end;
                }
                b',' => {}
                _ => i = self.word_end(i)?,
            }

            i = self.skip_spaces(i + 1);
        }
    }

    /// `findPlainStringEnd($code, $i)`: the offset of the quote that closes
    /// the string that starts at the given offset; `None` when there is no
    /// plain string.
    fn find_plain_string_end(&self, i: usize) -> Option<usize> {
        let (end, is_closed) = match self.at(i)? {
            b'`' => {
                let (end, is_substitution) = self.skip_template(i + 1);
                (end, !is_substitution && end < self.0.len())
            }
            b'"' | b'\'' => self.skip_string(i),
            _ => return None,
        };

        is_closed.then_some(end)
    }
}
