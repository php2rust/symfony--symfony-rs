//! Port of ImportMap/RemotePackageStorageTest.php.
//!
//! The writable root is a temporary directory per test.
//! `getDownloadPathTests()` is written here: its rows hold `ImportMapType`
//! cases.
//!
//! Upstream: symfony/asset-mapper Tests/ImportMap/RemotePackageStorageTest.php

use php2rs_rustfony_asset_mapper::import_map::{
    ImportMapEntry, ImportMapType, RemotePackageStorage, RemotePackageStore,
};
use symfony_filesystem::Filesystem;
use symfony_finder::fs;

use crate::common::{ScratchDir, TestResult, exists, s};
#[cfg(unix)]
use crate::common::{os, touch};

fn entry() -> ImportMapEntry {
    ImportMapEntry::create_remote(
        "foo",
        ImportMapType::Js,
        "/does/not/matter",
        "1.0.0",
        "module_specifier",
        false,
    )
}

fn storage(root: &ScratchDir) -> RemotePackageStorage {
    RemotePackageStorage::new(root.path("/assets/vendor"))
}

#[test]
fn testGetStorageDir() -> TestResult {
    let root = ScratchDir::new("rps-dir");
    Filesystem::new().mkdir(&root.path("/assets/vendor"), 0o777)?;
    let storage = storage(&root);
    assert_eq!(
        fs::realpath(&root.path("/assets/vendor")),
        fs::realpath(&storage.get_storage_dir())
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn testSaveThrowsWhenFailing() -> TestResult {
    use std::os::unix::fs::PermissionsExt;

    let root = ScratchDir::new("rps-fail");
    let filesystem = Filesystem::new();
    let vendor_dir = root.path("/assets/acme/vendor");
    let module_dir = [vendor_dir.as_slice(), b"/module_specifier/"].concat();
    filesystem.mkdir(&module_dir, 0o777)?;
    let file = [
        vendor_dir.as_slice(),
        b"/module_specifier/module_specifier.index.js",
    ]
    .concat();
    touch(&file);
    let set_mode =
        |mode| std::fs::set_permissions(os(&module_dir), std::fs::Permissions::from_mode(mode));
    set_mode(0o555)?;
    // upstream's chmod() does not bind root (PHPUnit runs as a user)
    let binds = std::fs::File::create(os(&[module_dir.as_slice(), b"probe"].concat())).is_err();

    let storage = RemotePackageStorage::new(vendor_dir);
    let result = storage.save(&entry(), b"any content");
    set_mode(0o777)?;
    if !binds {
        return Ok(());
    }

    let e = result.err().unwrap_or_else(|| panic!("no exception"));
    assert!(e.class().is_runtime());
    assert!(
        e.message_lossy()
            .contains(&format!("Failed to write file \"{}\".", s(&file)))
    );
    Ok(())
}

#[test]
fn testIsDownloaded() -> TestResult {
    let root = ScratchDir::new("rps-downloaded");
    let storage = storage(&root);
    assert!(!storage.is_downloaded(&entry())?);

    let target_path = root.path("/assets/vendor/module_specifier/module_specifier.index.js");
    Filesystem::new().dump_file(&target_path, b"any content")?;
    assert!(storage.is_downloaded(&entry())?);
    Ok(())
}

#[test]
fn testIsExtraFileDownloaded() -> TestResult {
    let root = ScratchDir::new("rps-extra-downloaded");
    let storage = storage(&root);
    assert!(!storage.is_extra_file_downloaded(&entry(), b"/path/to/extra.woff")?);

    let target_path = root.path("/assets/vendor/module_specifier/path/to/extra.woff");
    Filesystem::new().dump_file(&target_path, b"any content")?;
    assert!(storage.is_extra_file_downloaded(&entry(), b"/path/to/extra.woff")?);
    Ok(())
}

#[test]
fn testSave() -> TestResult {
    let root = ScratchDir::new("rps-save");
    let storage = storage(&root);
    storage.save(&entry(), b"any content")?;
    let target_path = root.path("/assets/vendor/module_specifier/module_specifier.index.js");
    assert!(exists(&target_path));
    assert_eq!(Filesystem::new().read_file(&target_path)?, b"any content");
    Ok(())
}

#[test]
fn testSaveExtraFile() -> TestResult {
    let root = ScratchDir::new("rps-save-extra");
    let storage = storage(&root);
    storage.save_extra_file(&entry(), b"/path/to/extra-file.woff2", b"any content")?;
    let target_path = root.path("/assets/vendor/module_specifier/path/to/extra-file.woff2");
    assert!(exists(&target_path));
    assert_eq!(Filesystem::new().read_file(&target_path)?, b"any content");
    Ok(())
}

/// `getDownloadPathTests()`.
const GET_DOWNLOAD_PATH_TESTS: &[(&str, &str, ImportMapType, &str)] = &[
    (
        "javascript bare package",
        "foo",
        ImportMapType::Js,
        "/assets/vendor/foo/foo.index.js",
    ),
    (
        "javascript package with path",
        "foo/bar",
        ImportMapType::Js,
        "/assets/vendor/foo/bar.js",
    ),
    (
        "javascript package with path and extension",
        "foo/bar.js",
        ImportMapType::Js,
        "/assets/vendor/foo/bar.js",
    ),
    (
        "CSS package with path",
        "foo/bar",
        ImportMapType::Css,
        "/assets/vendor/foo/bar.css",
    ),
    (
        "javascript package with dot segments in its path",
        "foo/../../../bar@1.0.0/bar.js",
        ImportMapType::Js,
        "/assets/vendor/bar@1.0.0/bar.js",
    ),
];

#[test]
fn testGetDownloadedPath() {
    let root = ScratchDir::new("rps-path");
    let storage = storage(&root);
    for (name, package_module_specifier, import_map_type, expected_path) in GET_DOWNLOAD_PATH_TESTS
    {
        assert_eq!(
            s(&storage.get_download_path(package_module_specifier.as_bytes(), *import_map_type)),
            s(&root.path(expected_path)),
            "{name}"
        );
    }
}

#[test]
fn testSaveExtraFileKeepsItInThePackageDirectory() -> TestResult {
    let root = ScratchDir::new("rps-save-extra-dots");
    let storage = storage(&root);
    storage.save_extra_file(&entry(), b"../../extra-file.woff2", b"any content")?;
    let target_path = root.path("/assets/vendor/module_specifier/extra-file.woff2");
    assert!(exists(&target_path));
    assert!(storage.is_extra_file_downloaded(&entry(), b"../../extra-file.woff2")?);
    assert!(!exists(&root.path("/extra-file.woff2")));
    Ok(())
}
