//! Port of Symfony\Component\Security\Csrf\CsrfToken.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-csrf CsrfToken.php

use std::fmt;

/// `CsrfToken`: a CSRF token's id and value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsrfToken {
    id: String,
    value: String,
}

impl CsrfToken {
    /// `new CsrfToken($id, $value)`: a `null` value is `''`.
    pub fn new(id: impl Into<String>, value: Option<&str>) -> Self {
        Self {
            id: id.into(),
            value: value.unwrap_or_default().to_owned(),
        }
    }

    /// `getId()`.
    pub fn get_id(&self) -> &str {
        &self.id
    }

    /// `getValue()`.
    pub fn get_value(&self) -> &str {
        &self.value
    }
}

/// `__toString()`: the value.
impl fmt::Display for CsrfToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.value)
    }
}
