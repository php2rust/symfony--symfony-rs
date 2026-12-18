//! The default highlighter of `MarkdownWidget`'s code blocks, in place of
//! tempest/highlight's `Highlighter` (owner's choice, December 18).
//!
//! syntect parses the code with the Sublime Text grammars it ships, and
//! each token gets the [`TokenType`] of its innermost scope that has one
//! (`comment` is [`TokenType::Comment`], `string` and `constant.numeric`
//! are [`TokenType::Value`], `variable` is [`TokenType::Variable`]...).
//! The theme then colors the tokens as with tempest/highlight. The colors
//! are the same, but the grammars are not tempest's: where a token starts
//! and ends, and which type it gets, may differ from PHP's output
//! (PLAN.md row "TUI Markdown highlighter"). A language syntect does not
//! know is an error, and the widget then shows the code as plain text.
//!
//! Upstream: none

use std::sync::LazyLock;

use syntect::parsing::{ParseState, Scope, ScopeStack, SyntaxReference, SyntaxSet};

use super::dark_terminal_theme::{DarkTerminalTheme, TerminalTheme, TokenType};
use crate::widget::markdown_widget::Highlighter;

/// The grammars syntect ships, loaded once.
static SYNTAXES: LazyLock<SyntaxSet> = LazyLock::new(SyntaxSet::load_defaults_newlines);

/// tempest/highlight's `Escape::TOKEN_KEYS`, which `parse()` removes from
/// the code.
const TOKEN_KEYS: [char; 5] = ['❶', '❷', '❸', '❹', '❿'];

/// The token type of a scope, by its first atoms; the first match wins.
const SCOPE_TYPES: &[(&str, TokenType)] = &[
    ("comment", TokenType::Comment),
    ("string", TokenType::Value),
    ("constant.numeric", TokenType::Value),
    ("constant.character", TokenType::Value),
    ("constant.language", TokenType::Keyword),
    ("keyword.operator", TokenType::Operator),
    ("keyword", TokenType::Keyword),
    ("storage.modifier", TokenType::Keyword),
    ("storage.type.function", TokenType::Keyword),
    ("storage.type.class", TokenType::Keyword),
    ("storage.type.interface", TokenType::Keyword),
    ("storage.type.trait", TokenType::Keyword),
    ("storage.type.enum", TokenType::Keyword),
    ("storage.type.namespace", TokenType::Keyword),
    ("storage.type", TokenType::Type),
    ("entity.name.function", TokenType::Generic),
    ("support.function", TokenType::Generic),
    ("variable.function", TokenType::Generic),
    ("entity.name", TokenType::Type),
    ("support.class", TokenType::Type),
    ("support.type", TokenType::Type),
    ("entity.other.inherited-class", TokenType::Type),
    ("variable.other.member", TokenType::Property),
    ("variable.other.property", TokenType::Property),
    ("support.variable.property", TokenType::Property),
    ("variable", TokenType::Variable),
    ("entity.other.attribute-name", TokenType::Attribute),
    ("meta.attribute", TokenType::Attribute),
    ("meta.annotation", TokenType::Attribute),
];

/// Highlights code with syntect's grammars and a [`TerminalTheme`].
#[derive(Debug, Clone, Default)]
pub struct SyntaxHighlighter<T: TerminalTheme = DarkTerminalTheme> {
    theme: T,
}

impl<T: TerminalTheme> SyntaxHighlighter<T> {
    /// `new Highlighter($theme)`.
    pub const fn new(theme: T) -> Self {
        Self { theme }
    }

    /// The grammar for a language name: `php` is PHP code without its
    /// `<?php` tag, as tempest/highlight reads it.
    fn syntax(language: &str) -> Option<&'static SyntaxReference> {
        if language.eq_ignore_ascii_case("php") {
            return SYNTAXES.find_syntax_by_name("PHP Source");
        }
        SYNTAXES.find_syntax_by_token(language)
    }
}

/// The token type of the innermost scope of `stack` that has one.
fn token_type(stack: &ScopeStack) -> Option<TokenType> {
    stack.as_slice().iter().rev().find_map(|scope| {
        SCOPE_TYPES
            .iter()
            .find(|(prefix, _)| Scope::new(prefix).is_ok_and(|prefix| prefix.is_prefix_of(*scope)))
            .map(|&(_, token_type)| token_type)
    })
}

impl<T: TerminalTheme> Highlighter for SyntaxHighlighter<T> {
    fn parse(&self, code: &[u8], language: &[u8]) -> Result<Vec<u8>, String> {
        let language = std::str::from_utf8(language).map_err(|error| error.to_string())?;
        let syntax =
            Self::syntax(language).ok_or_else(|| format!("unknown language {language}"))?;
        let code = String::from_utf8_lossy(code)
            .replace(TOKEN_KEYS, "")
            .replace("\r\n", "\n");

        let mut state = ParseState::new(syntax);
        let mut stack = ScopeStack::new();
        let mut out = Vec::with_capacity(code.len() * 2);
        let mut write = |text: &str, token_type: Option<TokenType>| {
            if text.is_empty() {
                return;
            }
            // A line break is outside of the tokens: each line opens its own
            match token_type {
                Some(token_type) => {
                    for (i, line) in text.split('\n').enumerate() {
                        if i > 0 {
                            out.push(b'\n');
                        }
                        if !line.is_empty() {
                            out.extend(self.theme.before(token_type));
                            out.extend_from_slice(line.as_bytes());
                            out.extend(self.theme.after(token_type));
                        }
                    }
                }
                None => out.extend_from_slice(text.as_bytes()),
            }
        };

        for line in code.split_inclusive('\n') {
            let operations = state
                .parse_line(line, &SYNTAXES)
                .map_err(|error| error.to_string())?;
            let mut start = 0;
            for (at, operation) in operations {
                if at > start {
                    write(&line[start..at], token_type(&stack));
                    start = at;
                }
                stack.apply(&operation).map_err(|error| error.to_string())?;
            }
            write(&line[start..], token_type(&stack));
        }

        Ok(self.theme.escape(&out))
    }
}
