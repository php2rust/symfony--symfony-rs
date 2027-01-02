//! TraceableTagAwareAdapterTest.php at symfony/cache: the tests of
//! TraceableAdapterTest.php and AdapterTestCase.php it inherits, on the
//! same `TraceableAdapter` pool, and `testInvalidateTags` on a
//! `TraceableTagAwareAdapter`. Upstream skips `testPrune` and the two SQL
//! tests; they are `n/a` in the parity manifest.
//!
//! Upstream: symfony/cache Tests/Adapter/TraceableTagAwareAdapterTest.php Tests/Adapter/TraceableAdapterTest.php Tests/Adapter/AdapterTestCase.php

use std::sync::Arc;

use php2rs_rustfony_cache::{
    FilesystemAdapter, TagAwareAdapter, TagAwareAdapterInterface, TraceableTagAwareAdapter,
};

use crate::adapter_test_case as cases;
use crate::traceable_adapter_test::{self as traceable, create_pool};

/// `createCachePool($defaultLifetime)`: `TraceableAdapterTest`'s pool, in
/// directories of this class's own (the two classes run at the same
/// time and have tests of the same names).
pub struct Case;

impl cases::Case for Case {
    type Pool = php2rs_rustfony_cache::TraceableAdapter;

    const LABEL: &'static str = "traceable-tag-aware";

    fn create(dir: &[u8], default_lifetime: i64) -> php2rs_rustfony_cache::TraceableAdapter {
        <traceable::Case as cases::Case>::create(dir, default_lifetime)
    }
}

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
fn testGetItemMissTrace() {
    traceable::get_item_miss_trace::<Case>();
}

#[test]
fn testGetItemHitTrace() {
    traceable::get_item_hit_trace::<Case>();
}

#[test]
fn testGetItemsMissTrace() {
    traceable::get_items_miss_trace::<Case>();
}

#[test]
fn testHasItemMissTrace() {
    traceable::has_item_miss_trace::<Case>();
}

#[test]
fn testHasItemHitTrace() {
    traceable::has_item_hit_trace::<Case>();
}

#[test]
fn testDeleteItemTrace() {
    traceable::delete_item_trace::<Case>();
}

#[test]
fn testDeleteItemsTrace() {
    traceable::delete_items_trace::<Case>();
}

#[test]
fn testSaveTrace() {
    traceable::save_trace::<Case>();
}

#[test]
fn testSaveDeferredTrace() {
    traceable::save_deferred_trace::<Case>();
}

#[test]
fn testCommitTrace() {
    traceable::commit_trace::<Case>();
}

#[test]
fn testInvalidateTags() {
    let dir = create_pool::<Case>("testInvalidateTags");
    let items = FilesystemAdapter::create(b"", 0, Some(&dir.dir()), None).unwrap();
    let pool = TraceableTagAwareAdapter::new(
        Arc::new(TagAwareAdapter::new(Arc::new(items), None, None)),
        None,
    );
    pool.invalidate_tags(&[b"foo"]).unwrap();
    let calls = pool.get_calls();
    assert_eq!(calls.len(), 1);

    let call = &calls[0];
    assert_eq!(call.name, "invalidateTags");
    assert_eq!(call.hits, 0);
    assert_eq!(call.misses, 0);
    assert!(call.start != 0.0);
    assert!(call.end.is_some_and(|end| end != 0.0));
}
