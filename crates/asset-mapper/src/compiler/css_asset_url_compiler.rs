//! Port of Symfony\Component\AssetMapper\Compiler\CssAssetUrlCompiler.php:
//! resolves `url()` and `@import` paths in CSS files to the assets'
//! public paths.
//!
//! The pattern is upstream's `ASSET_URL_PATTERN` with its branch reset
//! group (`(?|...)`, which the PCRE translation does not support) written
//! as a plain group: the `url()` branch captures groups 1 to 3, the
//! `@import` branch groups 4 and 5, and the callback reads whichever
//! branch matched, as the branch reset would number them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Compiler/CssAssetUrlCompiler.php

use std::fmt;
use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::regex::Pcre;
use psr_log::LoggerInterface;
use symfony_filesystem::Path;

use super::{AssetCompilerInterface, MissingImportMode, handle_missing_import};
use crate::asset_mapper_interface::AssetMapperInterface;
use crate::exception::{Class, Error, Result};
use crate::mapped_asset::MappedAsset;
use crate::php::{compile, group, preg_replace_callback};

/// `ASSET_URL_PATTERN`, its branch reset group made a plain group.
pub const ASSET_URL_PATTERN: &str = r#"{
    (?:
    (url\()\s*+["']?(?!(?:/|\#|%23|data|http|//))([^"')\s?#]++)(?:[?#][^"')]++)?["']?\s*+(\))
    |
    (@import\s++)["'](?!(?:/|\#|%23|data|http|//))([^"')\s?#]++)(?:[?#][^"')]++)?["']
    )
}x"#;

static PATTERN: LazyLock<Result<Pcre>> = LazyLock::new(|| compile(ASSET_URL_PATTERN.as_bytes()));
static COMMENT_PATTERN: LazyLock<Result<Pcre>> = LazyLock::new(|| compile(br"/\/\*|\*\//"));

/// `final class CssAssetUrlCompiler`.
#[derive(Default)]
pub struct CssAssetUrlCompiler {
    missing_import_mode: MissingImportMode,
    logger: Option<Arc<dyn LoggerInterface>>,
}

impl fmt::Debug for CssAssetUrlCompiler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CssAssetUrlCompiler")
            .field("missing_import_mode", &self.missing_import_mode)
            .finish_non_exhaustive()
    }
}

impl CssAssetUrlCompiler {
    /// `new CssAssetUrlCompiler($missingImportMode, $logger)`.
    pub fn new(
        missing_import_mode: MissingImportMode,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            missing_import_mode,
            logger,
        }
    }
}

fn pattern(p: &LazyLock<Result<Pcre>>) -> Result<&Pcre> {
    p.as_ref().map_err(Clone::clone)
}

/// The `/* ... */` blocks as (start, end) offsets, as upstream finds
/// them: a block opened at offset 0 is never closed (its start is falsy).
fn comment_blocks(content: &[u8]) -> Result<Vec<(usize, usize)>> {
    let re = pattern(&COMMENT_PATTERN)?;
    let mut blocks = Vec::new();
    let mut start: Option<usize> = None;
    let mut pos = 0;
    while let Some(groups) = re
        .captures_from(content, pos)
        .map_err(|e| Error::new(Class::PhpRuntime, e.0))?
    {
        let Some((s, e)) = groups[0] else { break };
        if &content[s..e] == b"/*" {
            start = Some(s);
        } else if let Some(open) = start.filter(|&open| open != 0) {
            blocks.push((open, s));
            start = None;
        }
        pos = e;
    }
    Ok(blocks)
}

impl AssetCompilerInterface for CssAssetUrlCompiler {
    fn compile(
        &self,
        content: &[u8],
        asset: &MappedAsset,
        asset_mapper: &dyn AssetMapperInterface,
    ) -> Result<Vec<u8>> {
        let comment_blocks = comment_blocks(content)?;
        let replaced = preg_replace_callback(pattern(&PATTERN)?, content, |subject, groups| {
            let whole = group(subject, groups, 0).unwrap_or_default();
            let match_pos = groups[0].map_or(0, |(s, _)| s);
            // ignore matches inside comments
            if let Some(&(_, end)) = comment_blocks.iter().find(|(start, _)| match_pos > *start)
                && match_pos < end
            {
                return Ok(whole.to_vec());
            }
            let (prefix, path, suffix) = match group(subject, groups, 1) {
                Some(prefix) => (
                    prefix,
                    group(subject, groups, 2).unwrap_or_default(),
                    group(subject, groups, 3).unwrap_or_default(),
                ),
                None => (
                    group(subject, groups, 4).unwrap_or_default(),
                    group(subject, groups, 5).unwrap_or_default(),
                    &b""[..],
                ),
            };

            let source_path = asset.source_path()?;
            let resolved_source_path = Path::join(&[
                &php2rs_compatibility_tools::value::path::dirname(source_path),
                path,
            ])?;
            let Some(dependent_asset) =
                asset_mapper.get_asset_from_source_path(&resolved_source_path)?
            else {
                let mut message = [
                    b"Unable to find asset \"".as_slice(),
                    path,
                    b"\" referenced in \"",
                    source_path,
                    b"\". The file \"",
                    &resolved_source_path,
                    b"\" ",
                ]
                .concat();
                if symfony_finder::fs::is_file(&resolved_source_path) {
                    message.extend_from_slice(
                        b"exists, but it is not in a mapped asset path. Add it to the \"paths\" config.",
                    );
                } else {
                    message.extend_from_slice(b"does not exist.");
                }
                handle_missing_import(
                    self.missing_import_mode,
                    self.logger.as_ref(),
                    message,
                    None,
                )?;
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
            Ok([prefix, b"\"", &relative_path, b"\"", suffix].concat())
        });
        match replaced {
            Ok(result) => result,
            Err(e) => Err(Error::new(Class::PhpRuntime, e.0)),
        }
    }

    fn supports(&self, asset: &MappedAsset) -> bool {
        asset.has_public_extension(b"css")
    }
}
