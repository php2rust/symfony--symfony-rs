//! Port of
//! Symfony\Component\ObjectMapper\Metadata\PropertyReadability.php:
//! the part of a property's readability that only depends on its
//! declaration.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper Metadata/PropertyReadability.php

/// `final class PropertyReadability`: its constants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropertyReadability {
    /// `ALWAYS`.
    Always,
    /// `NEVER`.
    Never,
    /// `INITIALIZED`: readable once initialized, or when `unset()`
    /// re-enabled magic methods on it.
    Initialized,
    /// `DYNAMIC`: not declared, readable when the instance defines it.
    Dynamic,
    /// `ACCESSOR`: delegated to the configured property accessor.
    Accessor,
}

impl PropertyReadability {
    const ALL: [Self; 5] = [
        Self::Always,
        Self::Never,
        Self::Initialized,
        Self::Dynamic,
        Self::Accessor,
    ];

    /// The value of the constant.
    pub const fn value(self) -> i64 {
        match self {
            Self::Always => 0,
            Self::Never => 1,
            Self::Initialized => 2,
            Self::Dynamic => 3,
            Self::Accessor => 4,
        }
    }

    /// The constant with the value `value`.
    pub fn from_value(value: i64) -> Option<Self> {
        Self::ALL.into_iter().find(|r| r.value() == value)
    }
}
