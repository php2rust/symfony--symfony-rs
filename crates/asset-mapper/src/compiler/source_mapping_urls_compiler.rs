//! Port of Symfony\Component\AssetMapper\Compiler\SourceMappingUrlsCompiler.php:
//! rewrites `sourceMappingURL` comments in CSS and JavaScript files to the
//! source maps' public paths.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Compiler/SourceMappingUrlsCompiler.php

use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::regex::Pcre;
use symfony_filesystem::Path;

use super::AssetCompilerInterface;
use crate::asset_mapper_interface::AssetMapperInterface;
use crate::exception::{Class, Error, Result};
use crate::mapped_asset::MappedAsset;
use crate::php::{compile, group, preg_replace_callback};

/// `SOURCE_MAPPING_PATTERN`.
const SOURCE_MAPPING_PATTERN: &[u8] = br"{^(//|/\*)# sourceMappingURL=(.+\.map)}m";

static PATTERN: LazyLock<Result<Pcre>> = LazyLock::new(|| compile(SOURCE_MAPPING_PATTERN));

/// `final class SourceMappingUrlsCompiler`.
#[derive(Debug, Clone, Copy, Default)]
pub struct SourceMappingUrlsCompiler;

impl SourceMappingUrlsCompiler {
    pub fn new() -> Self {
        Self
    }
}

impl AssetCompilerInterface for SourceMappingUrlsCompiler {
    fn supports(&self, asset: &MappedAsset) -> bool {
        asset.has_public_extension(b"css") || asset.has_public_extension(b"js")
    }

    fn compile(
        &self,
        content: &[u8],
        asset: &MappedAsset,
        asset_mapper: &dyn AssetMapperInterface,
    ) -> Result<Vec<u8>> {
        let re = PATTERN.as_ref().map_err(Clone::clone)?;
        let replaced = preg_replace_callback(re, content, |subject, groups| {
            let whole = group(subject, groups, 0).unwrap_or_default();
            let opener = group(subject, groups, 1).unwrap_or_default();
            let map = group(subject, groups, 2).unwrap_or_default();
            let resolved_path = Path::join(&[
                &php2rs_compatibility_tools::value::path::dirname(asset.source_path()?),
                map,
            ])?;
            let Some(dependent_asset) = asset_mapper.get_asset_from_source_path(&resolved_path)?
            else {
                // return original, unchanged path
                return Ok(whole.to_vec());
            };
            asset.add_dependency(Arc::clone(&dependent_asset));
            let relative_path = Path::make_relative(
                dependent_asset.public_path()?,
                &php2rs_compatibility_tools::value::path::dirname(
                    asset.public_path_without_digest()?,
                ),
            )?;
            Ok([opener, b"# sourceMappingURL=", &relative_path].concat())
        });
        match replaced {
            Ok(result) => result,
            Err(e) => Err(Error::new(Class::PhpRuntime, e.0)),
        }
    }
}
