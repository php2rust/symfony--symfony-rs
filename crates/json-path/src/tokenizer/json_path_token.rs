//! `Tokenizer\JsonPathToken`.
//!
//! Upstream: symfony/json-path Tokenizer/JsonPathToken.php

use super::token_type::TokenType;

/// `JsonPathToken`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct JsonPathToken {
    /// `$type`.
    pub r#type: TokenType,
    /// `$value`.
    pub value: String,
}

impl JsonPathToken {
    /// `new JsonPathToken($type, $value)`.
    pub fn new(r#type: TokenType, value: impl Into<String>) -> Self {
        Self {
            r#type,
            value: value.into(),
        }
    }
}
