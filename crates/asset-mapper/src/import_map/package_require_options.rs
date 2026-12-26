//! Port of Symfony\Component\AssetMapper\ImportMap\PackageRequireOptions.php:
//! a package that should be installed or updated.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper ImportMap/PackageRequireOptions.php

/// `final class PackageRequireOptions`.
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's public properties"
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageRequireOptions {
    /// The `package-name/path` of the remote package.
    pub package_module_specifier: Vec<u8>,
    pub version_constraint: Option<Vec<u8>>,
    pub import_name: Vec<u8>,
    pub path: Option<Vec<u8>>,
    pub entrypoint: bool,
    /// Whether jsDelivr's ESM build is used (true by default).
    pub use_esm: bool,
}

impl PackageRequireOptions {
    /// `new PackageRequireOptions($packageModuleSpecifier,
    /// $versionConstraint, $importName, $path, $entrypoint)`: the import
    /// name is the specifier when it is empty (`?:`, so also `"0"`).
    pub fn new(
        package_module_specifier: impl Into<Vec<u8>>,
        version_constraint: Option<&[u8]>,
        import_name: Option<&[u8]>,
        path: Option<&[u8]>,
        entrypoint: bool,
    ) -> Self {
        let package_module_specifier = package_module_specifier.into();
        let import_name = match import_name {
            Some(name) if !name.is_empty() && name != b"0" => name.to_vec(),
            _ => package_module_specifier.clone(),
        };
        Self {
            package_module_specifier,
            version_constraint: version_constraint.map(<[u8]>::to_vec),
            import_name,
            path: path.map(<[u8]>::to_vec),
            entrypoint,
            use_esm: true,
        }
    }

    /// The constructor's `$useEsm`.
    #[must_use]
    pub fn with_use_esm(mut self, use_esm: bool) -> Self {
        self.use_esm = use_esm;
        self
    }

    /// `new PackageRequireOptions($packageModuleSpecifier)`.
    pub fn package(package_module_specifier: impl Into<Vec<u8>>) -> Self {
        Self::new(package_module_specifier, None, None, None, false)
    }
}
