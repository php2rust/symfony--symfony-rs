//! Port of ImportMap/JavaScriptImportTest.php.
//!
//! Upstream: symfony/asset-mapper Tests/ImportMap/JavaScriptImportTest.php

use php2rs_rustfony_asset_mapper::import_map::JavaScriptImport;

#[test]
fn testBasicConstruction() {
    let import = JavaScriptImport::new("the-import", "the-asset", "/path/to/the-asset")
        .lazy(true)
        .implicit(true);

    assert_eq!(import.import_name, b"the-import");
    assert!(import.is_lazy);
    assert_eq!(import.asset_logical_path, b"the-asset");
    assert_eq!(import.asset_source_path, b"/path/to/the-asset");
    assert!(import.add_implicitly_to_import_map);
}
