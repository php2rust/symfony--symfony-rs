//! Port of Symfony\Component\AssetMapper\Compiler\AssetCompilerInterface.php:
//! a compiler that changes an asset's content.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Compiler/AssetCompilerInterface.php

use crate::asset_mapper_interface::AssetMapperInterface;
use crate::exception::Result;
use crate::mapped_asset::MappedAsset;

/// What a compiler does with an import it cannot resolve
/// (`MISSING_IMPORT_*`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MissingImportMode {
    /// `'strict'`: throws.
    Strict,
    /// `'warn'`: logs a warning.
    #[default]
    Warn,
    /// `'ignore'`.
    Ignore,
}

impl MissingImportMode {
    /// The constant's value.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Strict => "strict",
            Self::Warn => "warn",
            Self::Ignore => "ignore",
        }
    }

    /// The mode a configuration value names.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "strict" => Some(Self::Strict),
            "warn" => Some(Self::Warn),
            "ignore" => Some(Self::Ignore),
            _ => None,
        }
    }
}

/// `interface AssetCompilerInterface`.
pub trait AssetCompilerInterface: Send + Sync {
    /// `supports($asset)`.
    fn supports(&self, asset: &MappedAsset) -> bool;

    /// `compile($content, $asset, $assetMapper)`: the new content.
    fn compile(
        &self,
        content: &[u8],
        asset: &MappedAsset,
        asset_mapper: &dyn AssetMapperInterface,
    ) -> Result<Vec<u8>>;
}
