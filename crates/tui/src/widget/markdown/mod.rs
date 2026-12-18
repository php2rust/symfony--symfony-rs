//! `Symfony\Component\Tui\Widget\Markdown`: what `MarkdownWidget`
//! highlights code blocks with.
//!
//! Upstream: none

pub mod dark_terminal_theme;
pub mod syntax_highlighter;

pub use dark_terminal_theme::{DarkTerminalTheme, TerminalTheme, TokenType};
pub use syntax_highlighter::SyntaxHighlighter;
