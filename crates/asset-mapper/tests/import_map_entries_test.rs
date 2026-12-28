//! Port of ImportMap/ImportMapEntriesTest.php.
//!
//! Upstream: symfony/asset-mapper Tests/ImportMap/ImportMapEntriesTest.php

use php2rs_rustfony_asset_mapper::import_map::{ImportMapEntries, ImportMapEntry, ImportMapType};

use crate::common::TestResult;

#[test]
fn testGetIterator() {
    let entry1 = ImportMapEntry::create_local("entry1", ImportMapType::Js, "path1", true);
    let entry2 = ImportMapEntry::create_local("entry2", ImportMapType::Css, "path2", false);

    let mut entries = ImportMapEntries::new([entry1.clone()]);
    entries.add(entry2.clone());

    let actual: Vec<ImportMapEntry> = entries.iter().cloned().collect();
    assert_eq!(actual, [entry1, entry2]);
}

#[test]
fn testHas() {
    let entries = ImportMapEntries::new([ImportMapEntry::create_local(
        "entry1",
        ImportMapType::Js,
        "path1",
        true,
    )]);

    assert!(entries.has(b"entry1"));
    assert!(!entries.has(b"entry2"));
}

#[test]
fn testGet() -> TestResult {
    let entry = ImportMapEntry::create_local("entry1", ImportMapType::Js, "path1", false);
    let entries = ImportMapEntries::new([entry.clone()]);

    assert_eq!(entries.get(b"entry1")?, &entry);
    Ok(())
}

#[test]
fn testRemove() {
    let mut entries = ImportMapEntries::new([ImportMapEntry::create_local(
        "entry1",
        ImportMapType::Js,
        "path1",
        true,
    )]);
    entries.remove(b"entry1");

    assert!(!entries.has(b"entry1"));
}
