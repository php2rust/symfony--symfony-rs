//! Port of Symfony\Component\AssetMapper\AssetMapper.php: finds and
//! returns assets in the pipeline, reading public paths from the compiled
//! manifest when there is one.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper AssetMapper.php

use std::fmt;
use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::Value;

use crate::asset_mapper_interface::{AssetMapperInterface, Assets};
use crate::asset_mapper_repository::AssetMapperRepository;
use crate::compiled_asset_mapper_config_reader::CompiledAssetMapperConfig;
use crate::exception::{Class, Error, Result};
use crate::factory::MappedAssetFactoryInterface;
use crate::mapped_asset::MappedAsset;

/// `class AssetMapper`.
pub struct AssetMapper {
    mapper_repository: Arc<AssetMapperRepository>,
    mapped_asset_factory: Arc<dyn MappedAssetFactoryInterface>,
    compiled_config_reader: Arc<dyn CompiledAssetMapperConfig>,
    manifest_data: OnceLock<Value>,
}

impl fmt::Debug for AssetMapper {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AssetMapper")
            .field("mapper_repository", &self.mapper_repository)
            .finish_non_exhaustive()
    }
}

impl AssetMapper {
    /// `MANIFEST_FILE_NAME`.
    pub const MANIFEST_FILE_NAME: &'static str = "manifest.json";

    /// `new AssetMapper($mapperRepository, $mappedAssetFactory,
    /// $compiledConfigReader)`.
    pub fn new(
        mapper_repository: Arc<AssetMapperRepository>,
        mapped_asset_factory: Arc<dyn MappedAssetFactoryInterface>,
        compiled_config_reader: Arc<dyn CompiledAssetMapperConfig>,
    ) -> Self {
        Self {
            mapper_repository,
            mapped_asset_factory,
            compiled_config_reader,
            manifest_data: OnceLock::new(),
        }
    }

    fn load_manifest(&self) -> Result<&Value> {
        if let Some(data) = self.manifest_data.get() {
            return Ok(data);
        }
        let file = Self::MANIFEST_FILE_NAME.as_bytes();
        let data = if self.compiled_config_reader.config_exists(file) {
            self.compiled_config_reader.load_config(file)?
        } else {
            Value::Array(php2rs_compatibility_tools::value::PhpArray::new())
        };
        Ok(self.manifest_data.get_or_init(|| data))
    }
}

impl AssetMapperInterface for AssetMapper {
    fn get_asset(&self, logical_path: &[u8]) -> Result<Option<Arc<MappedAsset>>> {
        let Some(file_path) = self.mapper_repository.find(logical_path)? else {
            return Ok(None);
        };
        self.mapped_asset_factory
            .create_mapped_asset(logical_path, &file_path)
    }

    fn all_assets(&self) -> Assets<'_> {
        let paths = match self.mapper_repository.all() {
            Ok(paths) => paths,
            Err(e) => return Box::new(std::iter::once(Err(e))),
        };
        Box::new(paths.into_iter().map(move |(logical_path, _)| {
            self.get_asset(&logical_path)?.ok_or_else(|| {
                Error::new(
                    Class::PhpLogic,
                    [
                        b"Asset \"".as_slice(),
                        &logical_path,
                        b"\" could not be found.",
                    ]
                    .concat(),
                )
            })
        }))
    }

    fn get_asset_from_source_path(&self, source_path: &[u8]) -> Result<Option<Arc<MappedAsset>>> {
        let Some(logical_path) = self.mapper_repository.find_logical_path(source_path)? else {
            return Ok(None);
        };
        self.get_asset(&logical_path)
    }

    fn get_public_path(&self, logical_path: &[u8]) -> Result<Option<Vec<u8>>> {
        let manifest = self.load_manifest()?;
        if let Value::Array(data) = manifest
            && let Some(value) = data.get(&php2rs_compatibility_tools::value::Key::from_bytes(
                logical_path,
            ))
            && !matches!(value, Value::Null)
            && let Some(path) = value.to_php_string()
        {
            return Ok(Some(path.as_bytes().to_vec()));
        }
        match self.get_asset(logical_path)? {
            Some(asset) => Ok(Some(asset.public_path()?.to_vec())),
            None => Ok(None),
        }
    }
}
