//! PhpFilesAdapterTest.php at symfony/cache: `new PhpFilesAdapter('sf-cache')`, with
//! the AdapterTestCase.php tests it inherits (`adapter_test_case`).
//! Upstream skips `testDefaultLifeTime` (`"PhpFilesAdapter does not allow
//! configuring a default lifetime."`) and the two SQL tests; they are `n/a`
//! in the parity manifest. There is no `OPcache`: every read is of the file.
//!
//! Upstream: symfony/cache Tests/Adapter/PhpFilesAdapterTest.php Tests/Adapter/AdapterTestCase.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_cache::PhpFilesAdapter;
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};

use crate::adapter_test_case as cases;

type Case = cases::PhpFilesCase<false>;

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

fn save(pool: &PhpFilesAdapter, value: &str) {
    let mut item = pool.get_item(b"foo").unwrap();
    item.set(Value::from(value));
    pool.save(&item);
}

#[test]
fn testHitWhenOpcacheDoesNotHoldTheFile() {
    let pool = cases::create_cache_pool::<Case>("testHitWhenOpcacheDoesNotHoldTheFile");
    let another = || <Case as cases::Case>::create(&pool.dir(), 0);

    save(&pool, "bar");
    assert!(another().has_item(b"foo").unwrap());

    save(&pool, "baz");
    assert_eq!(
        Value::from("baz"),
        another().get_item(b"foo").unwrap().get()
    );
}
