//! Port of Symfony\Component\AssetMapper\Factory\MappedAssetFactoryInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Factory/MappedAssetFactoryInterface.php

use std::sync::Arc;

use crate::exception::Result;
use crate::mapped_asset::MappedAsset;

/// `interface MappedAssetFactoryInterface`.
pub trait MappedAssetFactoryInterface: Send + Sync {
    /// `createMappedAsset($logicalPath, $sourcePath)`.
    fn create_mapped_asset(
        &self,
        logical_path: &[u8],
        source_path: &[u8],
    ) -> Result<Option<Arc<MappedAsset>>>;

    /// `reset()`, for a factory that implements `ResetInterface`
    /// (`CachedMappedAssetFactory::reset()` calls its inner factory's
    /// when it has one); nothing by default.
    fn reset(&self) {}
}
