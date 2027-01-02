//! TraceableAdapterTest.php at symfony/cache: `new TraceableAdapter(new
//! FilesystemAdapter('', $defaultLifetime))`, with the AdapterTestCase.php
//! tests it inherits (`adapter_test_case`). Upstream skips `testPrune`
//! and the two SQL tests; they are `n/a` in the parity manifest. The
//! trace tests are functions that TraceableTagAwareAdapterTest.php
//! inherits too.
//!
//! Upstream: symfony/cache Tests/Adapter/TraceableAdapterTest.php Tests/Adapter/AdapterTestCase.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_cache::traceable_adapter::TraceableAdapterEvent;
use php2rs_rustfony_cache::{FilesystemAdapter, ResettableInterface as _, TraceableAdapter};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};

use crate::adapter_test_case::{self as cases, Pool, create_cache_pool};
use crate::reset_adapters::reset_forwards_the_shutdown_flag;

/// `createCachePool($defaultLifetime)`.
pub struct Case;

impl cases::Case for Case {
    type Pool = TraceableAdapter;

    const LABEL: &'static str = "traceable";

    fn create(dir: &[u8], default_lifetime: i64) -> TraceableAdapter {
        let pool = FilesystemAdapter::create(b"", default_lifetime, Some(dir), None).unwrap();
        TraceableAdapter::new(Arc::new(pool), None)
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

/// `getCalls()[$index]`, with the count of calls checked.
fn call(pool: &TraceableAdapter, count: usize, index: usize) -> TraceableAdapterEvent {
    let calls = pool.get_calls();
    assert_eq!(calls.len(), count);
    calls[index].clone()
}

fn result(pairs: &[(&str, Value)]) -> Value {
    Value::Array(PhpArray::from_iter(
        pairs.iter().map(|(k, v)| (Key::from(*k), v.clone())),
    ))
}

fn assert_timed(call: &TraceableAdapterEvent) {
    assert!(call.start != 0.0);
    assert!(call.end.is_some_and(|end| end != 0.0));
}

/// `createCachePool()` of the test class `C`: each class has its own
/// directories, as the test binary runs the classes at the same time.
pub fn create_pool<C: cases::Case<Pool = TraceableAdapter>>(test: &str) -> Pool<TraceableAdapter> {
    create_cache_pool::<C>(test)
}

pub fn get_item_miss_trace<C: cases::Case<Pool = TraceableAdapter>>() {
    let pool = create_pool::<C>("testGetItemMissTrace");
    pool.get_item(b"k").unwrap();
    let call = call(&pool, 1, 0);
    assert_eq!(call.name, "getItem");
    assert_eq!(call.result, result(&[("k", Value::Bool(false))]));
    assert_eq!(call.hits, 0);
    assert_eq!(call.misses, 1);
    assert_timed(&call);
}

pub fn get_item_hit_trace<C: cases::Case<Pool = TraceableAdapter>>() {
    let pool = create_pool::<C>("testGetItemHitTrace");
    let mut item = pool.get_item(b"k").unwrap();
    item.set(Value::from("foo"));
    pool.save(&item);
    pool.get_item(b"k").unwrap();
    let call = call(&pool, 3, 2);
    assert_eq!(call.hits, 1);
    assert_eq!(call.misses, 0);
}

pub fn get_items_miss_trace<C: cases::Case<Pool = TraceableAdapter>>() {
    let pool = create_pool::<C>("testGetItemsMissTrace");
    let arg: [&[u8]; 2] = [b"k0", b"k1"];
    let items = pool.get_items(&arg).unwrap();
    for _item in items {}
    let call = call(&pool, 1, 0);
    assert_eq!(call.name, "getItems");
    assert_eq!(
        call.result,
        result(&[("k0", Value::Bool(false)), ("k1", Value::Bool(false))])
    );
    assert_eq!(call.misses, 2);
    assert_timed(&call);
}

pub fn has_item_miss_trace<C: cases::Case<Pool = TraceableAdapter>>() {
    let pool = create_pool::<C>("testHasItemMissTrace");
    pool.has_item(b"k").unwrap();
    let call = call(&pool, 1, 0);
    assert_eq!(call.name, "hasItem");
    assert_eq!(call.result, result(&[("k", Value::Bool(false))]));
    assert_timed(&call);
}

pub fn has_item_hit_trace<C: cases::Case<Pool = TraceableAdapter>>() {
    let pool = create_pool::<C>("testHasItemHitTrace");
    let mut item = pool.get_item(b"k").unwrap();
    item.set(Value::from("foo"));
    pool.save(&item);
    pool.has_item(b"k").unwrap();
    let call = call(&pool, 3, 2);
    assert_eq!(call.name, "hasItem");
    assert_eq!(call.result, result(&[("k", Value::Bool(true))]));
    assert_timed(&call);
}

pub fn delete_item_trace<C: cases::Case<Pool = TraceableAdapter>>() {
    let pool = create_pool::<C>("testDeleteItemTrace");
    pool.delete_item(b"k").unwrap();
    let call = call(&pool, 1, 0);
    assert_eq!(call.name, "deleteItem");
    assert_eq!(call.result, result(&[("k", Value::Bool(true))]));
    assert_eq!(call.hits, 0);
    assert_eq!(call.misses, 0);
    assert_timed(&call);
}

pub fn delete_items_trace<C: cases::Case<Pool = TraceableAdapter>>() {
    let pool = create_pool::<C>("testDeleteItemsTrace");
    let arg: [&[u8]; 2] = [b"k0", b"k1"];
    pool.delete_items(&arg).unwrap();
    let call = call(&pool, 1, 0);
    assert_eq!(call.name, "deleteItems");
    let keys = Value::Array(PhpArray::from_iter([
        (Key::Int(0), Value::from("k0")),
        (Key::Int(1), Value::from("k1")),
    ]));
    assert_eq!(
        call.result,
        result(&[("keys", keys), ("result", Value::Bool(true))])
    );
    assert_eq!(call.hits, 0);
    assert_eq!(call.misses, 0);
    assert_timed(&call);
}

pub fn save_trace<C: cases::Case<Pool = TraceableAdapter>>() {
    let pool = create_pool::<C>("testSaveTrace");
    let mut item = pool.get_item(b"k").unwrap();
    item.set(Value::from("foo"));
    pool.save(&item);
    let call = call(&pool, 2, 1);
    assert_eq!(call.name, "save");
    assert_eq!(call.result, result(&[("k", Value::Bool(true))]));
    assert_eq!(call.hits, 0);
    assert_eq!(call.misses, 0);
    assert_timed(&call);
}

pub fn save_deferred_trace<C: cases::Case<Pool = TraceableAdapter>>() {
    let pool = create_pool::<C>("testSaveDeferredTrace");
    let mut item = pool.get_item(b"k").unwrap();
    item.set(Value::from("foo"));
    pool.save_deferred(&item);
    let call = call(&pool, 2, 1);
    assert_eq!(call.name, "saveDeferred");
    assert_eq!(call.result, result(&[("k", Value::Bool(true))]));
    assert_eq!(call.hits, 0);
    assert_eq!(call.misses, 0);
    assert_timed(&call);
}

pub fn commit_trace<C: cases::Case<Pool = TraceableAdapter>>() {
    let pool = create_pool::<C>("testCommitTrace");
    pool.commit();
    let call = call(&pool, 1, 0);
    assert_eq!(call.name, "commit");
    assert_eq!(call.result, Value::Bool(true));
    assert_eq!(call.hits, 0);
    assert_eq!(call.misses, 0);
    assert_timed(&call);
}

#[test]
fn testGetItemMissTrace() {
    get_item_miss_trace::<Case>();
}

#[test]
fn testGetItemHitTrace() {
    get_item_hit_trace::<Case>();
}

#[test]
fn testGetItemsMissTrace() {
    get_items_miss_trace::<Case>();
}

#[test]
fn testHasItemMissTrace() {
    has_item_miss_trace::<Case>();
}

#[test]
fn testHasItemHitTrace() {
    has_item_hit_trace::<Case>();
}

#[test]
fn testDeleteItemTrace() {
    delete_item_trace::<Case>();
}

#[test]
fn testDeleteItemsTrace() {
    delete_items_trace::<Case>();
}

#[test]
fn testSaveTrace() {
    save_trace::<Case>();
}

#[test]
fn testSaveDeferredTrace() {
    save_deferred_trace::<Case>();
}

#[test]
fn testCommitTrace() {
    commit_trace::<Case>();
}

#[test]
fn testResetForwardsTheShutdownFlagToShutdownAwarePoolsOnly() {
    reset_forwards_the_shutdown_flag(|inner| {
        let pool = TraceableAdapter::new(inner, None);
        move |shutdown| pool.reset_with(shutdown)
    });
}
