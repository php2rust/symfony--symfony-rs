//! Port of Symfony\Component\AssetMapper\ImportMap\ImportMapEntry.php: an
//! entry of `importmap.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper ImportMap/ImportMapEntry.php

use super::ImportMapType;

/// `final class ImportMapEntry`.
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's public properties"
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportMapEntry {
    /// The name the browser imports.
    pub import_name: Vec<u8>,
    pub r#type: ImportMapType,
    /// The logical path, a path relative to `importmap.php`, or the
    /// download path of a remote package.
    pub path: Vec<u8>,
    pub is_entrypoint: bool,
    /// The version of a remote package; `None` for a local entry.
    pub version: Option<Vec<u8>>,
    /// The `package/path` specifier of a remote package.
    pub package_module_specifier: Option<Vec<u8>>,
    /// Whether jsDelivr's ESM build is used instead of the raw package
    /// files.
    pub use_esm: bool,
}

impl ImportMapEntry {
    /// `createLocal($importName, $importMapType, $path, $isEntrypoint)`.
    pub fn create_local(
        import_name: impl Into<Vec<u8>>,
        import_map_type: ImportMapType,
        path: impl Into<Vec<u8>>,
        is_entrypoint: bool,
    ) -> Self {
        Self {
            import_name: import_name.into(),
            r#type: import_map_type,
            path: path.into(),
            is_entrypoint,
            version: None,
            package_module_specifier: None,
            use_esm: true,
        }
    }

    /// `createRemote($importName, $importMapType, $path, $version,
    /// $packageModuleSpecifier, $isEntrypoint)`; the argument `$useEsm`
    /// (true by default) is [`Self::with_use_esm`].
    pub fn create_remote(
        import_name: impl Into<Vec<u8>>,
        import_map_type: ImportMapType,
        path: impl Into<Vec<u8>>,
        version: impl Into<Vec<u8>>,
        package_module_specifier: impl Into<Vec<u8>>,
        is_entrypoint: bool,
    ) -> Self {
        Self {
            import_name: import_name.into(),
            r#type: import_map_type,
            path: path.into(),
            is_entrypoint,
            version: Some(version.into()),
            package_module_specifier: Some(package_module_specifier.into()),
            use_esm: true,
        }
    }

    /// `createRemote()`'s `$useEsm`.
    #[must_use]
    pub fn with_use_esm(mut self, use_esm: bool) -> Self {
        self.use_esm = use_esm;
        self
    }

    /// `getPackageName()`.
    pub fn get_package_name(&self) -> Vec<u8> {
        Self::split_package_name_and_file_path(
            self.package_module_specifier.as_deref().unwrap_or_default(),
        )
        .0
    }

    /// `getPackagePathString()`.
    pub fn get_package_path_string(&self) -> Vec<u8> {
        Self::split_package_name_and_file_path(
            self.package_module_specifier.as_deref().unwrap_or_default(),
        )
        .1
    }

    /// `isRemotePackage()`.
    pub fn is_remote_package(&self) -> bool {
        self.version.is_some()
    }

    /// `splitPackageNameAndFilePath($packageModuleSpecifier)`: the
    /// package name (`@vendor/package` or `package`) and the file path
    /// after it (starting with `/`, or empty).
    pub fn split_package_name_and_file_path(package_module_specifier: &[u8]) -> (Vec<u8>, Vec<u8>) {
        let find_slash = |from: usize| {
            package_module_specifier
                .get(from..)
                .and_then(|rest| rest.iter().position(|&c| c == b'/'))
                .map(|at| at + from)
        };
        // `$i &&`: a slash at offset 0 does not split
        let split_at = match find_slash(0) {
            Some(i) if i > 0 => {
                if package_module_specifier.starts_with(b"@") {
                    find_slash(i + 1).filter(|&j| j > 0)
                } else {
                    Some(i)
                }
            }
            _ => None,
        };
        match split_at {
            Some(i) => (
                package_module_specifier[..i].to_vec(),
                package_module_specifier[i..].to_vec(),
            ),
            None => (package_module_specifier.to_vec(), Vec::new()),
        }
    }
}
