//! Port of Symfony\Component\TypeInfo\TypeMismatch.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/type-info TypeMismatch.php

use crate::Type;

/// Where and why a type does not accept a value
/// ([`Type::get_mismatches`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeMismatch {
    /// The property path of the mismatching value, such as
    /// `[data][0].name`; empty for the value itself.
    pub path: String,
    /// The type expected at this path: `never` when the key or the
    /// property is not expected at all.
    pub expected_type: Type,
    /// The type of the mismatching value, as `get_debug_type()` gives it;
    /// `None` when the key or the property is missing.
    pub actual_type: Option<String>,
}

impl TypeMismatch {
    /// `new TypeMismatch($path, $expectedType, $actualType)`.
    pub fn new(
        path: impl Into<String>,
        expected_type: Type,
        actual_type: Option<impl Into<String>>,
    ) -> Self {
        Self {
            path: path.into(),
            expected_type,
            actual_type: actual_type.map(Into::into),
        }
    }

    /// `withParentPath($path)`: the same mismatch below `path`.
    pub(crate) fn with_parent_path(self, path: &str) -> Self {
        let separator = if self.path.is_empty() || self.path.starts_with('[') {
            ""
        } else {
            "."
        };
        Self {
            path: format!("{path}{separator}{}", self.path),
            ..self
        }
    }
}
