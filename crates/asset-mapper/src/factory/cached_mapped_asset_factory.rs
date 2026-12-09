//! Port of Symfony\Component\AssetMapper\Factory\CachedMappedAssetFactory.php:
//! keeps each built asset in a cache file (`serialize()`d), with the
//! files it was built from as the cache's resources.
//!
//! In debug mode the resources are checked on every call (a
//! [`NonCachingSelfCheckingResourceChecker`]); otherwise an existing cache
//! file is used. PHP's `clearstatcache()` has no counterpart: the port
//! keeps no stat cache.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Factory/CachedMappedAssetFactory.php

use std::fmt;
use std::sync::Arc;

use symfony_config::config_cache::{
    ConfigCache, ConfigCacheInterface, ResourceCheckerConfigCache, ResourceCheckerInterface,
};
use symfony_config::resource::{
    DirectoryResource, FileExistenceResource, FileResource, ResourceInterface, xxh128,
};
use symfony_filesystem::Filesystem;

use super::serialized_asset::{serialize_asset, unserialize_asset};
use super::{MappedAssetFactoryInterface, NonCachingSelfCheckingResourceChecker};
use crate::MappedAsset;
use crate::exception::Result;

/// `class CachedMappedAssetFactory`.
pub struct CachedMappedAssetFactory {
    inner_factory: Arc<dyn MappedAssetFactoryInterface>,
    cache_dir: Vec<u8>,
    debug: bool,
}

impl fmt::Debug for CachedMappedAssetFactory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CachedMappedAssetFactory")
            .field("cache_dir", &String::from_utf8_lossy(&self.cache_dir))
            .field("debug", &self.debug)
            .finish_non_exhaustive()
    }
}

impl CachedMappedAssetFactory {
    /// `new CachedMappedAssetFactory($innerFactory, $cacheDir, $debug)`.
    pub fn new(
        inner_factory: Arc<dyn MappedAssetFactoryInterface>,
        cache_dir: impl Into<Vec<u8>>,
        debug: bool,
    ) -> Self {
        Self {
            inner_factory,
            cache_dir: cache_dir.into(),
            debug,
        }
    }

    /// `getCacheFilePath($logicalPath, $sourcePath)`:
    /// `<cacheDir>/<xxh128 of "logical:source">.php`.
    pub fn get_cache_file_path(&self, logical_path: &[u8], source_path: &[u8]) -> Vec<u8> {
        let key = [logical_path, b":", source_path].concat();
        [self.cache_dir.as_slice(), b"/", &xxh128(&key), b".php"].concat()
    }
}

/// `collectResourcesFromAsset($mappedAsset)`: the file dependencies
/// (a directory as a `DirectoryResource`), the source file, the
/// dependencies' resources, and the existence of each imported file.
fn collect_resources_from_asset(
    mapped_asset: &MappedAsset,
) -> Result<Vec<Arc<dyn ResourceInterface>>> {
    let mut resources: Vec<Arc<dyn ResourceInterface>> = Vec::new();
    for path in mapped_asset.file_dependencies() {
        if symfony_finder::fs::is_dir(&path) {
            resources.push(Arc::new(DirectoryResource::new(&path, None)?));
        } else {
            resources.push(Arc::new(FileResource::new(&path)?));
        }
    }
    resources.push(Arc::new(FileResource::new(mapped_asset.source_path()?)?));

    for asset_dependency in mapped_asset.dependencies() {
        resources.extend(collect_resources_from_asset(&asset_dependency)?);
    }

    for import in mapped_asset.java_script_imports() {
        resources.push(Arc::new(FileExistenceResource::new(
            &import.asset_source_path,
        )));
    }

    Ok(resources)
}

impl MappedAssetFactoryInterface for CachedMappedAssetFactory {
    fn create_mapped_asset(
        &self,
        logical_path: &[u8],
        source_path: &[u8],
    ) -> Result<Option<Arc<MappedAsset>>> {
        let cache_path = self.get_cache_file_path(logical_path, source_path);

        let mut config_cache: Box<dyn ConfigCacheInterface> = if self.debug {
            let checkers: [Arc<dyn ResourceCheckerInterface>; 1] =
                [Arc::new(NonCachingSelfCheckingResourceChecker)];
            Box::new(ResourceCheckerConfigCache::new(&cache_path, checkers, None))
        } else {
            Box::new(ConfigCache::new(&cache_path, false, None, None))
        };

        if config_cache.is_fresh()? {
            let data = Filesystem::new().read_file(&cache_path)?;
            return unserialize_asset(&data, &cache_path).map(Some);
        }

        let Some(mapped_asset) = self
            .inner_factory
            .create_mapped_asset(logical_path, source_path)?
        else {
            return Ok(None);
        };

        let resources = collect_resources_from_asset(&mapped_asset)?;
        config_cache.write(&serialize_asset(&mapped_asset), Some(&resources))?;

        Ok(Some(mapped_asset))
    }

    fn reset(&self) {
        self.inner_factory.reset();
    }
}
