//! Port of Symfony\Component\AssetMapper\CompiledAssetMapperConfigReader.php:
//! reads and writes the JSON files `asset-map:compile` writes to the
//! public directory (the manifest, the importmap, the entrypoints).
//!
//! Upstream's tests stub this class, so its methods are the
//! [`CompiledAssetMapperConfig`] trait. Values are PHP values
//! (`json_decode($json, true)` arrays; `json_encode()` with
//! `JSON_PRETTY_PRINT`, slashes escaped).
//!
//! The `$cache` argument (a PSR-6 pool of symfony/cache) is behind the
//! `cache` feature.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper CompiledAssetMapperConfigReader.php

use std::collections::HashMap;
use std::fmt;
use std::sync::{Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::json::{self, JSON_PRETTY_PRINT, JSON_THROW_ON_ERROR};
use symfony_filesystem::{Filesystem, Path};

use crate::exception::{Class, Error, Result};

/// The methods of `CompiledAssetMapperConfigReader`.
pub trait CompiledAssetMapperConfig: Send + Sync {
    /// `configExists($filename)`.
    fn config_exists(&self, filename: &[u8]) -> bool;

    /// `loadConfig($filename)`: the decoded JSON.
    fn load_config(&self, filename: &[u8]) -> Result<Value>;

    /// `saveConfig($filename, $data)`: the written path.
    fn save_config(&self, filename: &[u8], data: &Value) -> Result<Vec<u8>>;

    /// `removeConfig($filename)`.
    fn remove_config(&self, filename: &[u8]) -> Result<()>;
}

/// `class CompiledAssetMapperConfigReader`.
pub struct CompiledAssetMapperConfigReader {
    directory: Vec<u8>,
    debug: bool,
    #[cfg(feature = "cache")]
    cache: Option<crate::CachePool>,
    configs: Mutex<HashMap<Vec<u8>, Value>>,
}

impl fmt::Debug for CompiledAssetMapperConfigReader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CompiledAssetMapperConfigReader")
            .field("directory", &String::from_utf8_lossy(&self.directory))
            .field("debug", &self.debug)
            .finish_non_exhaustive()
    }
}

impl CompiledAssetMapperConfigReader {
    /// `new CompiledAssetMapperConfigReader($directory)`.
    pub fn new(directory: impl Into<Vec<u8>>) -> Self {
        Self {
            directory: directory.into(),
            debug: false,
            #[cfg(feature = "cache")]
            cache: None,
            configs: Mutex::default(),
        }
    }

    /// The constructor's `$debug` (false by default).
    #[must_use]
    pub fn with_debug(mut self, debug: bool) -> Self {
        self.debug = debug;
        self
    }

    /// The constructor's `$cache`: a pool that keeps the decoded files.
    #[cfg(feature = "cache")]
    #[must_use]
    pub fn with_cache(mut self, cache: Option<crate::CachePool>) -> Self {
        self.cache = cache;
        self
    }

    fn configs(&self) -> MutexGuard<'_, HashMap<Vec<u8>, Value>> {
        self.configs.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `decode($path)`.
    fn decode(path: &[u8]) -> Result<Value> {
        let content = Filesystem::new().read_file(path)?;
        json::decode_assoc(&content, 512, false).map_err(|e| Error::new(Class::Json, e.message()))
    }

    /// The decoded file, through the cache pool when there is one.
    #[cfg(feature = "cache")]
    fn load(&self, path: &[u8]) -> Result<Value> {
        use psr_cache::CacheItemInterface as _;

        let Some(cache) = &self.cache else {
            return Self::decode(path);
        };
        // modification times are in seconds: a file written during the current second could be written again without changing its key
        let stat = match symfony_finder::fs::stat(path) {
            Some(stat) if stat.mtime < php2rs_compatibility_tools::value::clock::time() => stat,
            _ => return Self::decode(path),
        };
        let key = [
            symfony_config::resource::xxh128(path).as_slice(),
            format!(".{}.{}", stat.size, stat.mtime).as_bytes(),
        ]
        .concat();
        let mut item = cache
            .get_item(&key)
            .map_err(|e| Error::new(Class::Cache, e.to_string()))?;
        if !item.is_hit() {
            item.set(Self::decode(path)?);
            cache.save(&item);
        }
        Ok(item.get())
    }

    #[cfg(not(feature = "cache"))]
    #[expect(clippy::unused_self, reason = "the pool is behind the `cache` feature")]
    fn load(&self, path: &[u8]) -> Result<Value> {
        Self::decode(path)
    }

    fn path(&self, filename: &[u8]) -> Result<Vec<u8>> {
        Ok(Path::join(&[&self.directory, filename])?)
    }
}

impl CompiledAssetMapperConfig for CompiledAssetMapperConfigReader {
    fn config_exists(&self, filename: &[u8]) -> bool {
        // In debug mode, the compiled config is ignored so the dev environment always
        // recomputes assets from source instead of reading metadata that another
        // environment (e.g. a prior "asset-map:compile" run) may have left behind.
        if self.debug {
            return false;
        }

        self.configs().contains_key(filename)
            || self
                .path(filename)
                .is_ok_and(|path| symfony_finder::fs::is_file(&path))
    }

    fn load_config(&self, filename: &[u8]) -> Result<Value> {
        if let Some(config) = self.configs().get(filename) {
            return Ok(config.clone());
        }

        let config = self.load(&self.path(filename)?)?;
        self.configs().insert(filename.to_vec(), config.clone());
        Ok(config)
    }

    fn save_config(&self, filename: &[u8], data: &Value) -> Result<Vec<u8>> {
        self.configs().remove(filename);
        let path = self.path(filename)?;
        let encoded = json::encode(data, JSON_PRETTY_PRINT | JSON_THROW_ON_ERROR, 512)
            .ok()
            .and_then(|e| e.json)
            .ok_or_else(|| {
                Error::new(
                    Class::Json,
                    "Malformed UTF-8 characters, possibly incorrectly encoded",
                )
            })?;
        Filesystem::new().dump_file(&path, encoded.as_bytes())?;
        Ok(path)
    }

    fn remove_config(&self, filename: &[u8]) -> Result<()> {
        self.configs().remove(filename);
        let path = self.path(filename)?;
        if symfony_finder::fs::is_file(&path) {
            Filesystem::new().remove(&[&path])?;
        }
        Ok(())
    }
}
