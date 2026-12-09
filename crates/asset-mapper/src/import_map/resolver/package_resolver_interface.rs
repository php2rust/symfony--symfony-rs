//! Port of Symfony\Component\AssetMapper\ImportMap\Resolver\PackageResolverInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper ImportMap/Resolver/PackageResolverInterface.php

use symfony_http_client::contracts::ResponseInterface;

use super::ResolvedImportMapPackage;
use crate::exception::Result;
use crate::import_map::{ImportMapEntry, PackageRequireOptions};

/// The `$progressCallback($package, $event, $response, $totalPackages)`
/// of a download; the event is `started` or `finished`.
pub type ProgressCallback<'a> = &'a (dyn Fn(&[u8], &str, &dyn ResponseInterface, usize) + Sync);

/// A downloaded package: `['content' => ..., 'dependencies' => [...],
/// 'extraFiles' => [name => contents]]`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DownloadedPackage {
    pub content: Vec<u8>,
    /// The module names the package imports.
    pub dependencies: Vec<Vec<u8>>,
    /// Extra files (fonts, ...) by their path, in download order.
    pub extra_files: Vec<(Vec<u8>, Vec<u8>)>,
}

/// `interface PackageResolverInterface`.
pub trait PackageResolverInterface: Send + Sync {
    /// `resolvePackages($packagesToRequire)`: the import map entries that
    /// should be added.
    fn resolve_packages(
        &self,
        packages_to_require: &[PackageRequireOptions],
    ) -> Result<Vec<ResolvedImportMapPackage>>;

    /// `downloadPackages($importMapEntries, $progressCallback)`: the
    /// contents keyed as the entries are (import name, in order).
    fn download_packages(
        &self,
        import_map_entries: &[(Vec<u8>, ImportMapEntry)],
        progress_callback: Option<ProgressCallback<'_>>,
    ) -> Result<Vec<(Vec<u8>, DownloadedPackage)>>;
}
