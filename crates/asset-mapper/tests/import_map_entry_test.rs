//! Port of ImportMap/ImportMapEntryTest.php.
//!
//! The provider rows are recorded (tests/data/providers.json).
//!
//! Upstream: symfony/asset-mapper Tests/ImportMap/ImportMapEntryTest.php

use php2rs_rustfony_asset_mapper::import_map::{ImportMapEntry, ImportMapType};

use crate::common::{bytes, provider, s};

#[test]
fn testCreateLocal() {
    let entry = ImportMapEntry::create_local("foo", ImportMapType::Js, "foo.js", true);
    assert_eq!(entry.import_name, b"foo");
    assert_eq!(entry.r#type, ImportMapType::Js);
    assert_eq!(entry.path, b"foo.js");
    assert!(entry.is_entrypoint);
    assert!(!entry.is_remote_package());
}

#[test]
fn testCreateRemote() {
    let entry =
        ImportMapEntry::create_remote("foo", ImportMapType::Js, "foo.js", "1.0.0", "foo/bar", true);
    assert_eq!(entry.import_name, b"foo");
    assert_eq!(entry.r#type, ImportMapType::Js);
    assert_eq!(entry.path, b"foo.js");
    assert!(entry.is_entrypoint);
    assert!(entry.is_remote_package());
    assert_eq!(entry.version.as_deref(), Some(b"1.0.0".as_slice()));
    assert_eq!(
        entry.package_module_specifier.as_deref(),
        Some(b"foo/bar".as_slice())
    );
}

#[test]
fn testSplitPackageNameAndFilePath() {
    for (name, args) in provider("ImportMapEntryTest", "testSplitPackageNameAndFilePath") {
        let (package_module_specifier, expected_package, expected_path) =
            (bytes(&args[0]), bytes(&args[1]), bytes(&args[2]));
        let (actual_package, actual_path) =
            ImportMapEntry::split_package_name_and_file_path(&package_module_specifier);
        assert_eq!(s(&actual_package), s(&expected_package), "{name}");
        assert_eq!(s(&actual_path), s(&expected_path), "{name}");
    }
}

#[test]
fn testGetPackageNameAndPackagePath() {
    let entry =
        ImportMapEntry::create_remote("foo", ImportMapType::Js, "foo.js", "1.0.0", "foo/bar", true);
    assert_eq!(entry.get_package_name(), b"foo");
    assert_eq!(entry.get_package_path_string(), b"/bar");
}
