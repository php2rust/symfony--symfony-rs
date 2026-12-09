//! Port of Symfony\Component\AssetMapper\ImportMap\Resolver\ResolvedImportMapPackage.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper ImportMap/Resolver/ResolvedImportMapPackage.php

use crate::import_map::{ImportMapType, PackageRequireOptions};

/// `final class ResolvedImportMapPackage`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedImportMapPackage {
    pub require_options: PackageRequireOptions,
    pub version: Vec<u8>,
    pub r#type: ImportMapType,
}

impl ResolvedImportMapPackage {
    /// `new ResolvedImportMapPackage($requireOptions, $version, $type)`.
    pub fn new(
        require_options: PackageRequireOptions,
        version: impl Into<Vec<u8>>,
        r#type: ImportMapType,
    ) -> Self {
        Self {
            require_options,
            version: version.into(),
            r#type,
        }
    }
}
