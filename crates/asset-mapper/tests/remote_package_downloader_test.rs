//! Port of ImportMap/RemotePackageDownloaderTest.php.
//!
//! The writable root is a temporary directory per test. The config
//! reader stub is [`FnImportMapConfig`]; the resolver mock is
//! [`MockResolver`]. Upstream reads `installed.php` back with `require`;
//! here the whole file is compared with what PHP wrote in the same
//! scenario (tests/data/downloader.json, `scripts/record.sh
//! asset-mapper-downloader`).
//!
//! Upstream: symfony/asset-mapper Tests/ImportMap/RemotePackageDownloaderTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_rustfony_asset_mapper::import_map::resolver::{
    DownloadedPackage, PackageResolverInterface, ProgressCallback, ResolvedImportMapPackage,
};
use php2rs_rustfony_asset_mapper::import_map::{
    ImportMapEntries, ImportMapEntry, ImportMapType, PackageDownloader, PackageRequireOptions,
    RemotePackageDownloader, RemotePackageStorage,
};
use rstest::rstest;
use symfony_filesystem::Filesystem;

use crate::common::{FnImportMapConfig, ScratchDir, TestResult, exists, s, set_launcher};

type Contents = Vec<(Vec<u8>, DownloadedPackage)>;
/// The entries given to `downloadPackages()`, and whether a progress
/// callback was.
type DownloadCall = (Vec<(Vec<u8>, ImportMapEntry)>, bool);

/// A `createMock(PackageResolverInterface::class)` whose
/// `downloadPackages()` answers `contents` and records the entries and
/// whether a progress callback was given.
#[derive(Default)]
pub struct MockResolver {
    pub contents: Contents,
    pub download_calls: Mutex<Vec<DownloadCall>>,
}

impl MockResolver {
    pub fn download_calls(&self) -> Vec<DownloadCall> {
        self.download_calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl PackageResolverInterface for MockResolver {
    fn resolve_packages(
        &self,
        _packages_to_require: &[PackageRequireOptions],
    ) -> php2rs_rustfony_asset_mapper::Result<Vec<ResolvedImportMapPackage>> {
        Ok(Vec::new())
    }

    fn download_packages(
        &self,
        import_map_entries: &[(Vec<u8>, ImportMapEntry)],
        progress_callback: Option<ProgressCallback<'_>>,
    ) -> php2rs_rustfony_asset_mapper::Result<Contents> {
        self.download_calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((import_map_entries.to_vec(), progress_callback.is_some()));
        Ok(self.contents.clone())
    }
}

fn downloaded(
    content: &str,
    dependencies: &[&str],
    extra_files: &[(&str, &str)],
) -> DownloadedPackage {
    DownloadedPackage {
        content: content.as_bytes().to_vec(),
        dependencies: dependencies.iter().map(|d| d.as_bytes().to_vec()).collect(),
        extra_files: extra_files
            .iter()
            .map(|(name, contents)| (name.as_bytes().to_vec(), contents.as_bytes().to_vec()))
            .collect(),
    }
}

fn remote(
    import_name: &str,
    r#type: ImportMapType,
    version: &str,
    specifier: &str,
) -> ImportMapEntry {
    ImportMapEntry::create_remote(import_name, r#type, "/any", version, specifier, false)
}

/// The recorded `installed.php` of a scenario.
fn recorded(name: &str) -> Vec<u8> {
    let json: &serde_json::Value =
        php2rs_compatibility_tools::test_support::vectors!("downloader.json")
            .unwrap_or_else(|e| panic!("downloader.json: {e}"));
    let encoded = json
        .get(name)
        .and_then(|row| row.get("base64"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or_else(|| panic!("downloader.json has no {name}"));
    php2rs_compatibility_tools::value::base64::decode(encoded.as_bytes())
}

#[test]
fn testDownloadPackagesDownloadsEverythingWithNoInstalled() -> TestResult {
    let root = ScratchDir::new("rpd-no-installed");
    let filesystem = Filesystem::new();
    let remote_package_storage = Arc::new(RemotePackageStorage::new(root.path("/assets/vendor")));

    let entry1 = remote("foo", ImportMapType::Js, "1.0.0", "foo");
    let entry2 = remote("bar.js/file", ImportMapType::Js, "1.0.0", "bar.js/file");
    let entry3 = remote("baz", ImportMapType::Css, "1.0.0", "baz");
    let entry4 = remote(
        "different_specifier",
        ImportMapType::Js,
        "1.0.0",
        "custom_specifier",
    );
    let import_map_entries = ImportMapEntries::new([
        entry1.clone(),
        entry2.clone(),
        entry3.clone(),
        entry4.clone(),
    ]);
    let config_reader = Arc::new(FnImportMapConfig::default().with_entries(import_map_entries));

    let package_resolver = Arc::new(MockResolver {
        contents: vec![
            (
                b"foo".to_vec(),
                downloaded(
                    "foo content",
                    &[],
                    &[("/path/to/extra-file.woff", "extra file contents")],
                ),
            ),
            (b"bar.js/file".to_vec(), downloaded("bar content", &[], &[])),
            (b"baz".to_vec(), downloaded("baz content", &["foo"], &[])),
            (
                b"different_specifier".to_vec(),
                downloaded("different content", &[], &[]),
            ),
        ],
        ..MockResolver::default()
    });

    let downloader = RemotePackageDownloader::new(
        remote_package_storage,
        config_reader,
        Arc::clone(&package_resolver) as _,
    );
    let progress_callback =
        |_: &[u8], _: &str, _: &dyn symfony_http_client::contracts::ResponseInterface, _: usize| {};
    downloader.download_packages(Some(&progress_callback))?;

    assert_eq!(
        package_resolver.download_calls(),
        [(
            vec![
                (b"foo".to_vec(), entry1),
                (b"bar.js/file".to_vec(), entry2),
                (b"baz".to_vec(), entry3),
                (b"different_specifier".to_vec(), entry4),
            ],
            true
        )]
    );

    assert!(exists(&root.path("/assets/vendor/foo/foo.index.js")));
    assert!(exists(&root.path("/assets/vendor/bar.js/file.js")));
    assert!(exists(&root.path("/assets/vendor/baz/baz.index.css")));
    assert_eq!(
        filesystem.read_file(&root.path("/assets/vendor/foo/foo.index.js"))?,
        b"foo content"
    );
    assert!(exists(
        &root.path("/assets/vendor/foo/path/to/extra-file.woff")
    ));
    assert_eq!(
        filesystem.read_file(&root.path("/assets/vendor/foo/path/to/extra-file.woff"))?,
        b"extra file contents"
    );
    assert_eq!(
        filesystem.read_file(&root.path("/assets/vendor/bar.js/file.js"))?,
        b"bar content"
    );
    assert_eq!(
        filesystem.read_file(&root.path("/assets/vendor/baz/baz.index.css"))?,
        b"baz content"
    );
    assert_eq!(
        filesystem
            .read_file(&root.path("/assets/vendor/custom_specifier/custom_specifier.index.js"))?,
        b"different content"
    );

    assert_eq!(
        s(&filesystem.read_file(&root.path("/assets/vendor/installed.php"))?),
        s(&recorded("nothing installed"))
    );
    Ok(())
}

#[test]
fn testPackagesWithCorrectInstalledVersionSkipped() -> TestResult {
    let root = ScratchDir::new("rpd-skipped");
    let filesystem = Filesystem::new();
    filesystem.mkdir(&root.path("/assets/vendor"), 0o777)?;
    // var_export() of upstream's $installed
    filesystem.dump_file(
        &root.path("/assets/vendor/installed.php"),
        b"<?php return array (\n  'foo' => \n  array (\n    'version' => '1.0.0',\n    'dependencies' => \n    array (\n    ),\n    'extraFiles' => \n    array (\n    ),\n  ),\n  'bar.js/file' => \n  array (\n    'version' => '1.0.0',\n    'dependencies' => \n    array (\n    ),\n    'extraFiles' => \n    array (\n    ),\n  ),\n  'baz' => \n  array (\n    'version' => '1.0.0',\n    'dependencies' => \n    array (\n    ),\n    'extraFiles' => \n    array (\n    ),\n  ),\n);",
    )?;

    // matches installed version and file exists
    let entry1 = remote("foo", ImportMapType::Js, "1.0.0", "foo");
    filesystem.dump_file(
        &root.path("/assets/vendor/foo/foo.index.js"),
        b"original foo content",
    )?;
    // matches installed version but file does not exist
    let entry2 = remote("bar.js/file", ImportMapType::Js, "1.0.0", "bar.js/file");
    // does not match installed version
    let entry3 = remote("baz", ImportMapType::Css, "1.1.0", "baz");
    filesystem.dump_file(
        &root.path("/assets/vendor/baz/baz.index.css"),
        b"original baz content",
    )?;
    // matches installed & file exists, but has missing extra file
    let entry4 = remote(
        "has-missing-extra",
        ImportMapType::Js,
        "1.0.0",
        "has-missing-extra",
    );
    let import_map_entries = ImportMapEntries::new([entry1, entry2, entry3, entry4]);
    let config_reader = Arc::new(FnImportMapConfig::default().with_entries(import_map_entries));

    let package_resolver = Arc::new(MockResolver {
        contents: vec![
            (
                b"bar.js/file".to_vec(),
                downloaded("new bar content", &[], &[]),
            ),
            (b"baz".to_vec(), downloaded("new baz content", &[], &[])),
            (
                b"has-missing-extra".to_vec(),
                downloaded(
                    "new content",
                    &[],
                    &[("/path/to/extra-file.woff", "extra file contents")],
                ),
            ),
        ],
        ..MockResolver::default()
    });

    let downloader = RemotePackageDownloader::new(
        Arc::new(RemotePackageStorage::new(root.path("/assets/vendor"))),
        config_reader,
        Arc::clone(&package_resolver) as _,
    );
    downloader.download_packages(None)?;

    assert_eq!(package_resolver.download_calls().len(), 1);
    assert!(exists(&root.path("/assets/vendor/foo/foo.index.js")));
    assert!(exists(&root.path("/assets/vendor/bar.js/file.js")));
    assert!(exists(&root.path("/assets/vendor/baz/baz.index.css")));
    assert_eq!(
        filesystem.read_file(&root.path("/assets/vendor/foo/foo.index.js"))?,
        b"original foo content"
    );
    assert_eq!(
        filesystem.read_file(&root.path("/assets/vendor/bar.js/file.js"))?,
        b"new bar content"
    );
    assert_eq!(
        filesystem.read_file(&root.path("/assets/vendor/baz/baz.index.css"))?,
        b"new baz content"
    );
    assert!(exists(&root.path(
        "/assets/vendor/has-missing-extra/has-missing-extra.index.js"
    )));

    assert_eq!(
        s(&filesystem.read_file(&root.path("/assets/vendor/installed.php"))?),
        s(&recorded("some installed"))
    );
    Ok(())
}

#[rstest]
#[case(
    true,
    "The \"missing-package\" vendor asset is missing. Run \"symfony console importmap:install\"."
)]
#[case(false, " bin/console importmap:install\".")]
fn testMissingDependencySuggestsCurrentLauncher(#[case] symfony_cli: bool, #[case] expected: &str) {
    set_launcher(symfony_cli);
    let root = ScratchDir::new("downloader-launcher");
    let downloader = RemotePackageDownloader::new(
        Arc::new(RemotePackageStorage::new(root.path("/assets/vendor"))),
        Arc::new(FnImportMapConfig::default()),
        Arc::new(MockResolver::default()),
    );

    let error = downloader
        .get_dependencies(b"missing-package")
        .expect_err("the package is missing");
    assert_eq!(
        php2rs_rustfony_asset_mapper::Class::InvalidArgument,
        error.class()
    );
    assert!(
        error.message_lossy().contains(expected),
        "{}",
        error.message_lossy()
    );
}

#[test]
fn testGetVendorDir() {
    let remote_package_storage = Arc::new(RemotePackageStorage::new("/foo/assets/vendor"));
    let downloader = RemotePackageDownloader::new(
        remote_package_storage,
        Arc::new(FnImportMapConfig::default()),
        Arc::new(MockResolver::default()),
    );
    assert_eq!(downloader.get_vendor_dir(), b"/foo/assets/vendor");
}
