//! FilesystemAdapterTest.php at symfony/cache: `new FilesystemAdapter('',
//! $defaultLifetime)`, with the AdapterTestCase.php tests it inherits
//! (`adapter_test_case`). Upstream skips the two SQL tests; they are
//! `n/a` in the parity manifest. `isPruned()` checks the item's file, as
//! upstream's does through `getFile()`.
//!
//! Upstream: symfony/cache Tests/Adapter/FilesystemAdapterTest.php Tests/Adapter/AdapterTestCase.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_cache::FilesystemAdapter;
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};

use crate::adapter_test_case as cases;

type Case = cases::FilesystemCase;

#[test]
fn testGet() {
    cases::test_get::<Case>();
}

#[test]
fn testRecursiveGet() {
    cases::test_recursive_get::<Case>();
}

#[test]
fn testDontSaveWhenAskedNotTo() {
    cases::test_dont_save_when_asked_not_to::<Case>();
}

#[test]
fn testGetMetadata() {
    cases::test_get_metadata::<Case>();
}

#[test]
fn testGetReportsFailedSaves() {
    cases::test_get_reports_failed_saves::<Case>();
}

#[test]
fn testExpiration() {
    cases::test_expiration::<Case>();
}

#[test]
fn testNotUnserializable() {
    cases::test_not_unserializable::<Case>();
}

#[test]
fn testPrune() {
    cases::test_prune::<Case>();
}

#[test]
fn testClearPrefix() {
    cases::test_clear_prefix::<Case>();
}

#[test]
fn testClearPrefixWithUnderscore() {
    cases::test_clear_prefix_with_underscore::<Case>();
}

#[test]
fn testClearWithInvalidPrefix() {
    cases::test_clear_with_invalid_prefix::<Case>();
}

#[test]
fn testWeirdDataMatchingMetadataWrappedValues() {
    cases::test_weird_data_matching_metadata_wrapped_values::<Case>();
}

#[test]
fn testInvalidKeyWithoutAssertions() {
    cases::test_invalid_key_without_assertions::<Case>();
}

#[test]
fn testNullByteInKey() {
    cases::test_null_byte_in_key::<Case>();
}

#[test]
fn testNumericKeysWorkAfterMemoryLeakPrevention() {
    cases::test_numeric_keys_work_after_memory_leak_prevention::<Case>();
}

#[test]
fn testErrorsDontInvalidate() {
    cases::test_errors_dont_invalidate::<Case>();
}

#[test]
fn testNamespaces() {
    cases::test_namespaces::<Case>();
}

#[test]
fn testDefaultLifeTime() {
    cases::test_default_life_time::<Case>();
}

#[test]
fn testDeleteItemsWhenUnlinkFails() {
    cases::test_delete_items_when_unlink_fails::<Case>();
}

#[cfg(unix)]
#[test]
fn testDeleteItemsWhenFileIsNotReadable() {
    cases::test_delete_items_when_file_is_not_readable::<Case>();
}

/// `sys_get_temp_dir().'/symfony-cache/'.__FUNCTION__`, removed.
fn removed_directory(test: &str) -> std::path::PathBuf {
    let directory = std::env::temp_dir().join(format!(
        "symfony-rs-filesystem-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    directory
}

fn in_directory(directory: &std::path::Path) -> FilesystemAdapter {
    let directory = php2rs_compatibility_tools::value::path::from_path(directory);
    FilesystemAdapter::create(b"ns", 0, Some(&directory), None).unwrap()
}

#[test]
fn testConstructorCreatesTheDirectory() {
    let directory = removed_directory("testConstructorCreatesTheDirectory");

    in_directory(&directory);

    assert!(directory.join("ns").is_dir());
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn testSaveWhenTheDirectoryWasRemoved() {
    let directory = removed_directory("testSaveWhenTheDirectoryWasRemoved");
    let cache = in_directory(&directory);
    std::fs::remove_dir_all(&directory).unwrap();

    let mut item = cache.get_item(b"foo").unwrap();
    item.set(Value::from("bar"));
    assert!(cache.save(&item));
    assert_eq!(
        Value::from("bar"),
        in_directory(&directory).get_item(b"foo").unwrap().get()
    );
    std::fs::remove_dir_all(directory).unwrap();
}
