//! Port of Symfony\Component\AssetMapper\ImportMap\ImportMapGenerator.php:
//! the data that the importmap and its preloads are written from.
//!
//! The importmap data is a PHP array (`array<string, array{path, type,
//! preload?}>`), the same as the compiled `importmap.json` that
//! [`CompiledAssetMapperConfig::load_config`] gives back. Upstream types
//! the constructor with the `ImportMapConfigReader` class; its tests stub
//! that class, so here it is the [`ImportMapConfig`] trait.
//!
//! PHP keeps the last result of `getImportMapData()` for each set of
//! entrypoints and gives it again while its inputs are the same; the port
//! builds it on each call.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper ImportMap/ImportMapGenerator.php

use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::hash::{Output, hash};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use psr_log::LoggerInterface;
use symfony_filesystem::Filesystem;

use super::{ImportMapConfig, ImportMapEntry, ImportMapType};
use crate::console_invocation::console_command;
use crate::exception::{Class, Error, Result};
use crate::php::debug_type;
use crate::{AssetMapperInterface, CompiledAssetMapperConfig, MappedAsset};

/// `ImportMapGenerator::IMPORT_MAP_CACHE_FILENAME`.
pub const IMPORT_MAP_CACHE_FILENAME: &str = "importmap.json";

/// `sprintf(ImportMapGenerator::ENTRYPOINT_CACHE_FILENAME_PATTERN,
/// $entrypointName)`: `entrypoint.%s.json`.
pub fn entrypoint_cache_filename(entrypoint_name: &[u8]) -> Vec<u8> {
    [b"entrypoint.", entrypoint_name, b".json"].concat()
}

/// `sprintf(ImportMapGenerator::ENTRYPOINT_REACHABLE_CACHE_FILENAME_PATTERN,
/// $entrypointName)`: `entrypoint.reachable.%s.json`.
pub fn entrypoint_reachable_cache_filename(entrypoint_name: &[u8]) -> Vec<u8> {
    [b"entrypoint.reachable.", entrypoint_name, b".json"].concat()
}

/// `ImportMapGenerator::ENTRIES_ALL`.
pub const ENTRIES_ALL: &str = "all";
/// `ImportMapGenerator::ENTRIES_REACHABLE`.
pub const ENTRIES_REACHABLE: &str = "reachable";

const INTEGRITY_HASH_ALGORITHMS: [&str; 3] = ["sha256", "sha384", "sha512"];

/// `class ImportMapGenerator`.
pub struct ImportMapGenerator {
    asset_mapper: Arc<dyn AssetMapperInterface>,
    compiled_config_reader: Arc<dyn CompiledAssetMapperConfig>,
    import_map_config_reader: Arc<dyn ImportMapConfig>,
    integrity_hash_algorithms: Vec<String>,
    limited_to_reachable_entries: bool,
    logger: Option<Arc<dyn LoggerInterface>>,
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
            integrity_hash_algorithms: Vec::new(),
            limited_to_reachable_entries: false,
            logger: None,
        }
    }

    /// The constructor's `$integrityHashAlgorithms` (none by default),
    /// `$entries` ([`ENTRIES_ALL`] by default) and `$logger`.
    pub fn with_options(
        mut self,
        integrity_hash_algorithms: Vec<String>,
        entries: &str,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Result<Self> {
        let unsupported: Vec<&str> = integrity_hash_algorithms
            .iter()
            .map(String::as_str)
            .filter(|algorithm| !INTEGRITY_HASH_ALGORITHMS.contains(algorithm))
            .collect();
        if !unsupported.is_empty() {
            return Err(Error::new(
                Class::Logic,
                format!(
                    r#"Unsupported integrity hash algorithm "{}". Supported ones are "{}"."#,
                    unsupported.join(r#"", ""#),
                    INTEGRITY_HASH_ALGORITHMS.join(r#"", ""#)
                ),
            ));
        }

        if entries != ENTRIES_ALL && entries != ENTRIES_REACHABLE {
            return Err(Error::new(
                Class::Logic,
                format!(
                    r#"Unsupported import map entries "{entries}". Supported ones are "{ENTRIES_ALL}" and "{ENTRIES_REACHABLE}"."#
                ),
            ));
        }

        self.integrity_hash_algorithms = integrity_hash_algorithms;
        self.limited_to_reachable_entries = entries == ENTRIES_REACHABLE;
        self.logger = logger;
        Ok(self)
    }

    /// `isLimitedToReachableEntries()`.
    pub fn is_limited_to_reachable_entries(&self) -> bool {
        self.limited_to_reachable_entries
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

    /// `getImportMapData($entrypointNames, $polyfillImportName)`: the raw
    /// importmap data, the rendered entrypoints and their eager imports
    /// first, each with `preload => true`. Limited to the reachable
    /// entries, the polyfill's is kept too.
    pub fn get_import_map_data(
        &self,
        entrypoint_names: &[&[u8]],
        polyfill_import_name: Option<&[u8]>,
    ) -> Result<PhpArray> {
        if let Some(logger) = &self.logger
            && !self
                .compiled_config_reader
                .config_exists(IMPORT_MAP_CACHE_FILENAME.as_bytes())
        {
            logger.warning(
                r#"The import map is computed on each request because "{file}" was not found. Run "asset-map:compile" when deploying, and deploy the files it generates with the application."#,
                psr_log::context([("file", IMPORT_MAP_CACHE_FILENAME)]),
            );
        }

        let mut raw_import_map_data = self.get_raw_import_map_data()?;
        let eager_imports = entrypoint_names
            .iter()
            .map(|name| self.find_eager_entrypoint_imports(name))
            .collect::<Result<Vec<_>>>()?;
        let mut reachable = HashSet::new();
        if self.limited_to_reachable_entries {
            reachable.extend(polyfill_import_name.map(Key::from_bytes));
            for name in entrypoint_names {
                for import in self.find_reachable_entrypoint_imports(name)?.values() {
                    reachable.insert(key_of(import, "findReachableEntrypointImports")?);
                }
            }
        }

        let mut final_import_map_data = PhpArray::new();
        for (&entrypoint_name, entrypoint_imports) in entrypoint_names.iter().zip(eager_imports) {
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

        if self.limited_to_reachable_entries {
            raw_import_map_data = raw_import_map_data
                .iter()
                .filter(|(import, _)| reachable.contains(*import))
                .map(|(import, data)| (import.clone(), data.clone()))
                .collect();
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
        let mut resolved_assets = HashMap::new();
        for root_entry in self.import_map_config_reader.get_entries()?.iter() {
            set_entry(&mut all_entries, root_entry.clone());
            self.add_implicit_entries(root_entry, &mut all_entries, &mut resolved_assets)?;
        }

        let mut raw_import_map_data = PhpArray::new();
        for entry in &all_entries {
            let asset = match resolved_assets.get(&Key::from_bytes(&entry.import_name)) {
                Some(asset) => Some(Arc::clone(asset)),
                None => self.find_asset(&entry.path)?,
            };
            let Some(asset) = asset else {
                return Err(create_missing_import_map_asset_exception(entry));
            };

            let mut data = PhpArray::new();
            data.insert(
                Key::from_bytes(b"path"),
                Value::from(PhpString::from(asset.public_path()?.to_vec())),
            );
            data.insert(Key::from_bytes(b"type"), Value::from(entry.r#type.value()));
            if let Some(integrity) = self.get_integrity(&asset)? {
                data.insert(Key::from_bytes(b"integrity"), Value::from(integrity));
            }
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

        self.find_imports(self.get_entrypoint_asset(entry_name)?, false)
    }

    /// `findReachableEntrypointImports($entryName)`: the import names of
    /// all the modules in the entrypoint's import chain, the lazy ones
    /// included; or the compiled `entrypoint.reachable.<name>.json`.
    pub fn find_reachable_entrypoint_imports(&self, entry_name: &[u8]) -> Result<PhpArray> {
        let cache_filename = entrypoint_reachable_cache_filename(entry_name);
        if self.compiled_config_reader.config_exists(&cache_filename) {
            let config = self.compiled_config_reader.load_config(&cache_filename)?;
            return array_return(config, "findReachableEntrypointImports");
        }

        self.find_imports(self.get_entrypoint_asset(entry_name)?, true)
    }

    /// `getEntrypointAsset($entryName)`.
    fn get_entrypoint_asset(&self, entry_name: &[u8]) -> Result<Arc<MappedAsset>> {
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

        Ok(asset)
    }

    /// `getIntegrity($asset)`: the subresource integrity of an asset that
    /// lands in the import map.
    fn get_integrity(&self, asset: &MappedAsset) -> Result<Option<String>> {
        if self.integrity_hash_algorithms.is_empty() {
            return Ok(None);
        }
        let read;
        let content = if let Some(content) = &asset.content {
            content
        } else {
            read = Filesystem::new().read_file(asset.source_path()?)?;
            &read
        };
        let hashes = self
            .integrity_hash_algorithms
            .iter()
            .map(|algorithm| {
                let hash = hash(algorithm.as_bytes(), content, Output::Binary)
                    .map_err(|e| Error::new(Class::PhpError, e.message.as_bytes().to_vec()))?;
                let encoded = php2rs_compatibility_tools::value::base64::encode(hash.as_bytes());
                Ok(format!("{algorithm}-{encoded}"))
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Some(hashes.join(" ")))
    }

    /// `addImplicitEntries($entry, $currentImportEntries,
    /// &$resolvedAssets)`: adds the entries the JavaScript of `entry`
    /// imports, recursively; `resolved_assets` gets the asset of each
    /// expanded entry.
    fn add_implicit_entries(
        &self,
        entry: &ImportMapEntry,
        current_import_entries: &mut Vec<ImportMapEntry>,
        resolved_assets: &mut HashMap<Key, Arc<MappedAsset>>,
    ) -> Result<()> {
        // only process import dependencies for JS files
        if entry.r#type != ImportMapType::Js {
            return Ok(());
        }

        let import_key = Key::from_bytes(&entry.import_name);
        if resolved_assets.contains_key(&import_key) {
            return Ok(());
        }

        let Some(asset) = self.find_asset(&entry.path)? else {
            // should only be possible at this point for root importmap.php entries
            return Err(create_missing_import_map_asset_exception(entry));
        };
        resolved_assets.insert(import_key, Arc::clone(&asset));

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
                self.add_implicit_entries(&next_entry, current_import_entries, resolved_assets)?;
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

    /// `findImports($asset, $includeLazy)`: the deduplicated import names
    /// of the modules `asset` imports, breadth first.
    fn find_imports(&self, asset: Arc<MappedAsset>, include_lazy: bool) -> Result<PhpArray> {
        let mut dependencies: Vec<Value> = Vec::new();
        let mut seen = HashSet::new();
        let mut queue = VecDeque::from([asset]);

        while let Some(asset) = queue.pop_front() {
            for java_script_import in asset.java_script_imports() {
                if !include_lazy && java_script_import.is_lazy {
                    continue;
                }
                if !seen.insert(Key::from_bytes(&java_script_import.import_name)) {
                    continue;
                }
                dependencies.push(Value::from(PhpString::from(
                    java_script_import.import_name.clone(),
                )));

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

        Ok(PhpArray::list(dependencies))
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
                    r#"The "{import_name}" vendor asset is missing. Try running the "{}" command."#,
                    console_command("importmap:install")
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
