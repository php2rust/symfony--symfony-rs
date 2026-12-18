//! `Attribute\AsJsonPathFunction`: service tag to autoconfigure `JsonPath`
//! functions.
//!
//! Upstream: symfony/json-path Attribute/AsJsonPathFunction.php

use crate::function_return_type::FunctionReturnType;

/// `#[AsJsonPathFunction]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsJsonPathFunction {
    /// `$name`.
    pub name: String,
    /// `$returnType`.
    pub return_type: FunctionReturnType,
}

impl AsJsonPathFunction {
    /// `#[\Attribute(\Attribute::TARGET_CLASS)]`: the flags of the
    /// attribute, which targets classes only.
    pub const FLAGS: i64 = 1;

    /// `new AsJsonPathFunction($name)`: the return type is `Value`.
    pub fn new(name: impl Into<String>) -> Self {
        Self::with_return_type(name, FunctionReturnType::Value)
    }

    /// `new AsJsonPathFunction($name, $returnType)`.
    pub fn with_return_type(name: impl Into<String>, return_type: FunctionReturnType) -> Self {
        Self {
            name: name.into(),
            return_type,
        }
    }
}
