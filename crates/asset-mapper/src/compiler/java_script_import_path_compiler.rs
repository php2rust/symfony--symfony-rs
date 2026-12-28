//! Port of Symfony\Component\AssetMapper\Compiler\JavaScriptImportPathCompiler.php:
//! finds the `import`s of JavaScript files, records them on the asset
//! and rewrites relative ones to the imported assets' public paths.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Compiler/JavaScriptImportPathCompiler.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::path::{dirname, realpath};
use psr_log::LoggerInterface;
use symfony_filesystem::Path;

use super::parser::JavaScriptImportScanner;
use super::{AssetCompilerInterface, MissingImportMode, handle_missing_import};
use crate::asset_mapper_interface::AssetMapperInterface;
use crate::exception::{Class, Result};
use crate::import_map::{ImportMapConfig, JavaScriptImport};
use crate::mapped_asset::MappedAsset;

/// `final class JavaScriptImportPathCompiler`.
pub struct JavaScriptImportPathCompiler {
    import_map_config_reader: Arc<dyn ImportMapConfig>,
    missing_import_mode: MissingImportMode,
    logger: Option<Arc<dyn LoggerInterface>>,
}

impl fmt::Debug for JavaScriptImportPathCompiler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("JavaScriptImportPathCompiler")
            .field("missing_import_mode", &self.missing_import_mode)
            .finish_non_exhaustive()
    }
}

impl JavaScriptImportPathCompiler {
    /// `new JavaScriptImportPathCompiler($importMapConfigReader,
    /// $missingImportMode, $logger)`.
    pub fn new(
        import_map_config_reader: Arc<dyn ImportMapConfig>,
        missing_import_mode: MissingImportMode,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            import_map_config_reader,
            missing_import_mode,
            logger,
        }
    }

    fn handle_missing_import(&self, message: Vec<u8>) -> Result<()> {
        handle_missing_import(
            self.missing_import_mode,
            self.logger.as_ref(),
            message,
            None,
        )
    }

    fn find_asset_for_bare_import(
        &self,
        imported_module: &[u8],
        asset: &MappedAsset,
        asset_mapper: &dyn AssetMapperInterface,
    ) -> Result<Option<Arc<MappedAsset>>> {
        let Some(import_map_entry) = self
            .import_map_config_reader
            .find_root_import_map_entry(imported_module)?
        else {
            // A bare name may resolve to a URL at run time, so no warning
            // in general; but the browser loads a CSS or JSON module by
            // bare name only through an importmap entry.
            let lower = imported_module.to_ascii_lowercase();
            if !asset.is_vendor
                && !contains(imported_module, b"://")
                && (lower.ends_with(b".css") || lower.ends_with(b".json"))
            {
                self.handle_missing_import(
                    [
                        b"Unable to find asset \"".as_slice(),
                        imported_module,
                        b"\" imported from \"",
                        asset.source_path()?,
                        b"\". Add it to \"importmap.php\", e.g. via the \"importmap:require\" command.",
                    ]
                    .concat(),
                )?;
            }
            return Ok(None);
        };

        let found = (|| {
            if let Some(dependent_asset) = asset_mapper.get_asset(&import_map_entry.path)? {
                return Ok(Some(dependent_asset));
            }
            asset_mapper.get_asset_from_source_path(
                &self
                    .import_map_config_reader
                    .convert_path_to_filesystem_path(&import_map_entry.path)?,
            )
        })();
        incomplete_on_circular(found, |dependent_asset| {
            Ok(dependent_asset.logical_path == import_map_entry.path
                || is_same_file(
                    dependent_asset.source_path()?,
                    &self
                        .import_map_config_reader
                        .convert_path_to_filesystem_path(&import_map_entry.path)?,
                ))
        })
    }

    fn find_asset_for_relative_import(
        &self,
        imported_module: &[u8],
        asset: &MappedAsset,
        asset_mapper: &dyn AssetMapperInterface,
    ) -> Result<Option<Arc<MappedAsset>>> {
        let source_path = asset.source_path()?;
        let resolved_source_path = Path::join(&[&dirname(source_path), imported_module])?;

        let found = asset_mapper.get_asset_from_source_path(&resolved_source_path);
        if let Some(dependent_asset) = incomplete_on_circular(found, |dependent_asset| {
            Ok(is_same_file(
                dependent_asset.source_path()?,
                &resolved_source_path,
            ))
        })? {
            return Ok(Some(dependent_asset));
        }

        // avoid warning about vendor imports - these are often comments
        if asset.is_vendor {
            return Ok(None);
        }

        let mut message = [
            b"Unable to find asset \"".as_slice(),
            imported_module,
            b"\" imported from \"",
            source_path,
            b"\".",
        ]
        .concat();
        if symfony_finder::fs::is_file(&resolved_source_path) {
            message.extend_from_slice(
                &[
                    b"The file \"".as_slice(),
                    &resolved_source_path,
                    b"\" exists, but it is not in a mapped asset path. Add it to the \"paths\" config.",
                ]
                .concat(),
            );
        } else {
            let with_js = [resolved_source_path.as_slice(), b".js"].concat();
            match asset_mapper.get_asset_from_source_path(&with_js) {
                Ok(Some(_)) => message.extend_from_slice(
                    &[
                        b" Try adding \".js\" to the end of the import - i.e. \"".as_slice(),
                        imported_module,
                        b".js\".",
                    ]
                    .concat(),
                ),
                Ok(None) => {}
                // avoid a circular error from self-referencing import
                // comments
                Err(e) if e.class() == Class::CircularAssets => {}
                Err(e) => return Err(e),
            }
        }
        self.handle_missing_import(message)?;
        Ok(None)
    }
}

/// `catch (CircularAssetsException $exception)`: the incomplete asset when
/// it is the imported one. A circular reference found while compiling a
/// dependency of the imported asset is an error.
fn incomplete_on_circular(
    found: Result<Option<Arc<MappedAsset>>>,
    is_imported: impl Fn(&MappedAsset) -> Result<bool>,
) -> Result<Option<Arc<MappedAsset>>> {
    match found {
        Err(e) if e.class() == Class::CircularAssets => match e.incomplete_mapped_asset() {
            Some(asset) if is_imported(asset)? => Ok(Some(Arc::clone(asset))),
            _ => Err(e),
        },
        other => other,
    }
}

/// `isSameFile($path1, $path2)`.
fn is_same_file(path1: &[u8], path2: &[u8]) -> bool {
    path1 == path2 || realpath(path1).is_some_and(|real_path| Some(real_path) == realpath(path2))
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// `makeRelativeForJavaScript($path)`.
fn make_relative_for_java_script(path: Vec<u8>) -> Vec<u8> {
    if path.starts_with(b"../") {
        return path;
    }
    [b"./".as_slice(), &path].concat()
}

impl AssetCompilerInterface for JavaScriptImportPathCompiler {
    fn compile(
        &self,
        content: &[u8],
        asset: &MappedAsset,
        asset_mapper: &dyn AssetMapperInterface,
    ) -> Result<Vec<u8>> {
        let mut compiled = Vec::with_capacity(content.len());
        let mut copied = 0;

        for import in JavaScriptImportScanner::scan(content) {
            let imported_module = import.text;
            // absolute paths are not supported: ignored
            if imported_module.is_empty() || imported_module.starts_with(b"/") {
                continue;
            }

            let is_relative_import = imported_module.starts_with(b".");
            let dependent_asset = if is_relative_import {
                self.find_asset_for_relative_import(imported_module, asset, asset_mapper)?
            } else {
                // URL or /absolute imports also go here, and are ignored
                self.find_asset_for_bare_import(imported_module, asset, asset_mapper)?
            };
            // ignore a self-referencing import
            let Some(dependent_asset) =
                dependent_asset.filter(|found| found.logical_path != asset.logical_path)
            else {
                continue;
            };

            // a JavaScript import: relative imports join the importmap,
            // and all give the importmap's preloads
            let add_to_import_map = is_relative_import;
            let import_name = if add_to_import_map {
                dependent_asset.public_path_without_digest()?.to_vec()
            } else {
                imported_module.to_vec()
            };
            asset.add_java_script_import(
                JavaScriptImport::new(
                    import_name,
                    dependent_asset.logical_path.clone(),
                    dependent_asset.source_path()?.to_vec(),
                )
                .lazy(import.is_dynamic)
                .implicit(add_to_import_map),
            );

            if !add_to_import_map {
                // only (potentially) adjust for automatic relative imports
                continue;
            }

            // the public files may have moved relative to each other
            let relative_import_path = Path::make_relative(
                dependent_asset.public_path_without_digest()?,
                &dirname(asset.public_path_without_digest()?),
            )?;
            compiled.extend_from_slice(&content[copied..import.offset]);
            compiled.extend_from_slice(&make_relative_for_java_script(relative_import_path));
            copied = import.offset + imported_module.len();
        }

        compiled.extend_from_slice(&content[copied..]);
        Ok(compiled)
    }

    fn supports(&self, asset: &MappedAsset) -> bool {
        asset.has_public_extension(b"js")
    }
}
