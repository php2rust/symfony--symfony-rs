//! Port of ImportMap/ImportMapConfigReaderTest.php.
//!
//! The writable directory is a temporary directory per test. importmap.php
//! is read as data (`import_map::php_file`), so the test compares the
//! files' returned arrays through that reader where upstream eval()s them.
//! The provider rows hold upstream's absolute paths, so they are written
//! here with this crate's fixture directory.
//!
//! Upstream: symfony/asset-mapper Tests/ImportMap/ImportMapConfigReaderTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_asset_mapper::import_map::php_file::{self, Returned};
use php2rs_rustfony_asset_mapper::import_map::{
    ImportMapConfig, ImportMapConfigReader, ImportMapEntries, ImportMapEntry, ImportMapType,
    RemotePackageStorage,
};
use rstest::rstest;
use symfony_filesystem::Filesystem;

use crate::common::{
    ScratchDir, StubPackageStorage, TestResult, fixture, os, real_fixture, s, temp_dir, tests_dir,
};

/// `(static fn () => eval('?>'.file_get_contents($path)))()`: the
/// returned array as ordered pairs (`assertSame()` compares the order too).
fn returned_data(path: &[u8]) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
    let source = Filesystem::new().read_file(path)?;
    match php_file::evaluate(&source) {
        Ok(Returned::Value(value)) => Ok(format!("{value:?}")),
        Ok(Returned::Nothing) => Ok("1".to_owned()),
        Err(e) => Err(e.message.into()),
    }
}

fn entries(
    reader: &ImportMapConfigReader,
) -> Result<Vec<ImportMapEntry>, php2rs_rustfony_asset_mapper::Error> {
    Ok(reader.get_entries()?.iter().cloned().collect())
}

#[test]
fn testGetEntriesAndWriteEntries() -> TestResult {
    let dir = ScratchDir::new("imcr-entries");
    let import_map = "<?php\nreturn [\n    'entry_point' => [\n        'path' => 'entry.js',\n        'entrypoint' => true,\n    ],\n    'local_package' => [\n        'path' => 'app.js',\n    ],\n    'package/with_file.js' => [\n        'version' => '1.0.0',\n    ],\n    'raw_esm_package' => [\n        'version' => '2.0.0',\n        'esm' => false,\n    ],\n    'remote_package' => [\n        'version' => '3.2.1',\n    ],\n    'type_css' => [\n        'path' => 'styles/app.css',\n        'type' => 'css',\n    ],\n];";
    let path = dir.path("/importmap.php");
    Filesystem::new().dump_file(&path, import_map.as_bytes())?;

    let reader = ImportMapConfigReader::new(path.clone(), Arc::new(StubPackageStorage));
    let entries_object = reader.get_entries()?;
    let all_entries = entries(&reader)?;
    assert_eq!(all_entries.len(), 6);

    let local_package_entry = &all_entries[1];
    assert!(!local_package_entry.is_remote_package());
    assert_eq!(local_package_entry.path, b"app.js");

    let package_with_file_entry = &all_entries[2];
    assert_eq!(
        package_with_file_entry.package_module_specifier.as_deref(),
        Some(b"package/with_file.js".as_slice())
    );

    let raw_esm_entry = &all_entries[3];
    assert!(!raw_esm_entry.use_esm);

    let remote_package_entry = &all_entries[4];
    assert_eq!(remote_package_entry.import_name, b"remote_package");
    assert_eq!(
        remote_package_entry.path,
        b"/path/to/vendor/remote_package.js"
    );
    assert_eq!(
        remote_package_entry.version.as_deref(),
        Some(b"3.2.1".as_slice())
    );
    assert_eq!(remote_package_entry.r#type.value(), "js");
    assert!(!remote_package_entry.is_entrypoint);
    assert_eq!(
        remote_package_entry.package_module_specifier.as_deref(),
        Some(b"remote_package".as_slice())
    );

    let type_css_entry = &all_entries[5];
    assert_eq!(type_css_entry.r#type.value(), "css");

    // now save the original raw data from importmap.php and delete the file
    let original_import_map_data = returned_data(&path)?;
    std::fs::remove_file(os(&path))?;
    // dump the entries back to the file
    reader.write_entries(entries_object)?;
    let new_import_map_data = returned_data(&path)?;

    assert_eq!(original_import_map_data, new_import_map_data);
    Ok(())
}

/// `getAlphabeticalEntriesTests()`.
#[rstest]
#[case::ascending(["alpha", "beta", "delta", "gamma"])]
#[case::descending(["gamma", "delta", "beta", "alpha"])]
#[case::random(["delta", "beta", "alpha", "gamma"])]
fn testWriteEntriesEstablishesAlphabeticalEntryOrder(#[case] names: [&str; 4]) -> TestResult {
    let dir = ScratchDir::new("imcr-order");
    let import_map_path = dir.path("/importmap.php");
    let config_reader = ImportMapConfigReader::new(
        import_map_path.clone(),
        Arc::new(RemotePackageStorage::new(temp_dir())),
    );

    config_reader.write_entries(ImportMapEntries::new(names.map(|name| {
        ImportMapEntry::create_local(name, ImportMapType::Js, format!("{name}.js"), false)
    })))?;

    let keys = match php_file::evaluate(&Filesystem::new().read_file(&import_map_path)?) {
        Ok(Returned::Value(Value::Array(data))) => {
            data.keys().map(|key| s(&key.bytes())).collect::<Vec<_>>()
        }
        _ => Vec::new(),
    };
    assert_eq!(vec!["alpha", "beta", "delta", "gamma"], keys);
    Ok(())
}

#[test]
fn testConvertPathToFilesystemPath() -> TestResult {
    let config_reader = ImportMapConfigReader::new(
        real_fixture("/importmap.php"),
        Arc::new(RemotePackageStorage::new(temp_dir())),
    );
    // getPathToFilesystemPathTests()
    let rows: [(&str, &[u8], Vec<u8>); 2] = [
        ("no change", b"dir1/file2.js", b"dir1/file2.js".to_vec()),
        (
            "prefixed with relative period",
            b"./dir1/file2.js",
            [real_fixture("").as_slice(), b"/dir1/file2.js"].concat(),
        ),
    ];
    for (name, path, expected_path) in rows {
        assert_eq!(
            s(&config_reader.convert_path_to_filesystem_path(path)?),
            s(&expected_path),
            "{name}"
        );
    }
    Ok(())
}

/// A `getFilesystemPathToPathTests()` row: name, path, expected path.
type Row<'a> = (&'a str, Vec<u8>, Option<&'a [u8]>);

#[test]
fn testConvertFilesystemPathToPath() {
    let config_reader = ImportMapConfigReader::new(
        fixture("/importmap.php"),
        Arc::new(RemotePackageStorage::new(temp_dir())),
    );
    // getFilesystemPathToPathTests()
    let this_file = [tests_dir().as_slice(), b"/import_map_config_reader_test.rs"].concat();
    let rows: [Row; 2] = [
        ("not in root directory", this_file, None),
        (
            "converted to relative path",
            [tests_dir().as_slice(), b"/Fixtures/dir1/file2.js"].concat(),
            Some(b"./dir1/file2.js"),
        ),
    ];
    for (name, path, expected_path) in rows {
        assert_eq!(
            config_reader.convert_filesystem_path_to_path(&path),
            expected_path.map(<[u8]>::to_vec),
            "{name}"
        );
    }
}

#[test]
fn testFindRootImportMapEntry() -> TestResult {
    let config_reader = ImportMapConfigReader::new(
        fixture("/importmap.php"),
        Arc::new(RemotePackageStorage::new(temp_dir())),
    );
    let entry = config_reader
        .find_root_import_map_entry(b"file2")?
        .unwrap_or_else(|| panic!("no file2 entry"));
    assert_eq!(entry.import_name, b"file2");
    assert_eq!(entry.path, b"file2.js");
    Ok(())
}

#[test]
fn testGetEntriesThrowsWhenImportmapDoesNotReturnArray() -> TestResult {
    let dir = ScratchDir::new("imcr-not-array");
    let config_path = dir.path("/importmap.php");
    Filesystem::new().dump_file(&config_path, b"<?php\n")?;

    let reader = ImportMapConfigReader::new(config_path.clone(), Arc::new(StubPackageStorage));

    let e = reader
        .get_entries()
        .err()
        .unwrap_or_else(|| panic!("no exception"));
    assert!(e.class().is_runtime());
    assert!(e.message_lossy().contains(&format!(
        "The \"{}\" file must return an array, got \"int\".",
        s(&config_path)
    )));
    Ok(())
}

#[test]
fn testGetEntriesThrowsOnUnknownTypeValue() -> TestResult {
    let dir = ScratchDir::new("imcr-type");
    let config_path = dir.path("/importmap.php");
    Filesystem::new().dump_file(
        &config_path,
        b"<?php\nreturn [\n    'app' => [\n        'path' => 'app.js',\n        'type' => 'wat',\n    ],\n];",
    )?;

    let reader = ImportMapConfigReader::new(config_path, Arc::new(StubPackageStorage));

    let e = reader
        .get_entries()
        .err()
        .unwrap_or_else(|| panic!("no exception"));
    assert!(e.class().is_runtime());
    assert!(e.message_lossy().contains(
        "The importmap entry \"app\" has an invalid \"type\" value \"wat\". Valid values are: \"js\", \"css\", \"json\"."
    ));
    Ok(())
}

/// Upstream also counts the declared parameters of `createRemoteEntry()`:
/// the sixth is not declared there, for child classes. Here it is an
/// argument of the trait.
#[test]
fn testCreateRemoteEntryUsesEsmByDefault() {
    let reader = ImportMapConfigReader::new(
        fixture("/importmap.php"),
        Arc::new(RemotePackageStorage::new(temp_dir())),
    );
    let entry = |use_esm| {
        reader.create_remote_entry(
            b"lodash",
            ImportMapType::Js,
            b"1.2.3",
            b"lodash",
            false,
            use_esm,
        )
    };

    assert!(ImportMapEntry::create_remote("a", ImportMapType::Js, "a", "1", "a", false).use_esm);
    assert!(entry(true).use_esm);
    assert!(!entry(false).use_esm);
}

/// Not in upstream: PHP code beyond a returned array (upstream's
/// testGetEntriesRunsImportmapWithoutClassScope) is refused with its
/// location.
#[test]
fn importmap_code_is_refused_with_location() -> TestResult {
    let dir = ScratchDir::new("imcr-code");
    let config_path = dir.path("/importmap.php");
    Filesystem::new().dump_file(
        &config_path,
        b"<?php\n$scope = (new \\ReflectionFunction(static fn () => null))->getClosureScopeClass();\n\nreturn [];",
    )?;

    let reader = ImportMapConfigReader::new(config_path.clone(), Arc::new(StubPackageStorage));

    let e = reader
        .get_entries()
        .err()
        .unwrap_or_else(|| panic!("no exception"));
    assert_eq!(e.class(), php2rs_rustfony_asset_mapper::Class::Unsupported);
    assert!(
        e.message_lossy()
            .starts_with(&format!("{}:2:", s(&config_path))),
        "{}",
        e.message_lossy()
    );
    Ok(())
}
