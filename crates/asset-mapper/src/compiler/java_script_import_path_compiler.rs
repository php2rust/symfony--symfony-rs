//! Port of Symfony\Component\AssetMapper\Compiler\JavaScriptImportPathCompiler.php:
//! finds the `import`s of JavaScript files, records them on the asset
//! and rewrites relative ones to the imported assets' public paths.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Compiler/JavaScriptImportPathCompiler.php

use std::fmt;
use std::sync::{Arc, LazyLock};

use php_pcre::Pcre;
use psr_log::LoggerInterface;
use symfony_filesystem::Path;

use super::parser::JavascriptSequenceParser;
use super::{AssetCompilerInterface, MissingImportMode, handle_missing_import};
use crate::asset_mapper_interface::AssetMapperInterface;
use crate::exception::{Class, Error, Result};
use crate::import_map::{ImportMapConfig, JavaScriptImport};
use crate::mapped_asset::MappedAsset;
use crate::php::{compile, group, preg_replace_callback};

/// `IMPORT_PATTERN`.
pub const IMPORT_PATTERN: &str = r#"/
        ^(?:\/\/.*)                     # Lines that start with comments
    |
        (?:
            \'(?:[^\'\\\n]|\\.)*+\'   # Strings enclosed in single quotes
        |
            "(?:[^"\\\n]|\\.)*+"      # Strings enclosed in double quotes
        )
    |
        (?:                            # Import statements (script captured)
            import\s*
                (?:
                    (?:\*\s*as\s+\w+|\s+[\w\s{},*]+)
                    \s*from\s*
                )?
        |
            export\s*
                (?:\*(?:\s*as\s+\w+)?|\{[^}]*+\})
                \s*from\s*
        |
            \bimport\(
        )
        \s*[\'"`](\.\/[^\'"`\n]++|(\.\.\/)*+[^\'"`\n]++)[\'"`]\s*[;\)]
    ?
/mxu"#;

static PATTERN: LazyLock<Result<Pcre>> = LazyLock::new(|| compile(IMPORT_PATTERN.as_bytes()));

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

    fn handle_missing_import(&self, message: Vec<u8>, previous: Option<Error>) -> Result<()> {
        handle_missing_import(
            self.missing_import_mode,
            self.logger.as_ref(),
            message,
            previous,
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
                    None,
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
        incomplete_on_circular(found)
    }

    fn find_asset_for_relative_import(
        &self,
        imported_module: &[u8],
        asset: &MappedAsset,
        asset_mapper: &dyn AssetMapperInterface,
    ) -> Result<Option<Arc<MappedAsset>>> {
        let source_path = asset.source_path()?;
        let resolved_source_path =
            Path::join(&[&php_value::path::dirname(source_path), imported_module])?;

        if let Some(dependent_asset) =
            incomplete_on_circular(asset_mapper.get_asset_from_source_path(&resolved_source_path))?
        {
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
        self.handle_missing_import(message, None)?;
        Ok(None)
    }
}

/// `catch (CircularAssetsException $e) { return $e->getIncompleteMappedAsset(); }`.
fn incomplete_on_circular(
    found: Result<Option<Arc<MappedAsset>>>,
) -> Result<Option<Arc<MappedAsset>>> {
    match found {
        Err(e) if e.class() == Class::CircularAssets => {
            Ok(e.incomplete_mapped_asset().map(Arc::clone))
        }
        other => other,
    }
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// `str_replace($search, $replace, $subject)`.
fn str_replace(search: &[u8], replace: &[u8], subject: &[u8]) -> Vec<u8> {
    if search.is_empty() {
        return subject.to_vec();
    }
    let mut out = Vec::with_capacity(subject.len());
    let mut at = 0;
    while at < subject.len() {
        if subject[at..].starts_with(search) {
            out.extend_from_slice(replace);
            at += search.len();
        } else {
            out.push(subject[at]);
            at += 1;
        }
    }
    out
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
        let mut js_parser = JavascriptSequenceParser::new(content);
        let re = PATTERN.as_ref().map_err(Clone::clone)?;
        let replaced = preg_replace_callback(re, content, |subject, groups| {
            let full_import_string = group(subject, groups, 0).unwrap_or_default();
            js_parser.parse_until(groups[0].map_or(0, |(s, _)| s))?;
            if !js_parser.is_executable() {
                return Ok(full_import_string.to_vec());
            }
            // the comment and string branches capture nothing
            let imported_module = group(subject, groups, 1).unwrap_or_default();

            // absolute paths are not supported: ignored
            if imported_module.starts_with(b"/") {
                return Ok(full_import_string.to_vec());
            }

            let is_relative_import = imported_module.starts_with(b".");
            let dependent_asset = if is_relative_import {
                self.find_asset_for_relative_import(imported_module, asset, asset_mapper)?
            } else {
                // URL or /absolute imports also go here, and are ignored
                self.find_asset_for_bare_import(imported_module, asset, asset_mapper)?
            };
            let Some(dependent_asset) = dependent_asset else {
                return Ok(full_import_string.to_vec());
            };

            // ignore a self-referencing import
            if dependent_asset.logical_path == asset.logical_path {
                return Ok(full_import_string.to_vec());
            }

            // a JavaScript import: relative imports join the importmap,
            // and all give the importmap's preloads
            let is_lazy = contains(full_import_string, b"import(");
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
                .lazy(is_lazy)
                .implicit(add_to_import_map),
            );

            if !add_to_import_map {
                // only (potentially) adjust for automatic relative imports
                return Ok(full_import_string.to_vec());
            }

            // the public files may have moved relative to each other
            let relative_import_path = Path::make_relative(
                dependent_asset.public_path_without_digest()?,
                &php_value::path::dirname(asset.public_path_without_digest()?),
            )?;
            let relative_import_path = make_relative_for_java_script(relative_import_path);
            Ok(str_replace(
                imported_module,
                &relative_import_path,
                full_import_string,
            ))
        });
        match replaced {
            Ok(result) => result,
            Err(e) => Err(Error::new(
                Class::Runtime,
                [
                    b"Failed to compile JavaScript import paths in \"".as_slice(),
                    asset.source_path().unwrap_or_default(),
                    b"\". Error: \"",
                    e.0.as_bytes(),
                    b"\".",
                ]
                .concat(),
            )),
        }
    }

    fn supports(&self, asset: &MappedAsset) -> bool {
        asset.has_public_extension(b"js")
    }
}
