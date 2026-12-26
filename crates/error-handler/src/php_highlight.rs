//! `highlight_string($code, true)`, which `HtmlErrorRenderer` and the
//! profiler's `CodeExtension` call on PHP files. Written from PHP's documented output (PHP 8.3 and
//! later: `<pre><code style="color: #000000">`, line breaks kept as
//! `"\n"`) and its answers on the upstream fixtures:
//!
//! - each token gets the color of its kind: inline HTML `#000000` (no
//!   `<span>`), comments `#FF8000`, strings `#DD0000`, open and close
//!   tags, variables, numbers and names `#0000BB`, keywords and other
//!   symbols `#007700`; whitespace keeps the current color;
//! - a run of tokens of one color is one `<span style="color: ...">`;
//! - the text is escaped with `&`, `<` and `>` as references, and a tab is
//!   four spaces.
//!
//! The tokens are symfony-routing's `token_get_all()`, which gives a string
//! as one token. An interpolated string is split here as PHP splits it, at
//! its variables (`$name`, `$name[0]`, `$name->property`) and its
//! expressions (`{$...}`, `${...}`), and a heredoc or nowdoc at its opening
//! and closing marks, which have the color of keywords.
//!
//! Upstream: none

use symfony_routing::php_tokens::{Kind, Token, token_get_all};

const HTML: &str = "#000000";
const COMMENT: &str = "#FF8000";
const DEFAULT: &str = "#0000BB";
const STRING: &str = "#DD0000";
const KEYWORD: &str = "#007700";

/// `$color`'s name in the error page's `trace-code-` classes.
fn class_of(color: &str) -> &'static str {
    match color {
        COMMENT => "comment",
        DEFAULT => "default",
        STRING => "string",
        KEYWORD => "keyword",
        _ => "html",
    }
}

/// The highlighted lines of a file: `highlight_string()` without its
/// `<pre>` and `<code>` tags, with a class in place of each color, and a
/// `<span>` of many lines split into one for each line.
pub fn highlight_lines(code: &[u8]) -> Vec<Vec<u8>> {
    let code = highlight(code, |color| {
        format!("class=\"trace-code-{}\"", class_of(color))
    });
    let mut lines = vec![Vec::new()];
    // The `<span ...>` that is open at this position.
    let mut open: Option<&[u8]> = None;
    let mut i = 0;
    while i < code.len() {
        let rest = &code[i..];
        let last = lines.len() - 1;
        if rest[0] == b'\n' {
            if open.is_some() {
                lines[last].extend_from_slice(b"</span>");
            }
            lines.push(open.map_or_else(Vec::new, <[u8]>::to_vec));
            i += 1;
        } else if rest[0] == b'<' {
            let end = rest
                .iter()
                .position(|&b| b == b'>')
                .map_or(rest.len(), |at| at + 1);
            open = rest.starts_with(b"<span").then_some(&rest[..end]);
            lines[last].extend_from_slice(&rest[..end]);
            i += end;
        } else {
            lines[last].push(rest[0]);
            i += 1;
        }
    }
    lines
}

/// `highlight_string($code, true)`.
pub fn highlight_string(code: &[u8]) -> Vec<u8> {
    let mut out = b"<pre><code style=\"color: #000000\">".to_vec();
    out.extend(highlight(code, |color| format!("style=\"color: {color}\"")));
    out.extend_from_slice(b"</code></pre>");
    out
}

/// The code with a `<span>` for each run of a color, with the attribute
/// that `attribute` gives for it.
fn highlight(code: &[u8], attribute: impl Fn(&str) -> String) -> Vec<u8> {
    let mut out = Highlighter {
        out: Vec::new(),
        current: HTML,
        attribute,
    };
    out.tokens(&token_get_all(code));
    if out.current != HTML {
        out.out.extend_from_slice(b"</span>");
    }
    out.out
}

struct Highlighter<F> {
    out: Vec<u8>,
    current: &'static str,
    attribute: F,
}

impl<F: Fn(&str) -> String> Highlighter<F> {
    /// Writes `text` in `color` (`None`: whitespace, in the current one).
    fn write(&mut self, color: Option<&'static str>, text: &[u8]) {
        if let Some(color) = color
            && color != self.current
        {
            if self.current != HTML {
                self.out.extend_from_slice(b"</span>");
            }
            if color != HTML {
                self.out.extend_from_slice(b"<span ");
                self.out
                    .extend_from_slice((self.attribute)(color).as_bytes());
                self.out.push(b'>');
            }
            self.current = color;
        }
        for &b in text {
            match b {
                b'&' => self.out.extend_from_slice(b"&amp;"),
                b'<' => self.out.extend_from_slice(b"&lt;"),
                b'>' => self.out.extend_from_slice(b"&gt;"),
                b'\t' => self.out.extend_from_slice(b"    "),
                b => self.out.push(b),
            }
        }
    }

    fn tokens(&mut self, tokens: &[Token<'_>]) {
        for token in tokens {
            match *token {
                Token::Char(c) => {
                    let color = if c == b'"' { STRING } else { KEYWORD };
                    self.write(Some(color), &[c]);
                }
                Token::Named(kind, text) => match kind {
                    Kind::InlineHtml => self.write(Some(HTML), text),
                    Kind::Whitespace => self.write(None, text),
                    Kind::Comment | Kind::DocComment => self.write(Some(COMMENT), text),
                    Kind::Text => self.string(text),
                    Kind::OpenTag
                    | Kind::CloseTag
                    | Kind::Variable
                    | Kind::Number
                    | Kind::String
                    | Kind::NameQualified
                    | Kind::NameFullyQualified
                    | Kind::NameRelative => self.write(Some(DEFAULT), text),
                    Kind::NsSeparator
                    | Kind::Class
                    | Kind::Namespace
                    | Kind::New
                    | Kind::Keyword
                    | Kind::DoubleColon
                    | Kind::ObjectOperator
                    | Kind::Attribute => self.write(Some(KEYWORD), text),
                },
            }
        }
    }

    /// A string literal: a single-quoted one is one token, and a
    /// double-quoted one is split at what it interpolates.
    fn string(&mut self, text: &[u8]) {
        if text.first() == Some(&b'"') {
            self.interpolated(text);
        } else if text.starts_with(b"<<<") {
            self.heredoc(text);
        } else {
            self.write(Some(STRING), text);
        }
    }

    /// `<<<LABEL`, `<<<"LABEL"` or `<<<'LABEL'` with its line break, the
    /// text, and the label again with its indentation.
    fn heredoc(&mut self, text: &[u8]) {
        let start = text
            .iter()
            .position(|&b| b == b'\n')
            .map_or(text.len(), |at| at + 1);
        let end = text
            .iter()
            .rposition(|&b| b == b'\n')
            .map_or(text.len(), |at| at + 1);
        self.write(Some(KEYWORD), &text[..start]);
        if text[3..].trim_ascii_start().starts_with(b"'") {
            if start < end {
                self.write(Some(STRING), &text[start..end]);
            }
        } else {
            self.interpolated(&text[start..end.max(start)]);
        }
        if end > start || text.len() > start {
            self.write(Some(KEYWORD), &text[end.max(start)..]);
        }
    }

    fn interpolated(&mut self, text: &[u8]) {
        let mut start = 0;
        let mut i = 0;
        while i < text.len() {
            let next = text.get(i + 1).copied().unwrap_or_default();
            let end = match text[i] {
                b'\\' => {
                    i += 2;
                    continue;
                }
                b'$' if is_name_start(next) => variable_end(text, i),
                b'$' if next == b'{' => expression_end(text, i + 1),
                b'{' if next == b'$' => expression_end(text, i),
                _ => {
                    i += 1;
                    continue;
                }
            };
            if start < i {
                self.write(Some(STRING), &text[start..i]);
            }
            // `${` is one token, which token_get_all() does not know.
            let code = if text[i] == b'$' && next == b'{' {
                self.write(Some(KEYWORD), b"${");
                &text[i + 2..end]
            } else {
                &text[i..end]
            };
            let code = [b"<?php ", code].concat();
            self.tokens(token_get_all(&code).get(1..).unwrap_or_default());
            start = end;
            i = end;
        }
        if start < text.len() {
            self.write(Some(STRING), &text[start..]);
        }
    }
}

const fn is_name_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_' || b >= 0x80
}

/// The end of the name at `start`.
fn name_end(text: &[u8], start: usize) -> usize {
    text[start..]
        .iter()
        .position(|&b| !(is_name_start(b) || b.is_ascii_digit()))
        .map_or(text.len(), |at| start + at)
}

/// The end of the variable at `start`, with one `[offset]`, `->property`
/// or `?->property`.
fn variable_end(text: &[u8], start: usize) -> usize {
    let end = name_end(text, start + 1);
    let rest = &text[end..];
    if rest.first() == Some(&b'[') {
        return rest
            .iter()
            .position(|&b| b == b']')
            .map_or(end, |at| end + at + 1);
    }
    for operator in [&b"->"[..], b"?->"] {
        if rest.starts_with(operator)
            && rest.get(operator.len()).copied().is_some_and(is_name_start)
        {
            return name_end(text, end + operator.len());
        }
    }
    end
}

/// The end of the expression whose `{` is at `start`: after its `}`.
fn expression_end(text: &[u8], start: usize) -> usize {
    let mut depth = 0_usize;
    let mut quote = None;
    let mut i = start;
    while i < text.len() {
        match (text[i], quote) {
            (b'\\', Some(_)) => i += 1,
            (b, Some(open)) if b == open => quote = None,
            (b @ (b'"' | b'\''), None) => quote = Some(b),
            (b'{', None) => depth += 1,
            (b'}', None) => {
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    text.len()
}
