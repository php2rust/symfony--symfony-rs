//! Port of Symfony\Component\AssetMapper\ImportMap\ImportMapType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper ImportMap/ImportMapType.php

/// `enum ImportMapType: string`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImportMapType {
    Js,
    Css,
    Json,
}

impl ImportMapType {
    /// `cases()`.
    pub const CASES: [Self; 3] = [Self::Js, Self::Css, Self::Json];

    /// `->value`.
    pub fn value(self) -> &'static str {
        match self {
            Self::Js => "js",
            Self::Css => "css",
            Self::Json => "json",
        }
    }

    /// `tryFrom($value)`.
    pub fn try_from_value(value: &[u8]) -> Option<Self> {
        Self::CASES
            .into_iter()
            .find(|t| t.value().as_bytes() == value)
    }
}
