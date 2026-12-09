//! Port of Symfony\Component\AssetMapper\AssetMapperInterface.php: finds
//! and returns assets in the pipeline.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper AssetMapperInterface.php

use std::sync::Arc;

use crate::exception::Result;
use crate::mapped_asset::MappedAsset;

/// What `allAssets()` yields, one asset at a time: an error stops it.
pub type Assets<'a> = Box<dyn Iterator<Item = Result<Arc<MappedAsset>>> + 'a>;

/// `interface AssetMapperInterface`.
pub trait AssetMapperInterface: Send + Sync {
    /// `getAsset($logicalPath)`: the asset for a logical path, if any.
    fn get_asset(&self, logical_path: &[u8]) -> Result<Option<Arc<MappedAsset>>>;

    /// `allAssets()`: every asset (a generator upstream).
    fn all_assets(&self) -> Assets<'_>;

    /// `getAssetFromSourcePath($sourcePath)`: the asset for a file.
    fn get_asset_from_source_path(&self, source_path: &[u8]) -> Result<Option<Arc<MappedAsset>>>;

    /// `getPublicPath($logicalPath)`: the public path, if the asset
    /// exists.
    fn get_public_path(&self, logical_path: &[u8]) -> Result<Option<Vec<u8>>>;
}
