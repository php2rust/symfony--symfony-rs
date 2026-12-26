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
//! - the text is escaped with `&`, `<` and `>` as references.
//!
//! The tokens are symfony-routing's `token_get_all()`. A double-quoted
//! string or heredoc is split at its simple `$variable`s, which PHP
//! colors as variables; complex interpolation (`{$...}`, `->`, `[...]`
//! after a variable) stays in the string's color.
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
    for token in token_get_all(code) {
        match token {
            Token::Char(c) => {
                let color = if c == b'"' { STRING } else { KEYWORD };
                out.write(Some(color), &[c]);
            }
            Token::Named(kind, text) => match kind {
                Kind::InlineHtml => out.write(Some(HTML), text),
                Kind::Whitespace => out.write(None, text),
                Kind::Comment | Kind::DocComment => out.write(Some(COMMENT), text),
                Kind::Text => out.string(text),
                Kind::OpenTag
                | Kind::CloseTag
                | Kind::Variable
                | Kind::Number
                | Kind::String
                | Kind::NameQualified
                | Kind::NameFullyQualified
                | Kind::NameRelative => out.write(Some(DEFAULT), text),
                Kind::NsSeparator
                | Kind::Class
                | Kind::Namespace
                | Kind::New
                | Kind::Keyword
                | Kind::DoubleColon
                | Kind::ObjectOperator
                | Kind::Attribute => out.write(Some(KEYWORD), text),
            },
        }
    }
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
                b => self.out.push(b),
            }
        }
    }

    /// A string literal: a single-quoted one, a nowdoc or a string
    /// without variables is one token; an interpolated one is split at
    /// its `$variable`s.
    fn string(&mut self, text: &[u8]) {
        let interpolated = text.first() == Some(&b'"')
            || (text.starts_with(b"<<<") && !text[3..].trim_ascii_start().starts_with(b"'"));
        if !interpolated {
            self.write(Some(STRING), text);
            return;
        }
        let mut start = 0;
        let mut i = 0;
        while i < text.len() {
            match text[i] {
                b'\\' => i += 2,
                b'$' if text
                    .get(i + 1)
                    .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_' || *c >= 0x80) =>
                {
                    if start < i {
                        self.write(Some(STRING), &text[start..i]);
                    }
                    let end = text[i + 1..]
                        .iter()
                        .position(|c| !(c.is_ascii_alphanumeric() || *c == b'_' || *c >= 0x80))
                        .map_or(text.len(), |p| i + 1 + p);
                    self.write(Some(DEFAULT), &text[i..end]);
                    start = end;
                    i = end;
                }
                _ => i += 1,
            }
        }
        if start < text.len() {
            self.write(Some(STRING), &text[start.min(text.len())..]);
        }
    }
}
