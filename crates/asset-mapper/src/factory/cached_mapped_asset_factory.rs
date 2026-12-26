//! Port of Symfony\Component\AssetMapper\Factory\CachedMappedAssetFactory.php:
//! keeps each built asset in memory, and in a cache file
//! (`serialize([$resources, $mappedAsset])`) with the files it was built
//! from.
//!
//! In debug mode the resources are checked when the file is loaded, and
//! `reset()` forgets the loaded assets; otherwise an existing cache file
//! is used. PHP's `clearstatcache()` has no counterpart: the port keeps
//! no stat cache.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Factory/CachedMappedAssetFactory.php

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use symfony_config::resource::{
    DirectoryResource, FileExistenceResource, FileResource, ResourceInterface, xxh128,
};
use symfony_filesystem::Filesystem;

use super::MappedAssetFactoryInterface;
use super::serialized_asset::{serialize_cache, unserialize_cache};
use crate::MappedAsset;
use crate::exception::Result;

/// `class CachedMappedAssetFactory`.
pub struct CachedMappedAssetFactory {
    inner_factory: Arc<dyn MappedAssetFactoryInterface>,
    cache_dir: Vec<u8>,
    debug: bool,
    mapped_assets: Mutex<HashMap<Vec<u8>, Arc<MappedAsset>>>,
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
            mapped_assets: Mutex::default(),
        }
    }

    fn mapped_assets(&self) -> MutexGuard<'_, HashMap<Vec<u8>, Arc<MappedAsset>>> {
        self.mapped_assets
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// `loadMappedAsset($logicalPath, $sourcePath)`.
    fn load_mapped_asset(
        &self,
        logical_path: &[u8],
        source_path: &[u8],
    ) -> Result<Option<Arc<MappedAsset>>> {
        let cache_path = self.get_cache_file_path(logical_path, source_path);

        if let Some(stat) = symfony_finder::fs::stat(&cache_path)
            && symfony_finder::fs::is_file(&cache_path)
        {
            let data = Filesystem::new().read_file(&cache_path)?;
            let (resources, mapped_asset) = unserialize_cache(&data, &cache_path)?;
            if !self.debug || is_fresh(stat.mtime, &resources)? {
                return Ok(Some(mapped_asset));
            }
        }

        let Some(mapped_asset) = self
            .inner_factory
            .create_mapped_asset(logical_path, source_path)?
        else {
            return Ok(None);
        };

        let resources = collect_resources_from_asset(&mapped_asset)?;
        Filesystem::new().dump_file(&cache_path, &serialize_cache(&resources, &mapped_asset)?)?;

        Ok(Some(mapped_asset))
    }

    /// `getCacheFilePath($logicalPath, $sourcePath)`:
    /// `<cacheDir>/<xxh128 of "logical:source">.ser`.
    pub fn get_cache_file_path(&self, logical_path: &[u8], source_path: &[u8]) -> Vec<u8> {
        let key = [logical_path, b":", source_path].concat();
        [self.cache_dir.as_slice(), b"/", &xxh128(&key), b".ser"].concat()
    }
}

/// `isFresh($timestamp, $resources)`.
fn is_fresh(timestamp: i64, resources: &[Arc<dyn ResourceInterface>]) -> Result<bool> {
    for resource in resources {
        if let Some(resource) = resource.as_self_checking()
            && !resource.is_fresh(timestamp)?
        {
            return Ok(false);
        }
    }
    Ok(true)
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
        let key = [logical_path, b":", source_path].concat();
        if let Some(mapped_asset) = self.mapped_assets().get(&key) {
            return Ok(Some(Arc::clone(mapped_asset)));
        }

        let mapped_asset = self.load_mapped_asset(logical_path, source_path)?;
        if let Some(mapped_asset) = &mapped_asset {
            self.mapped_assets().insert(key, Arc::clone(mapped_asset));
        }
        Ok(mapped_asset)
    }

    fn reset(&self) {
        // without debug, cache files are not checked for freshness, so loading them again would return the same assets
        if self.debug {
            self.mapped_assets().clear();
        }

        self.inner_factory.reset();
    }
}
