//! FilesystemAdapterTest.php at symfony/cache: `new FilesystemAdapter('',
//! $defaultLifetime)`, with the AdapterTestCase.php tests it inherits
//! (`adapter_test_case`). Upstream skips the two SQL tests; they are
//! `n/a` in the parity manifest. `isPruned()` checks the item's file, as
//! upstream's does through `getFile()`.
//!
//! Upstream: symfony/cache Tests/Adapter/FilesystemAdapterTest.php Tests/Adapter/AdapterTestCase.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_cache::abstract_adapter::Backend as _;
use php2rs_rustfony_cache::{AdapterInterface as _, FilesystemAdapter};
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
fn testDeleteItemsKeepsDeferredItemsWhenAKeyIsInvalid() {
    cases::test_delete_items_keeps_deferred_items_when_a_key_is_invalid::<Case>();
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

/// `testClearPrefixKeepsUnrelatedDeferredUpdates`.
pub fn clear_prefix_keeps_unrelated_deferred_updates<C: cases::Case>() {
    let cache = cases::create_cache_pool::<C>("testClearPrefixKeepsUnrelatedDeferredUpdates");
    let item = |key: &[u8], value: &str| {
        let mut item = cache.get_item(key).unwrap();
        item.set(Value::from(value));
        item
    };
    cache.save(&item(b"orders", "old"));
    cache.save_deferred(&item(b"orders", "new"));
    cache.save_deferred(&item(b"products", "discard"));

    assert!(cache.clear_prefix(b"prod"));
    assert!(cache.commit());
    assert_eq!(Value::from("new"), cache.get_item(b"orders").unwrap().get());
    assert!(!cache.has_item(b"products").unwrap());
}

#[test]
fn testClearPrefixKeepsUnrelatedDeferredUpdates() {
    clear_prefix_keeps_unrelated_deferred_updates::<Case>();
}

/// `testFailedWriteRemovesPartialFile` in the separate process.
#[cfg(unix)]
pub fn failed_write_removes_partial_file(test: &str) {
    let directory = removed_directory(test);
    let pool = in_directory(&directory);
    let mut item = pool.get_item(b"report").unwrap();
    item.set(Value::from("x".repeat(131_072)));

    assert!(!pool.save(&item));
    let files = std::fs::read_dir(directory.join("ns")).unwrap();
    assert_eq!(
        0,
        files
            .filter(|f| f.as_ref().unwrap().path().is_file())
            .count()
    );
    std::fs::remove_dir_all(directory).unwrap();
}

#[cfg(unix)]
#[test]
fn testFailedWriteRemovesPartialFile() {
    if cases::with_limited_file_size("filesystem_adapter_test::testFailedWriteRemovesPartialFile") {
        failed_write_removes_partial_file("testFailedWriteRemovesPartialFile");
    }
}

/// `testFailedRemovalOfExpiredItemFailsCommit`.
pub fn failed_removal_of_expired_item(test: &str) {
    let pool = cases::create_cache_pool::<Case>(test);
    cases::failed_removal_of_expired_item_fails_commit(pool.backend().duplicate());
}

#[test]
fn testFailedRemovalOfExpiredItemFailsCommit() {
    failed_removal_of_expired_item("testFailedRemovalOfExpiredItemFailsCommit");
}
