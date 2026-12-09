//! Port of Symfony\Component\TypeInfo\TypeIdentifier.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/type-info TypeIdentifier.php

use std::fmt;

/// Identifier of a PHP native type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TypeIdentifier {
    Array,
    Bool,
    Callable,
    False,
    Float,
    Int,
    Iterable,
    Mixed,
    Null,
    Object,
    Resource,
    String,
    True,
    Never,
    Void,
}

/// `TypeIdentifier::from()` for a string that is no case's value: PHP's
/// `ValueError`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueError(pub String);

impl fmt::Display for ValueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ValueError {}

impl TypeIdentifier {
    /// `cases()`, in declaration order.
    pub const CASES: [Self; 15] = [
        Self::Array,
        Self::Bool,
        Self::Callable,
        Self::False,
        Self::Float,
        Self::Int,
        Self::Iterable,
        Self::Mixed,
        Self::Null,
        Self::Object,
        Self::Resource,
        Self::String,
        Self::True,
        Self::Never,
        Self::Void,
    ];

    /// The case's backing value (`->value`).
    pub const fn value(self) -> &'static str {
        match self {
            Self::Array => "array",
            Self::Bool => "bool",
            Self::Callable => "callable",
            Self::False => "false",
            Self::Float => "float",
            Self::Int => "int",
            Self::Iterable => "iterable",
            Self::Mixed => "mixed",
            Self::Null => "null",
            Self::Object => "object",
            Self::Resource => "resource",
            Self::String => "string",
            Self::True => "true",
            Self::Never => "never",
            Self::Void => "void",
        }
    }

    /// `values()`: the backing values, in declaration order.
    pub fn values() -> Vec<&'static str> {
        Self::CASES.iter().map(|case| case.value()).collect()
    }

    /// `tryFrom($value)`: matched with case, as PHP matches enum values.
    pub fn try_from_value(value: &str) -> Option<Self> {
        Self::CASES.into_iter().find(|case| case.value() == value)
    }

    /// `from($value)`.
    pub fn from_value(value: &str) -> Result<Self, ValueError> {
        Self::try_from_value(value).ok_or_else(|| {
            ValueError(format!(
                "\"{value}\" is not a valid backing value for enum Symfony\\Component\\TypeInfo\\TypeIdentifier"
            ))
        })
    }

    pub const fn is_standalone(self) -> bool {
        matches!(self, Self::Mixed | Self::Never | Self::Void)
    }

    pub const fn is_scalar(self) -> bool {
        matches!(
            self,
            Self::String | Self::Float | Self::Int | Self::Bool | Self::False | Self::True
        )
    }

    pub const fn is_bool(self) -> bool {
        matches!(self, Self::Bool | Self::False | Self::True)
    }
}

impl fmt::Display for TypeIdentifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.value())
    }
}
