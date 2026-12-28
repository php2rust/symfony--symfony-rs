//! Port of MappedAssetTest.php.
//!
//! Upstream: symfony/asset-mapper Tests/MappedAssetTest.php

use std::sync::Arc;

use php2rs_rustfony_asset_mapper::import_map::JavaScriptImport;
use php2rs_rustfony_asset_mapper::{MappedAsset, MappedAssetArgs};

use crate::common::TestResult;

#[test]
fn testGetLogicalPath() {
    let asset = MappedAsset::new("foo.css");

    assert_eq!(asset.logical_path, b"foo.css");
}

/// `getExtensionTests()`.
const GET_EXTENSION_TESTS: &[(&str, &str, &str)] = &[
    ("simple", "foo.css", "css"),
    ("with_multiple_dot", "foo.css.map", "map"),
    ("with_directory", "foo/bar.css", "css"),
];

#[test]
fn testGetExtension() -> TestResult {
    for (name, filename, expected_extension) in GET_EXTENSION_TESTS {
        let asset = MappedAsset::with(
            "anything",
            MappedAssetArgs {
                public_path_without_digest: Some(filename.as_bytes().to_vec()),
                ..MappedAssetArgs::default()
            },
        );

        assert_eq!(
            asset.public_extension()?,
            expected_extension.as_bytes(),
            "{name}"
        );
    }
    Ok(())
}

#[test]
fn testAddDependencies() {
    let main_asset = MappedAsset::new("file.js");

    let asset_foo = Arc::new(MappedAsset::new("foo.js"));
    main_asset.add_dependency(Arc::clone(&asset_foo));
    main_asset.add_file_dependency("/path/to/foo.js");

    let dependencies = main_asset.dependencies();
    assert_eq!(dependencies.len(), 1);
    assert!(Arc::ptr_eq(&dependencies[0], &asset_foo));
    assert_eq!(
        main_asset.file_dependencies(),
        [b"/path/to/foo.js".to_vec()]
    );
}

#[test]
fn testAddJavaScriptImports() {
    let main_asset = MappedAsset::new("file.js");

    let java_script_import =
        JavaScriptImport::new("/the_import", "foo.js", "/path/to/foo.js").lazy(true);
    main_asset.add_java_script_import(java_script_import.clone());

    assert_eq!(main_asset.java_script_imports(), [java_script_import]);
}
