//! Port of Symfony\Component\AssetMapper\ImportMap\ImportMapConfigReader.php:
//! reads and writes `importmap.php`.
//!
//! Upstream `include`s the file. Here it is read as data
//! ([`php_file`](super::php_file)): a file with PHP code beyond a returned
//! array of literals is refused with its line and column. The file is
//! written as upstream writes it: its comment header (a real file,
//! `importmap_header.php`) and `return` of `VarExporter::export()`.
//! Upstream's tests stub this class, so its methods are the
//! [`ImportMapConfig`] trait.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper ImportMap/ImportMapConfigReader.php

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_filesystem::{Filesystem, Path};
use symfony_finder::fs;
use symfony_var_exporter::VarExporter;

use super::php_file::{self, Returned};
use super::{ImportMapEntries, ImportMapEntry, ImportMapType, RemotePackageStore};
use crate::exception::{Class, Error, Result};

/// The comment that starts a written `importmap.php`.
const HEADER: &str = include_str!("importmap_header.php");

/// The keys an entry may have.
const VALID_KEYS: [&str; 6] = [
    "path",
    "version",
    "type",
    "entrypoint",
    "package_specifier",
    "esm",
];

/// The methods of `ImportMapConfigReader`.
pub trait ImportMapConfig: Send + Sync {
    /// `getEntries()`.
    fn get_entries(&self) -> Result<ImportMapEntries>;

    /// `writeEntries($entries)`.
    fn write_entries(&self, entries: ImportMapEntries) -> Result<()>;

    /// `findRootImportMapEntry($moduleName)`.
    fn find_root_import_map_entry(&self, module_name: &[u8]) -> Result<Option<ImportMapEntry>> {
        let entries = self.get_entries()?;
        Ok(entries.get(module_name).ok().cloned())
    }

    /// `createRemoteEntry($importName, $type, $version,
    /// $packageModuleSpecifier, $isEntrypoint, $useEsm)`: `use_esm` is
    /// whether jsDelivr's ESM build is used instead of the raw package
    /// files.
    #[expect(clippy::fn_params_excessive_bools, reason = "upstream's arguments")]
    fn create_remote_entry(
        &self,
        import_name: &[u8],
        r#type: ImportMapType,
        version: &[u8],
        package_module_specifier: &[u8],
        is_entrypoint: bool,
        use_esm: bool,
    ) -> ImportMapEntry;

    /// `convertPathToFilesystemPath($path)`: a path starting with `.` is
    /// relative to the importmap's directory; others are unchanged.
    fn convert_path_to_filesystem_path(&self, path: &[u8]) -> Result<Vec<u8>>;

    /// `convertFilesystemPathToPath($filesystemPath)`: `./`-relative to
    /// the importmap's directory, or `None` for a file outside it.
    fn convert_filesystem_path_to_path(&self, filesystem_path: &[u8]) -> Option<Vec<u8>>;
}

/// `class ImportMapConfigReader`.
pub struct ImportMapConfigReader {
    import_map_config_path: Vec<u8>,
    remote_package_storage: Arc<dyn RemotePackageStore>,
    root_import_map_entries: Mutex<Option<ImportMapEntries>>,
}

impl fmt::Debug for ImportMapConfigReader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImportMapConfigReader")
            .field(
                "import_map_config_path",
                &String::from_utf8_lossy(&self.import_map_config_path),
            )
            .finish_non_exhaustive()
    }
}

impl ImportMapConfigReader {
    /// `new ImportMapConfigReader($importMapConfigPath,
    /// $remotePackageStorage)`.
    pub fn new(
        import_map_config_path: impl Into<Vec<u8>>,
        remote_package_storage: Arc<dyn RemotePackageStore>,
    ) -> Self {
        Self {
            import_map_config_path: import_map_config_path.into(),
            remote_package_storage,
            root_import_map_entries: Mutex::new(None),
        }
    }

    fn cache(&self) -> MutexGuard<'_, Option<ImportMapEntries>> {
        self.root_import_map_entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn get_root_directory(&self) -> Vec<u8> {
        php2rs_compatibility_tools::value::path::dirname(&self.import_map_config_path)
    }

    /// `include $configPath`, or `[]` when there is no file.
    fn read_config(&self) -> Result<Value> {
        let config_path = &self.import_map_config_path;
        if !fs::is_file(config_path) {
            return Ok(Value::Array(PhpArray::new()));
        }
        let source = Filesystem::new().read_file(config_path)?;
        match php_file::evaluate(&source) {
            Ok(Returned::Value(value)) => Ok(value),
            Ok(Returned::Nothing) => Ok(Value::Int(1)),
            Err(e) => Err(Error::new(
                Class::Unsupported,
                format!(
                    "{}:{}:{}: {}",
                    String::from_utf8_lossy(config_path),
                    e.line,
                    e.column,
                    e.message
                ),
            )),
        }
    }

    fn parse_entries(&self, config: &Value) -> Result<ImportMapEntries> {
        let Value::Array(config) = config else {
            return Err(Error::new(
                Class::Runtime,
                [
                    b"The \"".as_slice(),
                    &self.import_map_config_path,
                    b"\" file must return an array, got \"",
                    config.debug_type().as_bytes(),
                    b"\".",
                ]
                .concat(),
            ));
        };
        let mut entries = ImportMapEntries::default();
        for (key, data) in config.iter() {
            entries.add(self.parse_entry(key.bytes().into_owned(), data)?);
        }
        Ok(entries)
    }

    fn parse_entry(&self, import_name: Vec<u8>, data: &Value) -> Result<ImportMapEntry> {
        let Value::Array(data) = data else {
            return Err(Error::new(
                Class::PhpError,
                format!(
                    "array_keys(): Argument #1 ($array) must be of type array, {} given",
                    data.debug_type()
                ),
            ));
        };
        check_keys(&import_name, data)?;

        let field = |name: &str| {
            data.get(&Key::from(name))
                .filter(|v| !matches!(v, Value::Null))
        };
        let type_value = field("type").map_or_else(|| b"js".to_vec(), text);
        let Some(r#type) = ImportMapType::try_from_value(&type_value) else {
            let valid: Vec<&str> = ImportMapType::CASES.iter().map(|t| t.value()).collect();
            return Err(entry_error(
                &import_name,
                &[
                    b"\" has an invalid \"type\" value \"".as_slice(),
                    &type_value,
                    b"\". Valid values are: \"",
                    valid.join("\", \"").as_bytes(),
                    b"\".",
                ]
                .concat(),
            ));
        };
        let is_entrypoint = field("entrypoint").is_some_and(Value::is_truthy);

        if let Some(path) = field("path") {
            if field("version").is_some() {
                return Err(entry_error(
                    &import_name,
                    b"\" cannot have both a \"path\" and \"version\" option.",
                ));
            }
            if field("package_specifier").is_some() {
                return Err(entry_error(
                    &import_name,
                    b"\" cannot have both a \"path\" and \"package_specifier\" option.",
                ));
            }
            return Ok(ImportMapEntry::create_local(
                import_name,
                r#type,
                text(path),
                is_entrypoint,
            ));
        }
        let Some(version) = field("version") else {
            return Err(entry_error(
                &import_name,
                b"\" must have either a \"path\" or \"version\" option.",
            ));
        };
        let package_module_specifier =
            field("package_specifier").map_or_else(|| import_name.clone(), text);
        Ok(self.create_remote_entry(
            &import_name,
            r#type,
            &text(version),
            &package_module_specifier,
            is_entrypoint,
            field("esm").is_none_or(Value::is_truthy),
        ))
    }
}

/// Casts a config value to a PHP string, as `(string)` would.
fn text(value: &Value) -> Vec<u8> {
    value
        .to_php_string()
        .map_or_else(Vec::new, |s| s.as_bytes().to_vec())
}

/// Builds the runtime error `The importmap entry "<name><rest>`.
fn entry_error(import_name: &[u8], rest: &[u8]) -> Error {
    Error::new(
        Class::Runtime,
        [b"The importmap entry \"".as_slice(), import_name, rest].concat(),
    )
}

/// Refuses keys that `ImportMapConfigReader::getEntries()` does not know.
fn check_keys(import_name: &[u8], data: &PhpArray) -> Result<()> {
    let invalid_keys: Vec<Vec<u8>> = data
        .keys()
        .map(|k| k.bytes().into_owned())
        .filter(|k| !VALID_KEYS.iter().any(|v| v.as_bytes() == k.as_slice()))
        .collect();
    if invalid_keys.is_empty() {
        return Ok(());
    }
    Err(Error::new(
        Class::InvalidArgument,
        [
            b"The following keys are not valid for the importmap entry \"".as_slice(),
            import_name,
            b"\": \"",
            &invalid_keys.join(b"\", \"".as_slice()),
            b"\". Valid keys are: \"",
            VALID_KEYS.join("\", \"").as_bytes(),
            b"\".",
        ]
        .concat(),
    ))
}

impl ImportMapConfig for ImportMapConfigReader {
    fn get_entries(&self) -> Result<ImportMapEntries> {
        if let Some(entries) = self.cache().as_ref() {
            return Ok(entries.clone());
        }
        let config = self.read_config()?;
        let entries = self.parse_entries(&config)?;
        *self.cache() = Some(entries.clone());
        Ok(entries)
    }

    fn write_entries(&self, entries: ImportMapEntries) -> Result<()> {
        let mut import_map_config: Vec<(Key, Value)> = Vec::new();
        for entry in &entries {
            let mut config = PhpArray::new();
            if entry.is_remote_package() {
                let version = entry.version.clone().unwrap_or_default();
                config.insert(
                    "version",
                    Value::from(php2rs_compatibility_tools::value::PhpString::from(version)),
                );
                let specifier = entry.package_module_specifier.clone().unwrap_or_default();
                if specifier != entry.import_name {
                    config.insert(
                        "package_specifier",
                        Value::from(php2rs_compatibility_tools::value::PhpString::from(
                            specifier,
                        )),
                    );
                }
                if !entry.use_esm {
                    config.insert("esm", Value::Bool(false));
                }
            } else {
                config.insert(
                    "path",
                    Value::from(php2rs_compatibility_tools::value::PhpString::from(
                        entry.path.clone(),
                    )),
                );
            }
            if entry.r#type != ImportMapType::Js {
                config.insert("type", Value::from(entry.r#type.value()));
            }
            if entry.is_entrypoint {
                config.insert("entrypoint", Value::Bool(true));
            }
            import_map_config.push((Key::from_bytes(&entry.import_name), Value::Array(config)));
        }
        // uksort($importMapConfig, strcmp(...))
        import_map_config.sort_by(|(a, _), (b, _)| a.bytes().cmp(&b.bytes()));
        let import_map_config: PhpArray = import_map_config.into_iter().collect();
        *self.cache() = Some(entries);

        let map = VarExporter::export(&Value::Array(import_map_config))
            .map_err(|e| Error::new(Class::Unsupported, e.0))?;
        let content = format!("{HEADER}return {map};\n");
        Filesystem::new().dump_file(&self.import_map_config_path, content.as_bytes())?;
        Ok(())
    }

    fn create_remote_entry(
        &self,
        import_name: &[u8],
        r#type: ImportMapType,
        version: &[u8],
        package_module_specifier: &[u8],
        is_entrypoint: bool,
        use_esm: bool,
    ) -> ImportMapEntry {
        let path = self
            .remote_package_storage
            .get_download_path(package_module_specifier, r#type);
        ImportMapEntry::create_remote(
            import_name,
            r#type,
            path,
            version,
            package_module_specifier,
            is_entrypoint,
        )
        .with_use_esm(use_esm)
    }

    fn convert_path_to_filesystem_path(&self, path: &[u8]) -> Result<Vec<u8>> {
        if !path.starts_with(b".") {
            return Ok(path.to_vec());
        }
        Ok(Path::join(&[&self.get_root_directory(), path])?)
    }

    fn convert_filesystem_path_to_path(&self, filesystem_path: &[u8]) -> Option<Vec<u8>> {
        // realpath() gives false, an empty string, for a missing path
        let root = fs::realpath(&self.get_root_directory()).unwrap_or_default();
        let filesystem_path = fs::realpath(filesystem_path).unwrap_or_default();
        if !filesystem_path.starts_with(&root) {
            return None;
        }
        // remove the root directory, prepend "./" and normalize slashes
        let rest: Vec<u8> = filesystem_path
            .get(root.len() + 1..)
            .unwrap_or_default()
            .iter()
            .map(|&c| if c == b'\\' { b'/' } else { c })
            .collect();
        Some([b"./".as_slice(), &rest].concat())
    }
}
