//! The part of PHP's `token_get_all()` that `AttributeFileLoader::
//! findClass()` reads: the tokens of a PHP file, each a single character
//! (a string in PHP's list) or a token with a kind and its text (an
//! array). Inline HTML, open and close tags, whitespace, comments, doc
//! comments, strings (quoted, interpolated, heredoc and nowdoc, each as
//! one token), variables, numbers, names (`T_STRING`,
//! `T_NAME_QUALIFIED`, `T_NAME_FULLY_QUALIFIED`, `T_NAME_RELATIVE`,
//! `T_NS_SEPARATOR`), the keywords (`T_CLASS`, `T_NAMESPACE`, `T_NEW`
//! and the others, case-insensitive; a name after `->` or `?->` is a
//! `T_STRING`), `::`, `->`, `?->` and `#[`. Other operators are given as
//! single characters: `findClass()` only tells `(` and `,` from tokens.
//!
//! Written from PHP's documented tokens and checked against PHP on every
//! file under `upstream/` (`tests/data/find_class.tsv`).
//!
//! Upstream: none

/// A token's kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    InlineHtml,
    OpenTag,
    CloseTag,
    Whitespace,
    Comment,
    DocComment,
    /// A string literal, interpolated or not, or a heredoc.
    Text,
    Variable,
    Number,
    /// `T_STRING`.
    String,
    NameQualified,
    NameFullyQualified,
    NameRelative,
    NsSeparator,
    Class,
    Namespace,
    New,
    /// Another keyword.
    Keyword,
    DoubleColon,
    ObjectOperator,
    Attribute,
}

/// A token: a single character, or a kind with its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Token<'a> {
    Char(u8),
    Named(Kind, &'a [u8]),
}

const KEYWORDS: &[&str] = &[
    "abstract",
    "and",
    "array",
    "as",
    "break",
    "callable",
    "case",
    "catch",
    "clone",
    "const",
    "continue",
    "declare",
    "default",
    "die",
    "do",
    "echo",
    "else",
    "elseif",
    "empty",
    "enddeclare",
    "endfor",
    "endforeach",
    "endif",
    "endswitch",
    "endwhile",
    "eval",
    "exit",
    "extends",
    "final",
    "finally",
    "fn",
    "for",
    "foreach",
    "function",
    "global",
    "goto",
    "if",
    "implements",
    "include",
    "include_once",
    "instanceof",
    "insteadof",
    "interface",
    "isset",
    "list",
    "match",
    "or",
    "print",
    "private",
    "protected",
    "public",
    "readonly",
    "require",
    "require_once",
    "return",
    "static",
    "switch",
    "throw",
    "trait",
    "try",
    "unset",
    "use",
    "var",
    "while",
    "xor",
    "yield",
    "__class__",
    "__dir__",
    "__file__",
    "__function__",
    "__line__",
    "__method__",
    "__namespace__",
    "__trait__",
    "__property__",
];

fn is_label_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_' || c >= 0x80
}

fn is_label(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c >= 0x80
}

fn is_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | b'\r')
}

struct Lexer<'a> {
    src: &'a [u8],
    pos: usize,
    tokens: Vec<Token<'a>>,
    /// After `->` or `?->`: the next name is a `T_STRING`.
    property: bool,
}

impl Lexer<'_> {
    fn at(&self, offset: usize) -> Option<u8> {
        self.src.get(self.pos + offset).copied()
    }

    fn starts_with(&self, text: &[u8]) -> bool {
        self.src[self.pos..].starts_with(text)
    }

    fn starts_with_ci(&self, text: &[u8]) -> bool {
        self.src
            .get(self.pos..self.pos + text.len())
            .is_some_and(|s| s.eq_ignore_ascii_case(text))
    }

    fn push(&mut self, kind: Kind, end: usize) {
        let end = end.min(self.src.len());
        self.tokens
            .push(Token::Named(kind, &self.src[self.pos..end]));
        self.pos = end;
    }

    fn char(&mut self) {
        self.tokens.push(Token::Char(self.src[self.pos]));
        self.pos += 1;
    }

    /// Inline HTML up to an open tag, then the tag.
    fn html(&mut self) {
        let start = self.pos;
        let mut i = self.pos;
        while i < self.src.len() {
            if self.src[i..].starts_with(b"<?") {
                break;
            }
            i += 1;
        }
        if i > start {
            self.tokens
                .push(Token::Named(Kind::InlineHtml, &self.src[start..i]));
        }
        self.pos = i;
        if self.pos >= self.src.len() {
            return;
        }
        // `<?php` followed by whitespace or the end, `<?=`, or `<?`
        // (short_open_tag is on by default).
        let rest = &self.src[self.pos..];
        if rest.len() >= 5 && rest[2..5].eq_ignore_ascii_case(b"php") {
            match rest.get(5) {
                None => return self.push(Kind::OpenTag, self.pos + 5),
                Some(b'\r') if rest.get(6) == Some(&b'\n') => {
                    return self.push(Kind::OpenTag, self.pos + 7);
                }
                Some(&c) if is_space(c) => return self.push(Kind::OpenTag, self.pos + 6),
                _ => {}
            }
        }
        if rest.get(2) == Some(&b'=') {
            return self.push(Kind::OpenTag, self.pos + 3);
        }
        self.push(Kind::OpenTag, self.pos + 2);
    }

    /// From the `?>` at the position: the tag with one newline.
    fn close_tag(&mut self) {
        let mut end = self.pos + 2;
        if self.src.get(end) == Some(&b'\n') {
            end += 1;
        } else if self.src.get(end) == Some(&b'\r') {
            end += 1;
            if self.src.get(end) == Some(&b'\n') {
                end += 1;
            }
        }
        self.push(Kind::CloseTag, end);
    }

    /// A `//` or `#` comment: up to the end of the line or a `?>`.
    fn line_comment(&mut self) {
        let mut i = self.pos;
        while i < self.src.len() {
            match self.src[i] {
                b'\n' => {
                    i += 1;
                    break;
                }
                b'\r' => {
                    i += 1;
                    if self.src.get(i) == Some(&b'\n') {
                        i += 1;
                    }
                    break;
                }
                b'?' if self.src.get(i + 1) == Some(&b'>') => break,
                _ => i += 1,
            }
        }
        self.push(Kind::Comment, i);
    }

    fn block_comment(&mut self) {
        let doc = self.starts_with(b"/**") && self.at(3).is_some_and(is_space);
        let end = self.src[self.pos + 2..]
            .windows(2)
            .position(|w| w == b"*/")
            .map_or(self.src.len(), |p| self.pos + 2 + p + 2);
        self.push(if doc { Kind::DocComment } else { Kind::Comment }, end);
    }

    /// The end of a single-quoted string from its quote.
    fn single_quoted(&self, start: usize) -> usize {
        let mut i = start + 1;
        while i < self.src.len() {
            match self.src[i] {
                b'\\' => i += 2,
                b'\'' => return i + 1,
                _ => i += 1,
            }
        }
        self.src.len()
    }

    /// The end of code inside `{$...}` from after its `{`: up to the
    /// matching `}`.
    fn braced_code(&self, start: usize) -> usize {
        let mut depth = 1usize;
        let mut i = start;
        while i < self.src.len() {
            match self.src[i] {
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return i + 1;
                    }
                }
                b'\'' => {
                    i = self.single_quoted(i);
                    continue;
                }
                b'"' | b'`' => {
                    i = self.interpolated(i, self.src[i]);
                    continue;
                }
                _ => {}
            }
            i += 1;
        }
        self.src.len()
    }

    /// The end of a double-quoted or backtick string from its quote.
    fn interpolated(&self, start: usize, quote: u8) -> usize {
        let mut i = start + 1;
        while i < self.src.len() {
            match self.src[i] {
                b'\\' => i += 2,
                b'{' if self.src.get(i + 1) == Some(&b'$') => i = self.braced_code(i + 1),
                b'$' if self.src.get(i + 1) == Some(&b'{') => i = self.braced_code(i + 2),
                c if c == quote => return i + 1,
                _ => i += 1,
            }
        }
        self.src.len()
    }

    /// A heredoc or nowdoc from its `<<<`, or `None` if it is not one.
    fn heredoc(&self) -> Option<usize> {
        let mut i = self.pos + 3;
        while matches!(self.src.get(i), Some(b' ' | b'\t')) {
            i += 1;
        }
        let quote = match self.src.get(i) {
            Some(&q @ (b'\'' | b'"')) => {
                i += 1;
                Some(q)
            }
            _ => None,
        };
        let label_start = i;
        if !self.src.get(i).copied().is_some_and(is_label_start) {
            return None;
        }
        while self.src.get(i).copied().is_some_and(is_label) {
            i += 1;
        }
        let label = &self.src[label_start..i];
        if let Some(q) = quote {
            if self.src.get(i) != Some(&q) {
                return None;
            }
            i += 1;
        }
        match self.src.get(i) {
            Some(b'\n') => i += 1,
            Some(b'\r') => {
                i += 1;
                if self.src.get(i) == Some(&b'\n') {
                    i += 1;
                }
            }
            _ => return None,
        }
        // The closing label: at the start of a line after optional
        // indentation, not followed by a label character.
        let mut line = i;
        loop {
            let mut j = line;
            while matches!(self.src.get(j), Some(b' ' | b'\t')) {
                j += 1;
            }
            if self.src[j..].starts_with(label)
                && !self.src.get(j + label.len()).copied().is_some_and(is_label)
            {
                return Some(j + label.len());
            }
            match self.src[line..].iter().position(|&c| c == b'\n') {
                Some(p) => line += p + 1,
                None => return Some(self.src.len()),
            }
        }
    }

    fn number(&mut self) {
        let mut i = self.pos;
        let hex = self.starts_with_ci(b"0x");
        let binary_or_octal = self.starts_with_ci(b"0b") || self.starts_with_ci(b"0o");
        if hex || binary_or_octal {
            i += 2;
            while self
                .src
                .get(i)
                .is_some_and(|c| c.is_ascii_hexdigit() || *c == b'_')
            {
                i += 1;
            }
            return self.push(Kind::Number, i);
        }
        while self
            .src
            .get(i)
            .is_some_and(|c| c.is_ascii_digit() || *c == b'_' || *c == b'.')
        {
            i += 1;
        }
        if matches!(self.src.get(i), Some(b'e' | b'E')) {
            let mut j = i + 1;
            if matches!(self.src.get(j), Some(b'+' | b'-')) {
                j += 1;
            }
            if self.src.get(j).is_some_and(u8::is_ascii_digit) {
                i = j;
                while self.src.get(i).is_some_and(u8::is_ascii_digit) {
                    i += 1;
                }
            }
        }
        self.push(Kind::Number, i);
    }

    /// A name (with namespace separators) or a keyword.
    fn name(&mut self) {
        let start = self.pos;
        let mut i = self.pos;
        let leading = self.src[i] == b'\\';
        if leading {
            i += 1;
        }
        let mut segments = 0;
        loop {
            if !self.src.get(i).copied().is_some_and(is_label_start) {
                break;
            }
            while self.src.get(i).copied().is_some_and(is_label) {
                i += 1;
            }
            segments += 1;
            if self.src.get(i) == Some(&b'\\')
                && self.src.get(i + 1).copied().is_some_and(is_label_start)
            {
                i += 1;
                continue;
            }
            break;
        }
        let text = &self.src[start..i];
        let property = std::mem::take(&mut self.property);
        if leading {
            return self.push(Kind::NameFullyQualified, i);
        }
        if segments > 1 {
            let first = text.split(|&c| c == b'\\').next().unwrap_or_default();
            let kind = if first.eq_ignore_ascii_case(b"namespace") {
                Kind::NameRelative
            } else {
                Kind::NameQualified
            };
            return self.push(kind, i);
        }
        if property {
            return self.push(Kind::String, i);
        }
        let lower = text.to_ascii_lowercase();
        let kind = match lower.as_slice() {
            b"class" => Kind::Class,
            b"namespace" => Kind::Namespace,
            b"new" => Kind::New,
            b"__halt_compiler" => {
                self.push(Kind::Keyword, i);
                // The rest of the file is data.
                if self.pos < self.src.len() {
                    let end = self.src.len();
                    self.push(Kind::InlineHtml, end);
                }
                return;
            }
            word if KEYWORDS.iter().any(|k| k.as_bytes() == word) => Kind::Keyword,
            _ => Kind::String,
        };
        self.push(kind, i);
    }

    /// One token in PHP code; `false` at a close tag.
    fn script(&mut self) -> bool {
        let c = self.src[self.pos];
        match c {
            c if is_space(c) => {
                let mut i = self.pos;
                while self.src.get(i).copied().is_some_and(is_space) {
                    i += 1;
                }
                self.push(Kind::Whitespace, i);
                return true;
            }
            b'?' if self.at(1) == Some(b'>') => {
                self.close_tag();
                return false;
            }
            b'#' if self.at(1) == Some(b'[') => self.push(Kind::Attribute, self.pos + 2),
            b'#' => self.line_comment(),
            b'/' if self.at(1) == Some(b'/') => self.line_comment(),
            b'/' if self.at(1) == Some(b'*') => self.block_comment(),
            b'\'' => {
                let end = self.single_quoted(self.pos);
                self.push(Kind::Text, end);
            }
            b'"' | b'`' => {
                let end = self.interpolated(self.pos, c);
                self.push(Kind::Text, end);
            }
            b'<' if self.starts_with(b"<<<") => match self.heredoc() {
                Some(end) => self.push(Kind::Text, end),
                None => self.char(),
            },
            b'$' if self.at(1).is_some_and(is_label_start) => {
                let mut i = self.pos + 1;
                while self.src.get(i).copied().is_some_and(is_label) {
                    i += 1;
                }
                self.push(Kind::Variable, i);
            }
            b'0'..=b'9' => self.number(),
            b'.' if self.at(1).is_some_and(|c| c.is_ascii_digit()) => self.number(),
            b':' if self.at(1) == Some(b':') => self.push(Kind::DoubleColon, self.pos + 2),
            b'-' if self.at(1) == Some(b'>') => {
                self.push(Kind::ObjectOperator, self.pos + 2);
                self.property = true;
                return true;
            }
            b'?' if self.starts_with(b"?->") => {
                self.push(Kind::ObjectOperator, self.pos + 3);
                self.property = true;
                return true;
            }
            b'\\' if self.at(1).is_some_and(is_label_start) => {
                self.name();
                return true;
            }
            b'\\' => self.push(Kind::NsSeparator, self.pos + 1),
            c if is_label_start(c) => {
                self.name();
                return true;
            }
            _ => self.char(),
        }
        self.property = false;
        true
    }
}

/// `token_get_all($source)`.
pub(crate) fn token_get_all(src: &[u8]) -> Vec<Token<'_>> {
    let mut lexer = Lexer {
        src,
        pos: 0,
        tokens: Vec::new(),
        property: false,
    };
    while lexer.pos < src.len() {
        lexer.html();
        while lexer.pos < src.len() {
            if !lexer.script() {
                break;
            }
        }
    }
    lexer.tokens
}
