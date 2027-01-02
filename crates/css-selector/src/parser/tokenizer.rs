//! Port of Symfony\Component\CssSelector\Parser\Tokenizer\*.php: the
//! patterns (PCRE without `/u`, so byte-wise and ASCII-only case folding;
//! `regex::bytes` with `(?-u)` here), the escape decoding and the tokenizer.
//!
//! Upstream: symfony/css-selector Parser/Tokenizer/Tokenizer.php Parser/Tokenizer/TokenizerEscaping.php Parser/Tokenizer/TokenizerPatterns.php

use std::sync::OnceLock;

use php2rs_compatibility_tools::value::numeric::{Number, hexdec};
use regex::bytes::{Captures, Regex};

use super::handler::{
    CommentHandler, HandlerInterface, HashHandler, IdentifierHandler, NumberHandler, StringHandler,
    WhitespaceHandler,
};
use super::{Reader, Token, TokenStream, TokenType};
use crate::exception::Exception;

const UNICODE_ESCAPE: &str = r"\\([0-9a-f]{1,6})(?:\r\n|[ \n\r\t\f])?";
const SIMPLE_ESCAPE: &str = r"\\(.)";
const NEW_LINE_ESCAPE: &str = r"\\(?:\n|\r\n|\r|\f)";
const NON_ASCII: &str = r"[^\x00-\x7F]";
const NUMBER: &str = r"[+-]?(?:[0-9]*\.[0-9]+|[0-9]+)";

fn escape() -> String {
    format!(r"{UNICODE_ESCAPE}|\\[^\n\r\f0-9a-f]")
}

fn nm_char() -> String {
    format!("[_a-z0-9-]|{}|{NON_ASCII}", escape())
}

fn nm_start() -> String {
    format!("[_a-z]|{}|{NON_ASCII}", escape())
}

/// Compiles one of the constant patterns above.
fn compile(pattern: &str) -> Regex {
    match Regex::new(pattern) {
        Ok(regex) => regex,
        Err(e) => panic!("invalid built-in pattern {pattern}: {e}"),
    }
}

struct Patterns {
    unescape: Regex,
    string_unescape: Regex,
    identifier: Regex,
    hash: Regex,
    number: Regex,
    quoted_single: Regex,
    quoted_double: Regex,
    whitespace: Regex,
}

fn patterns() -> &'static Patterns {
    static PATTERNS: OnceLock<Patterns> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        let quoted = |quote: char| {
            compile(&format!(
                r"(?i-u)^([^\n\r\f\\{quote}]|{NEW_LINE_ESCAPE}|{})*",
                escape()
            ))
        };
        Patterns {
            unescape: compile(&format!("(?i-u){UNICODE_ESCAPE}|{SIMPLE_ESCAPE}")),
            string_unescape: compile(&format!(
                "(?i-u){UNICODE_ESCAPE}|{NEW_LINE_ESCAPE}|{SIMPLE_ESCAPE}"
            )),
            identifier: compile(&format!(
                "(?i-u)^(?:--|-?(?:{}))(?:{})*",
                nm_start(),
                nm_char()
            )),
            hash: compile(&format!("(?i-u)^#((?:{})+)", nm_char())),
            number: compile(&format!("(?-u)^{NUMBER}")),
            quoted_single: quoted('\''),
            quoted_double: quoted('"'),
            whitespace: compile(r"(?-u)^[ \t\r\n\f]+"),
        }
    })
}

/// `TokenizerPatterns`: the compiled patterns, anchored at the reader's
/// position where upstream's start with `^`.
#[derive(Debug, Clone, Copy, Default)]
pub struct TokenizerPatterns;

impl TokenizerPatterns {
    pub fn new() -> Self {
        Self
    }

    #[expect(
        clippy::trivially_copy_pass_by_ref,
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn get_unescape_pattern(&self) -> &'static Regex {
        &patterns().unescape
    }

    #[expect(
        clippy::trivially_copy_pass_by_ref,
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn get_string_unescape_pattern(&self) -> &'static Regex {
        &patterns().string_unescape
    }

    #[expect(
        clippy::trivially_copy_pass_by_ref,
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn get_identifier_pattern(&self) -> &'static Regex {
        &patterns().identifier
    }

    #[expect(
        clippy::trivially_copy_pass_by_ref,
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn get_hash_pattern(&self) -> &'static Regex {
        &patterns().hash
    }

    #[expect(
        clippy::trivially_copy_pass_by_ref,
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn get_number_pattern(&self) -> &'static Regex {
        &patterns().number
    }

    /// For `'` or `"`; `None` for anything else (upstream only asks for
    /// those two).
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn get_quoted_string_pattern(&self, quote: &[u8]) -> Option<&'static Regex> {
        match quote {
            b"'" => Some(&patterns().quoted_single),
            b"\"" => Some(&patterns().quoted_double),
            _ => None,
        }
    }

    #[expect(
        clippy::unused_self,
        clippy::trivially_copy_pass_by_ref,
        reason = "upstream's getter on the patterns object"
    )]
    pub(crate) fn get_whitespace_pattern(&self) -> &'static Regex {
        &patterns().whitespace
    }
}

/// `TokenizerEscaping`.
#[derive(Debug, Clone, Copy, Default)]
pub struct TokenizerEscaping {
    patterns: TokenizerPatterns,
}

impl TokenizerEscaping {
    pub fn new(patterns: TokenizerPatterns) -> Self {
        Self { patterns }
    }

    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn escape_unicode(&self, value: &[u8]) -> Vec<u8> {
        Self::replace_escape_sequences(self.patterns.get_unescape_pattern(), value)
    }

    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn escape_unicode_and_new_line(&self, value: &[u8]) -> Vec<u8> {
        Self::replace_escape_sequences(self.patterns.get_string_unescape_pattern(), value)
    }

    /// `\XXXXXX` escapes to UTF-8 (U+FFFD for what is no scalar value),
    /// and any other escape to the character it escapes.
    fn replace_escape_sequences(pattern: &Regex, value: &[u8]) -> Vec<u8> {
        pattern
            .replace_all(value, |caps: &Captures<'_>| {
                let Some(digits) = caps.get(1) else {
                    return caps.get(2).map_or_else(Vec::new, |m| m.as_bytes().to_vec());
                };
                let c = match hexdec(digits.as_bytes()) {
                    Number::Int(c) => u32::try_from(c).ok(),
                    Number::Float(_) => None,
                };
                c.filter(|c| *c != 0)
                    .and_then(char::from_u32)
                    .unwrap_or(char::REPLACEMENT_CHARACTER)
                    .to_string()
                    .into_bytes()
            })
            .into_owned()
    }
}

/// `Tokenizer`.
pub struct Tokenizer {
    handlers: Vec<Box<dyn HandlerInterface>>,
}

impl Default for Tokenizer {
    fn default() -> Self {
        Self::new()
    }
}

impl Tokenizer {
    pub fn new() -> Self {
        let patterns = TokenizerPatterns::new();
        let escaping = TokenizerEscaping::new(patterns);
        Self {
            handlers: vec![
                Box::new(WhitespaceHandler),
                Box::new(IdentifierHandler::new(patterns, escaping)),
                Box::new(HashHandler::new(patterns, escaping)),
                Box::new(StringHandler::new(patterns, escaping)),
                Box::new(NumberHandler::new(patterns)),
                Box::new(CommentHandler),
            ],
        }
    }

    pub fn tokenize(&self, reader: &mut Reader) -> Result<TokenStream, Exception> {
        let mut stream = TokenStream::new();
        'read: while !reader.is_eof() {
            for handler in &self.handlers {
                if handler.handle(reader, &mut stream)? {
                    continue 'read;
                }
            }
            let delimiter = reader.get_substring(1, 0).to_vec();
            stream.push(Token::of(
                TokenType::Delimiter,
                &delimiter,
                reader.get_position(),
            ));
            reader.move_forward(1);
        }
        stream
            .push(Token::new(
                Some(TokenType::FileEnd),
                None,
                Some(reader.get_position()),
            ))
            .freeze();
        Ok(stream)
    }
}
