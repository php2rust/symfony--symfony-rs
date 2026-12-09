//! Port of Symfony\Component\AssetMapper\CompiledAssetMapperConfigReader.php:
//! reads and writes the JSON files `asset-map:compile` writes to the
//! public directory (the manifest, the importmap, the entrypoints).
//!
//! Upstream's tests stub this class, so its methods are the
//! [`CompiledAssetMapperConfig`] trait. Values are PHP values
//! (`json_decode($json, true)` arrays; `json_encode()` with
//! `JSON_PRETTY_PRINT`, slashes escaped).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper CompiledAssetMapperConfigReader.php

use php_value::Value;
use php_value::json::{self, JSON_PRETTY_PRINT, JSON_THROW_ON_ERROR};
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledAssetMapperConfigReader {
    directory: Vec<u8>,
}

impl CompiledAssetMapperConfigReader {
    /// `new CompiledAssetMapperConfigReader($directory)`.
    pub fn new(directory: impl Into<Vec<u8>>) -> Self {
        Self {
            directory: directory.into(),
        }
    }

    fn path(&self, filename: &[u8]) -> Result<Vec<u8>> {
        Ok(Path::join(&[&self.directory, filename])?)
    }
}

impl CompiledAssetMapperConfig for CompiledAssetMapperConfigReader {
    fn config_exists(&self, filename: &[u8]) -> bool {
        self.path(filename)
            .is_ok_and(|path| symfony_finder::fs::is_file(&path))
    }

    fn load_config(&self, filename: &[u8]) -> Result<Value> {
        let content = Filesystem::new().read_file(&self.path(filename)?)?;
        json::decode_assoc(&content, 512, false).map_err(|e| Error::new(Class::Json, e.message()))
    }

    fn save_config(&self, filename: &[u8], data: &Value) -> Result<Vec<u8>> {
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
        let path = self.path(filename)?;
        if symfony_finder::fs::is_file(&path) {
            Filesystem::new().remove(&[&path])?;
        }
        Ok(())
    }
}
