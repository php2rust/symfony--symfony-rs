//! `Tokenizer\TokenType`.
//!
//! Upstream: symfony/json-path Tokenizer/TokenType.php

/// `TokenType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TokenType {
    /// A member name (`.name`, `.*`).
    Name,
    /// A bracketed selection (`[...]`).
    Bracket,
    /// A descendant segment (`..`).
    Recursive,
}
