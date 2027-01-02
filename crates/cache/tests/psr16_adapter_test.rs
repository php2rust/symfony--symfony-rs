//! Psr16AdapterTest.php at symfony/cache: `new Psr16Adapter(new
//! Psr16Cache(new FilesystemAdapter()), '', $defaultLifetime)`, here in a
//! directory of the test's own, with the AdapterTestCase.php tests it
//! inherits (`adapter_test_case`). Upstream skips `testPrune` and the
//! `clear()` prefix tests: "Psr16adapter just proxies", "`SimpleCache`
//! cannot clear by prefix".
//!
//! Upstream: symfony/cache Tests/Adapter/Psr16AdapterTest.php Tests/Adapter/AdapterTestCase.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_cache::psr16_adapter::Psr16Adapter;
use php2rs_rustfony_cache::psr16_cache::Psr16Cache;
use php2rs_rustfony_cache::{ArrayAdapter, FilesystemAdapter, ResettableInterface};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Throwable};
use psr_simple_cache::{CacheInterface, Ttl};
use rstest::rstest;
use symfony_cache_contracts::NamespacedPoolInterface as _;

use crate::adapter_test_case as cases;
use crate::reset_adapters::ResetPool;

/// `createCachePool($defaultLifetime)`.
struct Case;

impl cases::Case for Case {
    type Pool = Psr16Adapter;

    const LABEL: &'static str = "psr16";

    fn create(dir: &[u8], default_lifetime: i64) -> Psr16Adapter {
        let filesystem = FilesystemAdapter::create(b"", 0, Some(dir), None).unwrap();
        let cache = Psr16Cache::new(Arc::new(filesystem));
        Psr16Adapter::create_resettable(Arc::new(cache), b"", default_lifetime).unwrap()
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
fn testValidCacheKeyWithNamespace() {
    let cache = Psr16Adapter::create(
        Arc::new(Psr16Cache::new(Arc::new(ArrayAdapter::new()))),
        b"some_namespace",
        0,
    )
    .unwrap();
    let mut item = cache.get_item(b"my_key").unwrap();
    item.set(Value::from("someValue"));
    cache.save(&item);

    assert!(
        cache.get_item(b"my_key").unwrap().is_hit(),
        "Stored item is successfully retrieved."
    );
}

/// `new class(new ArrayAdapter()) extends Psr16Cache implements
/// ShutdownInterface`, which records the flags.
struct ShutdownAwareCache {
    cache: Psr16Cache,
    resets: Mutex<Vec<bool>>,
}

impl CacheInterface for ShutdownAwareCache {
    fn get(&self, key: &[u8], default: Value) -> Result<Value, Throwable> {
        self.cache.get(key, default)
    }

    fn set(&self, key: &[u8], value: Value, ttl: Option<Ttl>) -> Result<bool, Throwable> {
        self.cache.set(key, value, ttl)
    }

    fn delete(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.cache.delete(key)
    }

    fn clear(&self) -> bool {
        self.cache.clear()
    }

    fn get_multiple(
        &self,
        keys: &[&[u8]],
        default: Value,
    ) -> Result<Vec<(Vec<u8>, Value)>, Throwable> {
        self.cache.get_multiple(keys, default)
    }

    fn set_multiple(&self, values: &[(&[u8], Value)], ttl: Option<Ttl>) -> Result<bool, Throwable> {
        self.cache.set_multiple(values, ttl)
    }

    fn delete_multiple(&self, keys: &[&[u8]]) -> Result<bool, Throwable> {
        self.cache.delete_multiple(keys)
    }

    fn has(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.cache.has(key)
    }
}

impl ResettableInterface for ShutdownAwareCache {
    fn reset(&self) {
        self.reset_with(false);
    }

    fn reset_with(&self, shutdown: bool) {
        self.resets.lock().unwrap().push(shutdown);
    }

    fn is_shutdown_aware(&self) -> bool {
        true
    }
}

#[test]
fn testResetForwardsTheShutdownFlagToShutdownAwarePoolsOnly() {
    let inner = Arc::new(ShutdownAwareCache {
        cache: Psr16Cache::new(Arc::new(ArrayAdapter::new())),
        resets: Mutex::default(),
    });
    let pool = Psr16Adapter::create_resettable(inner.clone(), b"", 0).unwrap();
    pool.reset();
    pool.reset_with(true);

    assert_eq!(vec![false, true], *inner.resets.lock().unwrap());

    let inner = ResetPool::resettable();
    let cache = Arc::new(Psr16Cache::new(inner.clone()));
    let pool = Psr16Adapter::create_resettable(cache, b"", 0).unwrap();
    pool.reset_with(true);

    assert_eq!(vec![Vec::<bool>::new()], inner.resets());
}

#[rstest]
#[case::no_namespace(b"")]
#[case::namespace(b"app")]
fn testSubNamespacesDoNotShareIdsWithOtherKeys(#[case] namespace: &[u8]) {
    let psr16 = Psr16Cache::new(Arc::new(ArrayAdapter::new()));
    let cache = Psr16Adapter::create(Arc::new(psr16), namespace, 0).unwrap();
    let sub_namespace =
        |cache: &Psr16Adapter, namespace: &[u8]| cache.with_sub_namespace(namespace).unwrap();
    let is_hit = |cache: &Psr16Adapter, key: &[u8]| cache.get_item(key).unwrap().is_hit();
    let save = |cache: &Psr16Adapter, key: &[u8], value: &str| {
        let mut item = cache.get_item(key).unwrap();
        item.set(Value::from(value));
        cache.save(&item);
    };
    let sub = sub_namespace(&cache, b"a");
    save(&sub, b"b_c", "foo");

    assert!(is_hit(&sub, b"b_c"));
    assert!(!is_hit(&cache, b"a_b_c"));
    assert!(!is_hit(&cache, b".1.a_b_c"));
    assert!(!is_hit(&sub_namespace(&cache, b"a_b"), b"c"));
    assert!(!is_hit(&sub_namespace(&sub, b"b"), b"c"));

    save(&sub, b".1.b_c", "bar");

    assert!(!is_hit(&sub_namespace(&sub, b"b"), b"c"));
    assert_eq!(Value::from("bar"), sub.get_item(b".1.b_c").unwrap().get());
}

#[test]
fn testKeysWithoutSubNamespaceKeepTheirIds() {
    let psr16 = Arc::new(Psr16Cache::new(Arc::new(ArrayAdapter::new())));
    let cache = Psr16Adapter::create(psr16.clone(), b"app", 0).unwrap();

    for key in ["a_b", ".a", "a.1.b"] {
        let mut item = cache.get_item(key.as_bytes()).unwrap();
        item.set(Value::from(key));
        cache.save(&item);
        let id = format!("app_{key}");
        let stored = psr16.get(id.as_bytes(), Value::Null).unwrap();
        assert_eq!(Value::from(key), stored);
    }
}
