//! Port of Symfony\Component\AssetMapper\ImportMap\ImportMapGenerator.php:
//! the data that the importmap and its preloads are written from.
//!
//! The importmap data is a PHP array (`array<string, array{path, type,
//! preload?}>`), the same as the compiled `importmap.json` that
//! [`CompiledAssetMapperConfig::load_config`] gives back. Upstream types
//! the constructor with the `ImportMapConfigReader` class; its tests stub
//! that class, so here it is the [`ImportMapConfig`] trait.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper ImportMap/ImportMapGenerator.php

use std::collections::{HashSet, VecDeque};
use std::fmt;
use std::sync::Arc;

use php_value::{Key, PhpArray, PhpString, Value};

use super::{ImportMapConfig, ImportMapEntry, ImportMapType};
use crate::exception::{Class, Error, Result};
use crate::{AssetMapperInterface, CompiledAssetMapperConfig, MappedAsset};

/// `ImportMapGenerator::IMPORT_MAP_CACHE_FILENAME`.
pub const IMPORT_MAP_CACHE_FILENAME: &str = "importmap.json";

/// `sprintf(ImportMapGenerator::ENTRYPOINT_CACHE_FILENAME_PATTERN,
/// $entrypointName)`: `entrypoint.%s.json`.
pub fn entrypoint_cache_filename(entrypoint_name: &[u8]) -> Vec<u8> {
    [b"entrypoint.", entrypoint_name, b".json"].concat()
}

/// `class ImportMapGenerator`.
pub struct ImportMapGenerator {
    asset_mapper: Arc<dyn AssetMapperInterface>,
    compiled_config_reader: Arc<dyn CompiledAssetMapperConfig>,
    import_map_config_reader: Arc<dyn ImportMapConfig>,
}

impl fmt::Debug for ImportMapGenerator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImportMapGenerator").finish_non_exhaustive()
    }
}

impl ImportMapGenerator {
    /// `new ImportMapGenerator($assetMapper, $compiledConfigReader,
    /// $importMapConfigReader)`.
    pub fn new(
        asset_mapper: Arc<dyn AssetMapperInterface>,
        compiled_config_reader: Arc<dyn CompiledAssetMapperConfig>,
        import_map_config_reader: Arc<dyn ImportMapConfig>,
    ) -> Self {
        Self {
            asset_mapper,
            compiled_config_reader,
            import_map_config_reader,
        }
    }

    /// `getEntrypointNames()`: the import names of the root entries that
    /// are entrypoints.
    pub fn get_entrypoint_names(&self) -> Result<Vec<Vec<u8>>> {
        let root_entries = self.import_map_config_reader.get_entries()?;
        Ok(root_entries
            .iter()
            .filter(|entry| entry.is_entrypoint)
            .map(|entry| entry.import_name.clone())
            .collect())
    }

    /// `getImportMapData($entrypointNames)`: the raw importmap data, the
    /// rendered entrypoints and their eager imports first, each with
    /// `preload => true`.
    pub fn get_import_map_data(&self, entrypoint_names: &[&[u8]]) -> Result<PhpArray> {
        let mut raw_import_map_data = self.get_raw_import_map_data()?;
        let mut final_import_map_data = PhpArray::new();
        for &entrypoint_name in entrypoint_names {
            let entrypoint_imports = self.find_eager_entrypoint_imports(entrypoint_name)?;
            // Entrypoint modules must be preloaded before their dependencies
            let entrypoint = Key::from_bytes(entrypoint_name);
            let imports = entrypoint_imports
                .values()
                .map(|import| key_of(import, "findEagerEntrypointImports"))
                .collect::<Result<Vec<_>>>()?;
            for import in std::iter::once(entrypoint).chain(imports) {
                if final_import_map_data.contains_key(&import) {
                    continue;
                }

                // Missing dependency - rely on browser or compilers to warn
                let Some(mut data) = raw_import_map_data.remove(&import) else {
                    continue;
                };
                if let Value::Array(fields) = &mut data {
                    fields.insert(Key::from_bytes(b"preload"), Value::Bool(true));
                } else {
                    return Err(Error::new(
                        Class::PhpError,
                        "Cannot use a scalar value as an array",
                    ));
                }
                final_import_map_data.insert(import, data);
            }
        }

        array_merge(&final_import_map_data, &raw_import_map_data)
    }

    /// `getRawImportMapData()`: `path` (the public path) and `type` of
    /// each root entry and of each entry its JavaScript adds implicitly;
    /// or the compiled `importmap.json`.
    pub fn get_raw_import_map_data(&self) -> Result<PhpArray> {
        if self
            .compiled_config_reader
            .config_exists(IMPORT_MAP_CACHE_FILENAME.as_bytes())
        {
            let config = self
                .compiled_config_reader
                .load_config(IMPORT_MAP_CACHE_FILENAME.as_bytes())?;
            return array_return(config, "getRawImportMapData");
        }

        let mut all_entries: Vec<ImportMapEntry> = Vec::new();
        let mut expanded_entries = HashSet::new();
        for root_entry in self.import_map_config_reader.get_entries()?.iter() {
            set_entry(&mut all_entries, root_entry.clone());
            self.add_implicit_entries(root_entry, &mut all_entries, &mut expanded_entries)?;
        }

        let mut raw_import_map_data = PhpArray::new();
        for entry in &all_entries {
            let Some(asset) = self.find_asset(&entry.path)? else {
                return Err(create_missing_import_map_asset_exception(entry));
            };

            let mut data = PhpArray::new();
            data.insert(
                Key::from_bytes(b"path"),
                Value::from(PhpString::from(asset.public_path()?.to_vec())),
            );
            data.insert(Key::from_bytes(b"type"), Value::from(entry.r#type.value()));
            raw_import_map_data.insert(Key::from_bytes(&entry.import_name), Value::Array(data));
        }

        Ok(raw_import_map_data)
    }

    /// `findEagerEntrypointImports($entryName)`: the import names of the
    /// non-lazy modules in the entrypoint's import chain; or the compiled
    /// `entrypoint.<name>.json`.
    pub fn find_eager_entrypoint_imports(&self, entry_name: &[u8]) -> Result<PhpArray> {
        let cache_filename = entrypoint_cache_filename(entry_name);
        if self.compiled_config_reader.config_exists(&cache_filename) {
            let config = self.compiled_config_reader.load_config(&cache_filename)?;
            return array_return(config, "findEagerEntrypointImports");
        }

        let name = String::from_utf8_lossy(entry_name);
        let root_import_entries = self.import_map_config_reader.get_entries()?;
        let Ok(entry) = root_import_entries.get(entry_name) else {
            return Err(Error::new(
                Class::InvalidArgument,
                format!(r#"The entrypoint "{name}" does not exist in "importmap.php"."#),
            ));
        };

        if !entry.is_entrypoint {
            return Err(Error::new(
                Class::InvalidArgument,
                format!(
                    r#"The entrypoint "{name}" is not an entry point in "importmap.php". Set "entrypoint" => true to make it available as an entrypoint."#
                ),
            ));
        }

        if entry.is_remote_package() {
            return Err(Error::new(
                Class::InvalidArgument,
                format!(
                    r#"The entrypoint "{name}" is a remote package and cannot be used as an entrypoint."#
                ),
            ));
        }

        let Some(asset) = self.find_asset(&entry.path)? else {
            return Err(Error::new(
                Class::InvalidArgument,
                format!(
                    r#"The path "{}" of the entrypoint "{name}" mentioned in "importmap.php" cannot be found in any asset map paths."#,
                    String::from_utf8_lossy(&entry.path)
                ),
            ));
        };

        Ok(PhpArray::list(
            self.find_eager_imports(asset)?
                .into_iter()
                .map(|name| Value::from(PhpString::from(name))),
        ))
    }

    /// `addImplicitEntries($entry, $currentImportEntries,
    /// &$expandedEntries)`: adds the entries the JavaScript of `entry`
    /// imports, recursively.
    fn add_implicit_entries(
        &self,
        entry: &ImportMapEntry,
        current_import_entries: &mut Vec<ImportMapEntry>,
        expanded_entries: &mut HashSet<Key>,
    ) -> Result<()> {
        // only process import dependencies for JS files
        if entry.r#type != ImportMapType::Js {
            return Ok(());
        }

        if !expanded_entries.insert(Key::from_bytes(&entry.import_name)) {
            return Ok(());
        }

        let Some(asset) = self.find_asset(&entry.path)? else {
            // should only be possible at this point for root importmap.php entries
            return Err(create_missing_import_map_asset_exception(entry));
        };

        for java_script_import in asset.java_script_imports() {
            let import_name = &java_script_import.import_name;

            if find_entry(current_import_entries, import_name).is_some() {
                // entry already exists
                continue;
            }

            // check if this import requires an automatic importmap entry
            let next_entry = if java_script_import.add_implicitly_to_import_map {
                let Some(imported_asset) = self
                    .asset_mapper
                    .get_asset(&java_script_import.asset_logical_path)?
                else {
                    // should not happen at this point, unless something added a bogus JavaScriptImport to this asset
                    return Err(Error::new(
                        Class::Logic,
                        format!(
                            r#"Cannot find imported JavaScript asset "{}" in asset mapper."#,
                            String::from_utf8_lossy(&java_script_import.asset_logical_path)
                        ),
                    ));
                };

                let next_entry = ImportMapEntry::create_local(
                    import_name.clone(),
                    ImportMapType::try_from_value(imported_asset.public_extension()?)
                        .unwrap_or(ImportMapType::Js),
                    imported_asset.logical_path.clone(),
                    false,
                );

                set_entry(current_import_entries, next_entry.clone());
                Some(next_entry)
            } else {
                self.import_map_config_reader
                    .find_root_import_map_entry(import_name)?
            };

            // unless there was some missing importmap entry, recurse
            if let Some(next_entry) = next_entry {
                self.add_implicit_entries(&next_entry, current_import_entries, expanded_entries)?;
            }
        }

        Ok(())
    }

    /// `findAsset($path)`: by logical path, else by filesystem path
    /// (relative to `importmap.php` or absolute).
    fn find_asset(&self, path: &[u8]) -> Result<Option<Arc<MappedAsset>>> {
        if let Some(asset) = self.asset_mapper.get_asset(path)? {
            return Ok(Some(asset));
        }

        let source_path = self
            .import_map_config_reader
            .convert_path_to_filesystem_path(path)?;
        self.asset_mapper.get_asset_from_source_path(&source_path)
    }

    /// `findEagerImports($asset)`: the deduplicated import names of the
    /// non-lazy modules `asset` imports, breadth first.
    fn find_eager_imports(&self, asset: Arc<MappedAsset>) -> Result<Vec<Vec<u8>>> {
        let mut dependencies: Vec<Vec<u8>> = Vec::new();
        let mut seen = HashSet::new();
        let mut queue = VecDeque::from([asset]);

        while let Some(asset) = queue.pop_front() {
            for java_script_import in asset.java_script_imports() {
                if java_script_import.is_lazy {
                    continue;
                }
                if !seen.insert(Key::from_bytes(&java_script_import.import_name)) {
                    continue;
                }
                dependencies.push(java_script_import.import_name.clone());

                // Follow its imports!
                let Some(java_script_asset) = self
                    .asset_mapper
                    .get_asset(&java_script_import.asset_logical_path)?
                else {
                    // should not happen at this point, unless something added a bogus JavaScriptImport to this asset
                    return Err(Error::new(
                        Class::Logic,
                        format!(
                            r#"Cannot find JavaScript asset "{}" (imported in "{}") in asset mapper."#,
                            String::from_utf8_lossy(&java_script_import.asset_logical_path),
                            String::from_utf8_lossy(&asset.logical_path)
                        ),
                    ));
                };
                queue.push_back(java_script_asset);
            }
        }

        Ok(dependencies)
    }
}

/// `createMissingImportMapAssetException($entry)`.
fn create_missing_import_map_asset_exception(entry: &ImportMapEntry) -> Error {
    let import_name = String::from_utf8_lossy(&entry.import_name);
    let path = String::from_utf8_lossy(&entry.path);
    if entry.is_remote_package() {
        if !symfony_finder::fs::is_file(&entry.path) {
            return Error::new(
                Class::Logic,
                format!(
                    r#"The "{import_name}" vendor asset is missing. Try running the "importmap:install" command."#
                ),
            );
        }

        return Error::new(
            Class::Logic,
            format!(
                r#"The "{import_name}" vendor file exists locally ({path}), but cannot be found in any asset map paths. Be sure the assets vendor directory is an asset mapper path."#
            ),
        );
    }

    Error::new(
        Class::Logic,
        format!(r#"The asset "{path}" cannot be found in any asset map paths."#),
    )
}

/// The position of the entry named `import_name` (`isset($entries[$name])`:
/// keys compare as PHP array keys).
fn find_entry(entries: &[ImportMapEntry], import_name: &[u8]) -> Option<usize> {
    let key = Key::from_bytes(import_name);
    entries
        .iter()
        .position(|entry| Key::from_bytes(&entry.import_name) == key)
}

/// `$entries[$entry->importName] = $entry`: replaces in place, or appends.
fn set_entry(entries: &mut Vec<ImportMapEntry>, entry: ImportMapEntry) {
    match find_entry(entries, &entry.import_name) {
        Some(position) => {
            if let Some(slot) = entries.get_mut(position) {
                *slot = entry;
            }
        }
        None => entries.push(entry),
    }
}

/// An import name as an array key. A compiled entrypoint file holds
/// strings; another value is refused, as PHP refuses it as a key.
fn key_of(value: &Value, method: &str) -> Result<Key> {
    match value {
        Value::String(name) => Ok(Key::from_bytes(name.as_bytes())),
        Value::Int(index) => Ok(Key::Int(*index)),
        _ => Err(Error::new(
            Class::Unsupported,
            format!("{method}() returned an import name that is not a string"),
        )),
    }
}

/// The `array` return type of `method`: a decoded JSON file that is not
/// an array is a `TypeError`.
fn array_return(value: Value, method: &str) -> Result<PhpArray> {
    match value {
        Value::Array(array) => Ok(array),
        other => Err(Error::new(
            Class::PhpError,
            format!(
                "Symfony\\Component\\AssetMapper\\ImportMap\\ImportMapGenerator::{method}(): Return value must be of type array, {} returned",
                debug_type(&other)
            ),
        )),
    }
}

/// `array_merge($first, $second)`: string keys of `second` replace or
/// append, integer keys append with a new index.
fn array_merge(first: &PhpArray, second: &PhpArray) -> Result<PhpArray> {
    let mut merged = PhpArray::new();
    for (key, value) in first.iter().chain(second.iter()) {
        match key {
            Key::Int(_) => {
                merged.push(value.clone()).map_err(|_| {
                    Error::new(
                        Class::PhpError,
                        "Cannot add element to the array as the next element is already occupied",
                    )
                })?;
            }
            Key::Str(_) => merged.insert(key.clone(), value.clone()),
        }
    }
    Ok(merged)
}

/// `get_debug_type($value)` for a decoded JSON value.
fn debug_type(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::Int(_) => "int",
        Value::Float(_) => "float",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
        Value::Resource(_) => "resource",
    }
}
