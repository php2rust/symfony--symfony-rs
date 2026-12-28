//! Port of Symfony\Component\AssetMapper\ImportMap\RemotePackageStorage.php:
//! where downloaded remote packages are kept.
//!
//! Upstream's tests stub this class, so its methods are the
//! [`RemotePackageStore`] trait.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper ImportMap/RemotePackageStorage.php

use symfony_filesystem::{Filesystem, Path};
use symfony_finder::fs;

use super::{ImportMapEntry, ImportMapType};
use crate::exception::{Class, Error, Result};

/// The methods of `RemotePackageStorage`.
pub trait RemotePackageStore: Send + Sync {
    /// `getStorageDir()`.
    fn get_storage_dir(&self) -> Vec<u8>;

    /// `isDownloaded($entry)`.
    fn is_downloaded(&self, entry: &ImportMapEntry) -> Result<bool>;

    /// `isExtraFileDownloaded($entry, $extraFilename)`.
    fn is_extra_file_downloaded(
        &self,
        entry: &ImportMapEntry,
        extra_filename: &[u8],
    ) -> Result<bool>;

    /// `save($entry, $contents)`.
    fn save(&self, entry: &ImportMapEntry, contents: &[u8]) -> Result<()>;

    /// `saveExtraFile($entry, $extraFilename, $contents)`.
    fn save_extra_file(
        &self,
        entry: &ImportMapEntry,
        extra_filename: &[u8],
        contents: &[u8],
    ) -> Result<()>;

    /// `getDownloadPath($packageModuleSpecifier, $importMapType)`.
    fn get_download_path(
        &self,
        package_module_specifier: &[u8],
        import_map_type: ImportMapType,
    ) -> Vec<u8>;
}

/// `class RemotePackageStorage`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemotePackageStorage {
    vendor_dir: Vec<u8>,
}

impl RemotePackageStorage {
    /// `new RemotePackageStorage($vendorDir)`.
    pub fn new(vendor_dir: impl Into<Vec<u8>>) -> Self {
        Self {
            vendor_dir: vendor_dir.into(),
        }
    }

    fn get_extra_file_download_path(
        &self,
        entry: &ImportMapEntry,
        extra_filename: &[u8],
    ) -> Vec<u8> {
        [
            self.vendor_dir.as_slice(),
            b"/",
            &entry.get_package_name(),
            b"/",
            &without_dot_segments(extra_filename),
        ]
        .concat()
    }
}

/// `ltrim(Path::canonicalize('/'.$path), '/')`: never above its directory.
fn without_dot_segments(path: &[u8]) -> Vec<u8> {
    // an absolute path needs no home directory: it cannot fail
    let path = Path::canonicalize(&[b"/".as_slice(), path].concat()).unwrap_or_default();
    ltrim_slash(&path).to_vec()
}

fn ltrim_slash(s: &[u8]) -> &[u8] {
    let start = s.iter().position(|&c| c != b'/').unwrap_or(s.len());
    &s[start..]
}

fn not_remote(entry: &ImportMapEntry) -> Error {
    Error::new(
        Class::InvalidArgument,
        [
            b"The entry \"".as_slice(),
            &entry.import_name,
            b"\" is not a remote package.",
        ]
        .concat(),
    )
}

fn write(path: &[u8], contents: &[u8]) -> Result<()> {
    Filesystem::new().dump_file(path, contents).map_err(|e| {
        let previous = Error::from(e.clone());
        if e.is_io() {
            Error::new(
                Class::Runtime,
                [b"Failed to write file \"".as_slice(), path, b"\"."].concat(),
            )
            .with_previous(Some(previous))
        } else {
            previous
        }
    })
}

impl RemotePackageStore for RemotePackageStorage {
    fn get_storage_dir(&self) -> Vec<u8> {
        self.vendor_dir.clone()
    }

    fn is_downloaded(&self, entry: &ImportMapEntry) -> Result<bool> {
        let Some(specifier) = entry
            .package_module_specifier
            .as_deref()
            .filter(|_| entry.is_remote_package())
        else {
            return Err(not_remote(entry));
        };
        Ok(fs::is_file(
            &self.get_download_path(specifier, entry.r#type),
        ))
    }

    fn is_extra_file_downloaded(
        &self,
        entry: &ImportMapEntry,
        extra_filename: &[u8],
    ) -> Result<bool> {
        if !entry.is_remote_package() {
            return Err(not_remote(entry));
        }
        Ok(fs::is_file(
            &self.get_extra_file_download_path(entry, extra_filename),
        ))
    }

    fn save(&self, entry: &ImportMapEntry, contents: &[u8]) -> Result<()> {
        let Some(specifier) = entry
            .package_module_specifier
            .as_deref()
            .filter(|_| entry.is_remote_package())
        else {
            return Err(not_remote(entry));
        };
        write(&self.get_download_path(specifier, entry.r#type), contents)
    }

    fn save_extra_file(
        &self,
        entry: &ImportMapEntry,
        extra_filename: &[u8],
        contents: &[u8],
    ) -> Result<()> {
        if !entry.is_remote_package() {
            return Err(not_remote(entry));
        }
        write(
            &self.get_extra_file_download_path(entry, extra_filename),
            contents,
        )
    }

    fn get_download_path(
        &self,
        package_module_specifier: &[u8],
        import_map_type: ImportMapType,
    ) -> Vec<u8> {
        let (package_name, package_path_string) =
            ImportMapEntry::split_package_name_and_file_path(package_module_specifier);
        let mut filename = package_name.clone();
        // `if ($packagePathString)`: "0" is falsy
        filename.push(b'/');
        if php2rs_compatibility_tools::value::string::truthy(&package_path_string) {
            filename.extend_from_slice(ltrim_slash(&package_path_string));
        } else {
            // a bare package goes into its directory, named after the
            // package with ".index"
            filename.extend_from_slice(php2rs_compatibility_tools::value::path::basename(
                &package_name,
            ));
            filename.extend_from_slice(b".index");
        }
        let extension = [b".".as_slice(), import_map_type.value().as_bytes()].concat();
        if !filename.ends_with(&extension) {
            filename.extend_from_slice(&extension);
        }
        [
            self.vendor_dir.as_slice(),
            b"/",
            &without_dot_segments(&filename),
        ]
        .concat()
    }
}
