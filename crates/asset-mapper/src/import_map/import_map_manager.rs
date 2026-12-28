//! Port of Symfony\Component\AssetMapper\ImportMap\ImportMapManager.php:
//! adds, removes and updates the packages of `importmap.php`.
//!
//! [`ImportMapPackageManager`] is what the commands call, as a type, so
//! that their tests can give a stub, as upstream's tests mock the class.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper ImportMap/ImportMapManager.php

use std::fmt;
use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::regex::Pcre;

use super::resolver::PackageResolverInterface;
use super::{
    ImportMapConfig, ImportMapEntries, ImportMapEntry, ImportMapType, PackageDownloader,
    PackageRequireOptions, UpdateChecker,
};
use crate::exception::{Class, Error, Result};
use crate::{AssetMapperInterface, MappedAsset};

// https://regex101.com/r/3SkfPg/1
static PACKAGE_NAME_REGEX: LazyLock<Option<Pcre>> = LazyLock::new(|| {
    Pcre::new(br"/((?P<package>@?[^=@\n]+))(?:@(?P<version>[^=\n]+))?(?:=(?P<alias>[^\s\n]+))?/")
        .ok()
});

/// The named groups of `parsePackageName()` (its integer keys are
/// noise): a `version` that matched empty is left out, as upstream
/// unsets it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedPackageName {
    pub package: Vec<u8>,
    pub version: Option<Vec<u8>>,
    pub alias: Option<Vec<u8>>,
}

/// What `importmap:require` and `importmap:update` call on an
/// `ImportMapManager`.
pub trait ImportMapPackageManager: Send + Sync {
    /// `require($packages)`.
    fn require(&self, packages: Vec<PackageRequireOptions>) -> Result<Vec<ImportMapEntry>>;

    /// `requirePackages($packagesToRequire, $importMapEntries)`.
    fn require_packages(
        &self,
        packages_to_require: Vec<PackageRequireOptions>,
        import_map_entries: &mut ImportMapEntries,
    ) -> Result<Vec<ImportMapEntry>>;

    /// `update($packages)`.
    fn update(&self, packages: &[&[u8]]) -> Result<Vec<ImportMapEntry>>;
}

impl ImportMapPackageManager for ImportMapManager {
    fn require(&self, packages: Vec<PackageRequireOptions>) -> Result<Vec<ImportMapEntry>> {
        Self::require(self, packages)
    }

    fn require_packages(
        &self,
        packages_to_require: Vec<PackageRequireOptions>,
        import_map_entries: &mut ImportMapEntries,
    ) -> Result<Vec<ImportMapEntry>> {
        Self::require_packages(self, packages_to_require, import_map_entries)
    }

    fn update(&self, packages: &[&[u8]]) -> Result<Vec<ImportMapEntry>> {
        Self::update(self, packages)
    }
}

/// `class ImportMapManager`: adds, updates and removes the JavaScript
/// packages of the importmap.
pub struct ImportMapManager {
    asset_mapper: Arc<dyn AssetMapperInterface>,
    import_map_config_reader: Arc<dyn ImportMapConfig>,
    package_downloader: Arc<dyn PackageDownloader>,
    resolver: Arc<dyn PackageResolverInterface>,
    update_checker: Option<Arc<dyn UpdateChecker>>,
}

impl fmt::Debug for ImportMapManager {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImportMapManager").finish_non_exhaustive()
    }
}

fn s(bytes: &[u8]) -> std::borrow::Cow<'_, str> {
    String::from_utf8_lossy(bytes)
}

impl ImportMapManager {
    /// `new ImportMapManager($assetMapper, $importMapConfigReader,
    /// $packageDownloader, $resolver)`.
    pub fn new(
        asset_mapper: Arc<dyn AssetMapperInterface>,
        import_map_config_reader: Arc<dyn ImportMapConfig>,
        package_downloader: Arc<dyn PackageDownloader>,
        resolver: Arc<dyn PackageResolverInterface>,
    ) -> Self {
        Self {
            asset_mapper,
            import_map_config_reader,
            package_downloader,
            resolver,
            update_checker: None,
        }
    }

    /// The constructor's `$updateChecker`, asked when a minimum release
    /// age is configured.
    #[must_use]
    pub fn with_update_checker(mut self, update_checker: Option<Arc<dyn UpdateChecker>>) -> Self {
        self.update_checker = update_checker;
        self
    }

    /// `require($packages)`: adds or updates packages; the added
    /// entries.
    pub fn require(&self, packages: Vec<PackageRequireOptions>) -> Result<Vec<ImportMapEntry>> {
        self.update_import_map_config(false, packages, &[], &[])
    }

    /// `remove($packages)`.
    pub fn remove(&self, packages: &[&[u8]]) -> Result<()> {
        self.update_import_map_config(false, Vec::new(), packages, &[])
            .map(drop)
    }

    /// `update($packages)`: all remote packages, or the given ones, to
    /// their latest version.
    pub fn update(&self, packages: &[&[u8]]) -> Result<Vec<ImportMapEntry>> {
        self.update_import_map_config(true, Vec::new(), &[], packages)
    }

    /// `parsePackageName($packageName)`: `None` when the name does not
    /// match.
    pub fn parse_package_name(package_name: &[u8]) -> Result<Option<ParsedPackageName>> {
        let regex = PACKAGE_NAME_REGEX
            .as_ref()
            .ok_or_else(|| Error::new(Class::PhpLogic, "preg_match(): Compilation failed"))?;
        let groups = regex
            .captures_from(package_name, 0)
            .map_err(|e| Error::new(Class::PhpRuntime, e.to_string()))?;
        let Some(groups) = groups else {
            return Ok(None);
        };
        let group = |n: usize| {
            groups
                .get(n)
                .copied()
                .flatten()
                .map(|(start, end)| package_name[start..end].to_vec())
        };

        Ok(Some(ParsedPackageName {
            package: group(2).unwrap_or_default(),
            // isset($matches['version']) && '' === $matches['version']: unset
            version: group(3).filter(|version| !version.is_empty()),
            alias: group(4),
        }))
    }

    /// `updateImportMapConfig($update, $packagesToRequire,
    /// $packagesToRemove, $packagesToUpdate)`.
    fn update_import_map_config(
        &self,
        update: bool,
        mut packages_to_require: Vec<PackageRequireOptions>,
        packages_to_remove: &[&[u8]],
        packages_to_update: &[&[u8]],
    ) -> Result<Vec<ImportMapEntry>> {
        let mut current_entries = self.import_map_config_reader.get_entries()?;

        let mut entries_to_remove: Vec<ImportMapEntry> = Vec::new();
        for package_name in packages_to_remove {
            let is_listed = entries_to_remove
                .iter()
                .any(|entry| entry.import_name == *package_name);
            let Some(entry) = current_entries
                .get(package_name)
                .ok()
                .filter(|_| !is_listed)
            else {
                return Err(Error::new(
                    Class::InvalidArgument,
                    format!(
                        "Package \"{}\" listed for removal was not found in \"importmap.php\".",
                        s(package_name)
                    ),
                ));
            };

            entries_to_remove.push(entry.clone());
        }

        for entry in &entries_to_remove {
            self.cleanup_package_files(entry)?;
            current_entries.remove(&entry.import_name);
        }

        let mut removed_entries = Vec::new();
        if update {
            // Only consult the update checker when a minimum release age is configured;
            // otherwise keep the previous behavior and let the resolver pick the latest version.
            let updates = match &self.update_checker {
                Some(checker) if checker.get_minimum_release_age() > 0 => {
                    Some(checker.get_available_updates(packages_to_update)?)
                }
                _ => None,
            };

            let entries: Vec<ImportMapEntry> = current_entries.iter().cloned().collect();
            for entry in entries {
                let import_name = entry.import_name.clone();
                if !entry.is_remote_package()
                    || (!packages_to_update.is_empty()
                        && !packages_to_update.contains(&import_name.as_slice()))
                {
                    continue;
                }

                // Pin the eligible version on a real update; otherwise keep the current
                // version so the release age can neither downgrade nor jump to the latest.
                let version = updates.as_ref().and_then(|updates| {
                    match updates.iter().find(|(name, _)| *name == import_name) {
                        Some((_, info)) if info.has_update() => info.latest_version.as_deref(),
                        _ => entry.version.as_deref(),
                    }
                });
                packages_to_require.push(
                    PackageRequireOptions::new(
                        entry.package_module_specifier.clone().unwrap_or_default(),
                        version,
                        Some(&import_name),
                        None,
                        entry.is_entrypoint,
                    )
                    .with_use_esm(entry.use_esm),
                );

                // remove it: then it will be re-added
                removed_entries.push(entry);
                current_entries.remove(&import_name);
            }
        }

        let new_entries = self.require_packages(packages_to_require, &mut current_entries)?;

        for entry in &removed_entries {
            self.cleanup_package_files(entry)?;
        }

        self.import_map_config_reader
            .write_entries(current_entries)?;
        self.package_downloader.download_packages(None)?;

        Ok(new_entries)
    }

    /// `requirePackages($packagesToRequire, $importMapEntries)`: gets
    /// the packages and updates the entries; the added entries.
    pub fn require_packages(
        &self,
        packages_to_require: Vec<PackageRequireOptions>,
        import_map_entries: &mut ImportMapEntries,
    ) -> Result<Vec<ImportMapEntry>> {
        if packages_to_require.is_empty() {
            return Ok(Vec::new());
        }

        let mut added_entries = Vec::new();
        let mut remote = Vec::new();
        // handle local packages
        for require_options in packages_to_require {
            let Some(path) = &require_options.path else {
                remote.push(require_options);
                continue;
            };

            let Some(asset) = self.find_asset(path)? else {
                return Err(Error::new(
                    Class::PhpLogic,
                    format!(
                        "The path \"{}\" of the package \"{}\" cannot be found: either pass the logical name of the asset or a relative path starting with \"./\".",
                        s(path),
                        s(&require_options.import_name)
                    ),
                ));
            };

            // convert to a relative path (or fallback to the logical path)
            let path = self
                .import_map_config_reader
                .convert_filesystem_path_to_path(asset.source_path()?)
                .unwrap_or_else(|| asset.logical_path.clone());

            let r#type = ImportMapType::try_from_value(
                php2rs_compatibility_tools::value::path::pathinfo_extension(&path),
            )
            .unwrap_or(ImportMapType::Js);
            let new_entry = ImportMapEntry::create_local(
                require_options.import_name.clone(),
                r#type,
                path,
                require_options.entrypoint,
            );
            import_map_entries.add(new_entry.clone());
            added_entries.push(new_entry);
        }

        if remote.is_empty() {
            return Ok(added_entries);
        }

        let resolved_packages = self.resolver.resolve_packages(&remote)?;
        for resolved_package in resolved_packages {
            let new_entry = self.import_map_config_reader.create_remote_entry(
                &resolved_package.require_options.import_name,
                resolved_package.r#type,
                &resolved_package.version,
                &resolved_package.require_options.package_module_specifier,
                resolved_package.require_options.entrypoint,
                resolved_package.require_options.use_esm,
            );
            import_map_entries.add(new_entry.clone());
            added_entries.push(new_entry);
        }

        Ok(added_entries)
    }

    /// `cleanupPackageFiles($entry)`: `@unlink()` of the package's file.
    fn cleanup_package_files(&self, entry: &ImportMapEntry) -> Result<()> {
        if !entry.is_remote_package() {
            return Ok(());
        }

        if let Some(asset) = self.find_asset(&entry.path)? {
            let source_path = asset.source_path()?;
            if symfony_finder::fs::is_file(source_path)
                && let Some(path) = php2rs_compatibility_tools::value::path::to_path(source_path)
            {
                // @unlink(): a failure is silenced
                let _ = std::fs::remove_file(path);
            }
        }
        Ok(())
    }

    /// `findAsset($path)`: by logical path, else by its filesystem path.
    fn find_asset(&self, path: &[u8]) -> Result<Option<Arc<MappedAsset>>> {
        if let Some(asset) = self.asset_mapper.get_asset(path)? {
            return Ok(Some(asset));
        }

        let filesystem_path = self
            .import_map_config_reader
            .convert_path_to_filesystem_path(path)?;
        self.asset_mapper
            .get_asset_from_source_path(&filesystem_path)
    }
}
