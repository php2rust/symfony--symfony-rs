//! Port of Symfony\Component\Tui\Widget\Markdown\DarkTerminalTheme.php:
//! the dark terminal theme for syntax highlighting.
//!
//! Upstream implements tempest/highlight's `TerminalTheme` for its token
//! types (`TokenTypeEnum`); the port defines both here, for
//! [`super::SyntaxHighlighter`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/tui Widget/Markdown/DarkTerminalTheme.php

/// tempest/highlight's `TokenTypeEnum`: what a highlighted token is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenType {
    /// `keyword`.
    Keyword,
    /// `operator`.
    Operator,
    /// `type`.
    Type,
    /// `value`: strings and numbers.
    Value,
    /// `variable`.
    Variable,
    /// `property`.
    Property,
    /// `attribute`.
    Attribute,
    /// `generic`: functions.
    Generic,
    /// `number`.
    Number,
    /// `literal`.
    Literal,
    /// `comment`.
    Comment,
    /// `injection`.
    Injection,
    /// `hidden`.
    Hidden,
}

/// tempest/highlight's `TerminalTheme`: the sequences around a token, and
/// the last pass over the highlighted text.
pub trait TerminalTheme {
    /// `before($tokenType)`: what opens a token.
    fn before(&self, token_type: TokenType) -> Vec<u8>;

    /// `after($tokenType)`: what closes a token.
    fn after(&self, token_type: TokenType) -> Vec<u8>;

    /// `escape($content)`: the highlighted text as it is shown.
    fn escape(&self, content: &[u8]) -> Vec<u8>;
}

/// `DarkTerminalTheme`.
#[derive(Debug, Clone, Copy, Default)]
pub struct DarkTerminalTheme;

impl TerminalTheme for DarkTerminalTheme {
    fn before(&self, token_type: TokenType) -> Vec<u8> {
        let rgb: [u8; 3] = match token_type {
            TokenType::Keyword => [255, 122, 178], // #ff7ab2
            TokenType::Type => [172, 242, 228],    // #acf2e4
            TokenType::Property | TokenType::Variable => [120, 199, 255], // #78c7ff (variable)
            TokenType::Generic => [78, 176, 255],  // #4eb0ff (function)
            TokenType::Comment => [106, 106, 122], // #6a6a7a
            TokenType::Value => [217, 201, 124],   // #d9c97c (string/number)
            TokenType::Attribute | TokenType::Operator => [178, 129, 235], // #b281eb
            _ => return Vec::new(),
        };

        // Use 24-bit RGB escape sequence
        format!("\x1b[38;2;{};{};{}m", rgb[0], rgb[1], rgb[2]).into_bytes()
    }

    fn after(&self, token_type: TokenType) -> Vec<u8> {
        if self.before(token_type).is_empty() {
            Vec::new()
        } else {
            b"\x1b[39m".to_vec()
        }
    }

    fn escape(&self, content: &[u8]) -> Vec<u8> {
        let content = escape_terminal(content);
        let mut colors: Vec<&[u8]> = Vec::new();
        let mut out = Vec::with_capacity(content.len());

        // Terminal colors don't nest: restore the color of the outer token when a nested token ends
        let mut at = 0;
        while at < content.len() {
            let Some(len) = color_code_len(&content[at..]) else {
                out.push(content[at]);
                at += 1;
                continue;
            };
            let code = &content[at..at + len];
            if code == b"\x1b[39m" {
                colors.pop();
                out.extend_from_slice(colors.last().copied().unwrap_or(code));
            } else {
                colors.push(code);
                out.extend_from_slice(code);
            }
            at += len;
        }

        out
    }
}

/// tempest/highlight's `Escape::INJECTION_TOKEN`.
const INJECTION_TOKEN: &str = "❿";

/// tempest/highlight's `Escape::terminal($input)`:
/// `preg_replace(['/❷(.*?)❸/', '/❿/'], '', $input)`.
fn escape_terminal(input: &[u8]) -> Vec<u8> {
    let open = "❷".as_bytes();
    let close = "❸".as_bytes();
    let mut out = Vec::with_capacity(input.len());
    let mut at = 0;
    while at < input.len() {
        if input[at..].starts_with(open) {
            // `.` stops at a line break
            let rest = &input[at + open.len()..];
            let line = rest
                .iter()
                .position(|&b| b == b'\n')
                .map_or(rest, |end| &rest[..end]);
            if let Some(end) = find(line, close) {
                at += open.len() + end + close.len();
                continue;
            }
        }
        out.push(input[at]);
        at += 1;
    }

    let injection = INJECTION_TOKEN.as_bytes();
    let mut result = Vec::with_capacity(out.len());
    let mut at = 0;
    while at < out.len() {
        if out[at..].starts_with(injection) {
            at += injection.len();
        } else {
            result.push(out[at]);
            at += 1;
        }
    }
    result
}

/// The position of `needle` in `haystack`.
fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// The length of the match of `/\x1b\[(?:38;2;\d+;\d+;\d+|39)m/` at the
/// start of `s`.
fn color_code_len(s: &[u8]) -> Option<usize> {
    let rest = s.strip_prefix(b"\x1b[")?;
    if rest.starts_with(b"39m") {
        return Some(5);
    }
    let mut at = rest.strip_prefix(b"38;2;").map(|_| 5)?;
    for separator in *b";;m" {
        let digits = rest[at..].iter().take_while(|b| b.is_ascii_digit()).count();
        if digits == 0 || rest.get(at + digits) != Some(&separator) {
            return None;
        }
        at += digits + 1;
    }
    Some(2 + at)
}
