//! `highlight_string($code, true)`, which `CodeExtension::fileExcerpt()`
//! calls on PHP files. Written from PHP's documented output (PHP 8.3 and
//! later: `<pre><code style="color: #000000">`, line breaks kept as
//! `"\n"`) and its answers on the upstream fixtures:
//!
//! - each token gets the colour of its kind: inline HTML `#000000` (no
//!   `<span>`), comments `#FF8000`, strings `#DD0000`, open and close
//!   tags, variables, numbers and names `#0000BB`, keywords and other
//!   symbols `#007700`; whitespace keeps the current colour;
//! - a run of tokens of one colour is one `<span style="color: ...">`;
//! - the text is escaped with `&`, `<` and `>` as references.
//!
//! The tokens are symfony-routing's `token_get_all()`. A double-quoted
//! string or heredoc is split at its simple `$variable`s, which PHP
//! colours as variables; complex interpolation (`{$...}`, `->`, `[...]`
//! after a variable) stays in the string's colour.
//!
//! Upstream: none

use symfony_routing::php_tokens::{Kind, Token, token_get_all};

const HTML: &str = "#000000";
const COMMENT: &str = "#FF8000";
const DEFAULT: &str = "#0000BB";
const STRING: &str = "#DD0000";
const KEYWORD: &str = "#007700";

/// `highlight_string($code, true)`.
pub fn highlight_string(code: &[u8]) -> Vec<u8> {
    let mut out = Highlighter {
        out: b"<pre><code style=\"color: #000000\">".to_vec(),
        current: HTML,
    };
    for token in token_get_all(code) {
        match token {
            Token::Char(c) => {
                let colour = if c == b'"' { STRING } else { KEYWORD };
                out.write(Some(colour), &[c]);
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
    out.out.extend_from_slice(b"</code></pre>");
    out.out
}

struct Highlighter {
    out: Vec<u8>,
    current: &'static str,
}

impl Highlighter {
    /// Writes `text` in `colour` (`None`: whitespace, in the current one).
    fn write(&mut self, colour: Option<&'static str>, text: &[u8]) {
        if let Some(colour) = colour
            && colour != self.current
        {
            if self.current != HTML {
                self.out.extend_from_slice(b"</span>");
            }
            if colour != HTML {
                self.out.extend_from_slice(b"<span style=\"color: ");
                self.out.extend_from_slice(colour.as_bytes());
                self.out.extend_from_slice(b"\">");
            }
            self.current = colour;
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
