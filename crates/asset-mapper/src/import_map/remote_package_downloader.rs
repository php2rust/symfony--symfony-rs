//! Port of Symfony\Component\AssetMapper\ImportMap\RemotePackageDownloader.php:
//! downloads the remote packages of `importmap.php` that are missing or
//! at another version, and records them in `installed.php`.
//!
//! `installed.php` is read as data (see [`super::php_file`]) and written
//! with `var_export()`, as upstream.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper ImportMap/RemotePackageDownloader.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_filesystem::Filesystem;
use symfony_finder::fs;

use super::php_file::{self, Returned};
use super::resolver::{PackageResolverInterface, ProgressCallback};
use super::{ImportMapConfig, ImportMapEntry, RemotePackageStore};
use crate::exception::{Class, Error, Result};
use crate::php::{debug_type, var_export};

/// The methods of `RemotePackageDownloader` (which `ImportMapManager`
/// and the commands call, and their tests mock).
pub trait PackageDownloader: Send + Sync {
    /// `downloadPackages($progressCallback)`: the downloaded packages.
    fn download_packages(
        &self,
        progress_callback: Option<ProgressCallback<'_>>,
    ) -> Result<Vec<Vec<u8>>>;

    /// `getDependencies($importName)`.
    fn get_dependencies(&self, import_name: &[u8]) -> Result<Vec<Vec<u8>>>;

    /// `getVendorDir()`.
    fn get_vendor_dir(&self) -> Vec<u8>;
}

/// `class RemotePackageDownloader`.
pub struct RemotePackageDownloader {
    installed: Mutex<Option<PhpArray>>,
    remote_package_storage: Arc<dyn RemotePackageStore>,
    import_map_config_reader: Arc<dyn ImportMapConfig>,
    package_resolver: Arc<dyn PackageResolverInterface>,
}

impl fmt::Debug for RemotePackageDownloader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RemotePackageDownloader")
            .field(
                "vendor_dir",
                &String::from_utf8_lossy(&self.remote_package_storage.get_storage_dir()),
            )
            .finish_non_exhaustive()
    }
}

fn s(bytes: &[u8]) -> std::borrow::Cow<'_, str> {
    String::from_utf8_lossy(bytes)
}

/// A key as `%s` prints it.
fn key_name(key: &Key) -> String {
    match key {
        Key::Int(n) => n.to_string(),
        Key::Str(name) => s(name.as_bytes()).into_owned(),
    }
}

fn key(name: &[u8]) -> Key {
    Key::from_bytes(name)
}

fn string(bytes: &[u8]) -> Value {
    Value::from(php2rs_compatibility_tools::value::PhpString::from(
        bytes.to_vec(),
    ))
}

/// `isset($array[$name])`: present and not null.
fn isset<'a>(array: &'a PhpArray, name: &[u8]) -> Option<&'a Value> {
    array
        .get(&key(name))
        .filter(|value| !matches!(value, Value::Null))
}

impl RemotePackageDownloader {
    /// `new RemotePackageDownloader($remotePackageStorage,
    /// $importMapConfigReader, $packageResolver)`.
    pub fn new(
        remote_package_storage: Arc<dyn RemotePackageStore>,
        import_map_config_reader: Arc<dyn ImportMapConfig>,
        package_resolver: Arc<dyn PackageResolverInterface>,
    ) -> Self {
        Self {
            installed: Mutex::new(None),
            remote_package_storage,
            import_map_config_reader,
            package_resolver,
        }
    }

    fn installed_path(&self) -> Vec<u8> {
        [
            self.remote_package_storage.get_storage_dir().as_slice(),
            b"/installed.php",
        ]
        .concat()
    }

    /// `loadInstalled()`.
    fn load_installed(&self) -> Result<PhpArray> {
        let mut cache = self
            .installed
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(installed) = cache.as_ref() {
            return Ok(installed.clone());
        }

        let installed_path = self.installed_path();
        let installed = if fs::is_file(&installed_path) {
            let source = Filesystem::new().read_file(&installed_path)?;
            match php_file::evaluate(&source) {
                Ok(Returned::Value(value)) => value,
                Ok(Returned::Nothing) => Value::Int(1),
                Err(e) => {
                    return Err(Error::new(
                        Class::Unsupported,
                        format!(
                            "{}:{}:{}: {}",
                            s(&installed_path),
                            e.line,
                            e.column,
                            e.message
                        ),
                    ));
                }
            }
        } else {
            Value::Array(PhpArray::new())
        };

        let Value::Array(mut installed) = installed else {
            return Err(Error::new(
                Class::PhpLogic,
                format!(
                    "The \"{}\" file must return an array, got \"{}\".",
                    s(&installed_path),
                    debug_type(&installed)
                ),
            ));
        };

        let packages: Vec<(Key, Value)> = installed
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        for (package, data) in packages {
            let package_name = key_name(&package);
            let data = match data {
                Value::Array(data) => data,
                // isset() on a string offset, or on a scalar: false
                _ => PhpArray::new(),
            };
            if isset(&data, b"version").is_none() {
                return Err(Error::new(
                    Class::InvalidArgument,
                    format!("The package \"{package_name}\" is missing its version."),
                ));
            }

            if isset(&data, b"dependencies").is_none() {
                return Err(Error::new(
                    Class::PhpLogic,
                    format!("The package \"{package_name}\" is missing its dependencies."),
                ));
            }

            if isset(&data, b"extraFiles").is_none() {
                let mut data = data;
                data.insert(key(b"extraFiles"), Value::Array(PhpArray::new()));
                installed.insert(package, Value::Array(data));
            }
        }

        *cache = Some(installed.clone());
        Ok(installed)
    }

    /// `saveInstalled($installed)`.
    fn save_installed(&self, installed: PhpArray) -> Result<()> {
        let value = Value::Array(installed.clone());
        *self
            .installed
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(installed);
        let content = [b"<?php return ".as_slice(), &var_export(&value), b";"].concat();
        Filesystem::new().dump_file(&self.installed_path(), &content)?;
        Ok(())
    }

    /// `areAllExtraFilesDownloaded($entry, $extraFilenames)`.
    fn are_all_extra_files_downloaded(
        &self,
        entry: &ImportMapEntry,
        extra_filenames: Option<&Value>,
    ) -> Result<bool> {
        let Some(Value::Array(extra_filenames)) = extra_filenames else {
            return Ok(true);
        };
        for extra_filename in extra_filenames.values() {
            let extra_filename = value_bytes(extra_filename)?;
            if !self
                .remote_package_storage
                .is_extra_file_downloaded(entry, &extra_filename)?
            {
                return Ok(false);
            }
        }

        Ok(true)
    }
}

/// A string of `installed.php` (an integer is its decimal form).
fn value_bytes(value: &Value) -> Result<Vec<u8>> {
    match value {
        Value::String(text) => Ok(text.as_bytes().to_vec()),
        Value::Int(n) => Ok(n.to_string().into_bytes()),
        other => Err(Error::new(
            Class::Unsupported,
            format!(
                "installed.php holds a {} where a string is expected",
                debug_type(other)
            ),
        )),
    }
}

impl PackageDownloader for RemotePackageDownloader {
    fn download_packages(
        &self,
        progress_callback: Option<ProgressCallback<'_>>,
    ) -> Result<Vec<Vec<u8>>> {
        let installed = match self.load_installed() {
            Ok(installed) => installed,
            Err(e) if e.class() == Class::InvalidArgument => PhpArray::new(),
            Err(e) => return Err(e),
        };
        let entries = self.import_map_config_reader.get_entries()?;
        let mut remote_entries_to_download: Vec<(Vec<u8>, ImportMapEntry)> = Vec::new();
        let mut new_installed = PhpArray::new();
        for entry in &entries {
            if !entry.is_remote_package() {
                continue;
            }

            // if the file exists at the correct version, skip it
            if let Some(Value::Array(current)) = installed.get(&key(&entry.import_name)) {
                let same_version = matches!(
                    (current.get(&key(b"version")), &entry.version),
                    (Some(Value::String(installed_version)), Some(version))
                        if installed_version.as_bytes() == version.as_slice()
                );
                if same_version
                    && self.remote_package_storage.is_downloaded(entry)?
                    && self
                        .are_all_extra_files_downloaded(entry, current.get(&key(b"extraFiles")))?
                {
                    new_installed.insert(key(&entry.import_name), Value::Array(current.clone()));
                    continue;
                }
            }

            match remote_entries_to_download
                .iter_mut()
                .find(|(name, _)| *name == entry.import_name)
            {
                Some(slot) => slot.1 = entry.clone(),
                None => remote_entries_to_download.push((entry.import_name.clone(), entry.clone())),
            }
        }

        if remote_entries_to_download.is_empty() {
            return Ok(Vec::new());
        }

        let mut contents = self
            .package_resolver
            .download_packages(&remote_entries_to_download, progress_callback)?;
        let mut downloaded_packages = Vec::new();
        for (package, entry) in &remote_entries_to_download {
            let Some(position) = contents.iter().position(|(name, _)| name == package) else {
                return Err(Error::new(
                    Class::PhpLogic,
                    format!("The package \"{}\" was not downloaded.", s(package)),
                ));
            };
            let (_, downloaded) = contents.remove(position);

            self.remote_package_storage
                .save(entry, &downloaded.content)?;
            for (extra_filename, extra_file_contents) in &downloaded.extra_files {
                self.remote_package_storage.save_extra_file(
                    entry,
                    extra_filename,
                    extra_file_contents,
                )?;
            }

            let mut data = PhpArray::new();
            data.insert(
                key(b"version"),
                string(entry.version.as_deref().unwrap_or_default()),
            );
            data.insert(
                key(b"dependencies"),
                Value::Array(PhpArray::list(
                    downloaded.dependencies.iter().map(|d| string(d)),
                )),
            );
            data.insert(
                key(b"extraFiles"),
                Value::Array(PhpArray::list(
                    downloaded.extra_files.iter().map(|(name, _)| string(name)),
                )),
            );
            new_installed.insert(key(package), Value::Array(data));

            downloaded_packages.push(package.clone());
        }

        if !contents.is_empty() {
            let names: Vec<_> = contents
                .iter()
                .map(|(name, _)| s(name).into_owned())
                .collect();
            return Err(Error::new(
                Class::PhpLogic,
                format!(
                    "The following packages were unexpectedly downloaded: \"{}\".",
                    names.join("\", \"")
                ),
            ));
        }

        self.save_installed(new_installed)?;

        Ok(downloaded_packages)
    }

    fn get_dependencies(&self, import_name: &[u8]) -> Result<Vec<Vec<u8>>> {
        let installed = self.load_installed()?;
        let Some(Value::Array(package)) = isset(&installed, import_name) else {
            return Err(Error::new(
                Class::InvalidArgument,
                format!(
                    "The \"{}\" vendor asset is missing. Run \"{}\".",
                    s(import_name),
                    crate::console_invocation::console_command("importmap:install")
                ),
            ));
        };

        match package.get(&key(b"dependencies")) {
            Some(Value::Array(dependencies)) => dependencies.values().map(value_bytes).collect(),
            _ => Ok(Vec::new()),
        }
    }

    fn get_vendor_dir(&self) -> Vec<u8> {
        self.remote_package_storage.get_storage_dir()
    }
}
