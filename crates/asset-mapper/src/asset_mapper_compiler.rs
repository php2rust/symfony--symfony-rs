//! Port of Symfony\Component\AssetMapper\AssetMapperCompiler.php: runs the
//! compilers that support an asset, in order.
//!
//! The asset mapper is created on first use, by the factory given to the
//! constructor (upstream's `\Closure $assetMapperFactory`), because the
//! mapper itself depends on this compiler.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper AssetMapperCompiler.php

use std::fmt;
use std::sync::{Arc, OnceLock};

use crate::asset_mapper_interface::AssetMapperInterface;
use crate::compiler::AssetCompilerInterface;
use crate::exception::Result;
use crate::mapped_asset::MappedAsset;

/// `$assetMapperFactory`: what it throws, `compile()` throws.
pub type AssetMapperFactory = Box<dyn Fn() -> Result<Arc<dyn AssetMapperInterface>> + Send + Sync>;

/// `iterable $assetCompilers`: what an iterator throws, `compile()` throws.
pub type AssetCompilers =
    Box<dyn Fn() -> Result<Vec<Arc<dyn AssetCompilerInterface>>> + Send + Sync>;

/// `class AssetMapperCompiler`.
pub struct AssetMapperCompiler {
    asset_compilers: AssetCompilers,
    compilers: OnceLock<Vec<Arc<dyn AssetCompilerInterface>>>,
    mapper_factory: AssetMapperFactory,
    mapper: OnceLock<Arc<dyn AssetMapperInterface>>,
}

impl fmt::Debug for AssetMapperCompiler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AssetMapperCompiler")
            .field("compilers", &self.compilers.get().map(Vec::len))
            .finish_non_exhaustive()
    }
}

impl AssetMapperCompiler {
    /// `new AssetMapperCompiler($assetCompilers, $assetMapperFactory)` with
    /// an array of compilers.
    pub fn new(
        asset_compilers: Vec<Arc<dyn AssetCompilerInterface>>,
        asset_mapper_factory: AssetMapperFactory,
    ) -> Self {
        Self::with_iterator(
            Box::new(move || Ok(asset_compilers.clone())),
            asset_mapper_factory,
        )
    }

    /// `new AssetMapperCompiler($assetCompilers, $assetMapperFactory)` with
    /// an iterator, which is read at the first use: a compiler may need the
    /// asset mapper, which needs this object.
    #[must_use]
    pub const fn with_iterator(
        asset_compilers: AssetCompilers,
        asset_mapper_factory: AssetMapperFactory,
    ) -> Self {
        Self {
            asset_compilers,
            compilers: OnceLock::new(),
            mapper_factory: asset_mapper_factory,
            mapper: OnceLock::new(),
        }
    }

    fn compilers(&self) -> Result<&[Arc<dyn AssetCompilerInterface>]> {
        if let Some(compilers) = self.compilers.get() {
            return Ok(compilers);
        }
        let compilers = (self.asset_compilers)()?;
        Ok(self.compilers.get_or_init(|| compilers))
    }

    /// `compile($content, $asset)`.
    pub fn compile(&self, content: &[u8], asset: &MappedAsset) -> Result<Vec<u8>> {
        let mut content = content.to_vec();
        for compiler in self.compilers()? {
            if !compiler.supports(asset) {
                continue;
            }
            let asset_mapper = if let Some(asset_mapper) = self.mapper.get() {
                asset_mapper
            } else {
                let created = (self.mapper_factory)()?;
                self.mapper.get_or_init(|| created)
            };
            content = compiler.compile(&content, asset, asset_mapper.as_ref())?;
        }
        Ok(content)
    }

    /// `supports($asset)`: whether any compiler supports it.
    pub fn supports(&self, asset: &MappedAsset) -> Result<bool> {
        Ok(self.compilers()?.iter().any(|c| c.supports(asset)))
    }
}
