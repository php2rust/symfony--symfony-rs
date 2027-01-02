//! ProxyAdapterTest.php at symfony/cache: `new ProxyAdapter(new
//! ArrayAdapter(), '', $defaultLifetime)` (over a `FilesystemAdapter` for
//! `testGetMetadata`), with the AdapterTestCase.php tests it inherits
//! (`adapter_test_case`). Upstream skips `testPrune`,
//! `testClearWithInvalidPrefix` and the two SQL tests; they are `n/a` in
//! the parity manifest.
//!
//! `TestingArrayAdapter` returns its one item from `getItem()` and throws
//! `"OK $value"` when that item comes back to `save()`; `save()` cannot
//! throw here, so it panics. Its item is a `new CacheItem()`, whose key is
//! empty: the item the proxy would make instead has the key, which is how
//! `save()` tells them apart (upstream compares the objects).
//!
//! Upstream: symfony/cache Tests/Adapter/ProxyAdapterTest.php Tests/Adapter/AdapterTestCase.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::clock::sleep;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_cache::{
    AdapterInterface, ArrayAdapter, CacheItem, FilesystemAdapter, PhpArrayAdapter, ProxyAdapter,
    ResettableInterface as _,
};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Throwable, Ttl};
use symfony_cache_contracts::{CacheInterface as _, NamespacedPoolInterface as _};

use crate::adapter_test_case as cases;
use crate::external_adapter::ExternalAdapter;
use crate::reset_adapters::reset_forwards_the_shutdown_flag;

/// `createCachePool($defaultLifetime, $testMethod)`.
pub struct Case;

impl cases::Case for Case {
    type Pool = ProxyAdapter;

    const LABEL: &'static str = "proxy";

    fn create(_dir: &[u8], default_lifetime: i64) -> ProxyAdapter {
        ProxyAdapter::new(Arc::new(ArrayAdapter::new()), b"", default_lifetime).unwrap()
    }

    fn create_for(dir: &[u8], default_lifetime: i64, test: &str) -> ProxyAdapter {
        if test == "testGetMetadata" {
            let pool = FilesystemAdapter::create(b"", 0, Some(dir), None).unwrap();
            return ProxyAdapter::new(Arc::new(pool), b"", default_lifetime).unwrap();
        }
        Self::create(dir, default_lifetime)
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
fn testWeirdDataMatchingMetadataWrappedValues() {
    cases::test_weird_data_matching_metadata_wrapped_values::<Case>();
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

/// `class TestingArrayAdapter extends ArrayAdapter`.
pub struct TestingArrayAdapter {
    pool: ArrayAdapter,
    item: CacheItem,
}

impl CacheItemPoolInterface for TestingArrayAdapter {
    type Item = CacheItem;

    fn get_item(&self, _: &[u8]) -> Result<CacheItem, Throwable> {
        Ok(self.item.clone())
    }

    fn get_items(&self, keys: &[&[u8]]) -> Result<Vec<CacheItem>, Throwable> {
        self.pool.get_items(keys)
    }

    fn has_item(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.pool.has_item(key)
    }

    fn clear(&self) -> bool {
        self.pool.clear()
    }

    fn delete_item(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.pool.delete_item(key)
    }

    fn delete_items(&self, keys: &[&[u8]]) -> Result<bool, Throwable> {
        self.pool.delete_items(keys)
    }

    fn save(&self, item: &CacheItem) -> bool {
        // $item === $this->item
        if item.get_key() == self.item.get_key() {
            let value = item.get().to_php_string().unwrap_or_default();
            panic!("OK {}", String::from_utf8_lossy(value.as_bytes()));
        }
        false
    }

    fn save_deferred(&self, item: &CacheItem) -> bool {
        self.pool.save_deferred(item)
    }

    fn commit(&self) -> bool {
        self.pool.commit()
    }
}

impl AdapterInterface for TestingArrayAdapter {
    fn clear_prefix(&self, prefix: &[u8]) -> bool {
        self.pool.clear_prefix(prefix)
    }

    fn debug_type(&self) -> String {
        "Symfony\\Component\\Cache\\Tests\\Adapter\\TestingArrayAdapter".to_owned()
    }
}

/// `testProxyfiedItem()`, which NamespacedProxyAdapterTest.php inherits.
pub fn proxyfied_item() {
    let item = CacheItem::new();
    let pool = ProxyAdapter::new(
        Arc::new(TestingArrayAdapter {
            pool: ArrayAdapter::new(),
            item: item.clone(),
        }),
        b"",
        0,
    )
    .unwrap();

    let mut proxy_item = pool.get_item(b"foo").unwrap();

    // assertNotSame($item, $proxyItem)
    assert_ne!(proxy_item.get_key(), item.get_key());

    proxy_item.set(Value::from("bar"));
    pool.save(&proxy_item);
}

#[test]
#[should_panic(expected = "OK bar")]
fn testProxyfiedItem() {
    proxyfied_item();
}

#[test]
fn testResetForwardsTheShutdownFlagToShutdownAwarePoolsOnly() {
    reset_forwards_the_shutdown_flag(|inner| {
        let pool = ProxyAdapter::new(inner, b"", 0).unwrap();
        move |shutdown| pool.reset_with(shutdown)
    });
}

fn external(namespace: &[u8]) -> ProxyAdapter {
    ProxyAdapter::from_pool(ExternalAdapter::new(0), namespace, 0).unwrap()
}

fn sub_namespace(cache: &ProxyAdapter, namespace: &[u8]) -> ProxyAdapter {
    cache.with_sub_namespace(namespace).unwrap()
}

fn save(cache: &impl CacheItemPoolInterface, key: &[u8], value: impl Into<Value>) -> bool {
    let mut item = cache.get_item(key).unwrap();
    item.set(value.into());
    cache.save(&item)
}

fn is_hit(cache: &impl CacheItemPoolInterface, key: &[u8]) -> bool {
    cache.get_item(key).unwrap().is_hit()
}

fn value(cache: &impl CacheItemPoolInterface, key: &[u8]) -> Value {
    cache.get_item(key).unwrap().get()
}

/// `testGetAppliesDefaultLifetime`, with the mocked clock.
pub fn get_applies_default_lifetime() {
    let _clock = cases::time_sensitive();
    for (default_lifetime, lifetime, expected) in
        [(60, None, 60), (60, Some(10), 10), (0, None, 30)]
    {
        let inner = ArrayAdapter::with_options(30, true, 0.0, 0, None).unwrap();
        let cache = ProxyAdapter::new(Arc::new(inner), b"", default_lifetime).unwrap();
        let mut callback = |item: &mut CacheItem, _: &mut bool| {
            item.expires_after(lifetime.map(Ttl::Seconds));
            Ok(Value::from("bar"))
        };
        cache
            .get(b"foo", &mut callback, None, &mut PhpArray::new())
            .unwrap();

        sleep(expected - 1);
        assert!(cache.has_item(b"foo").unwrap(), "{expected}");

        sleep(2);
        assert!(!cache.has_item(b"foo").unwrap(), "{expected}");
    }
}

/// `testSavingAnItemInAnotherNamespaceDoesNotOverwriteTheSource`.
pub fn saving_an_item_in_another_namespace_does_not_overwrite_the_source() {
    let cache = external(b"");
    let source = sub_namespace(&cache, b"source");
    let target = sub_namespace(&cache, b"target");
    save(&source, b"price", 10);

    let mut item = source.get_item(b"price").unwrap();
    item.set(Value::Int(20));
    assert!(target.save(&item));
    assert_eq!(Value::Int(10), value(&source, b"price"));
    assert_eq!(Value::Int(20), value(&target, b"price"));
}

/// `testSubNamespacesOfExternalPoolDoNotShareIdsWithOtherKeys`.
pub fn sub_namespaces_of_external_pool_do_not_share_ids_with_other_keys() {
    for namespace in [&b""[..], b"app"] {
        let cache = external(namespace);
        let sub = sub_namespace(&cache, b"a");
        save(&sub, b"b_c", "foo");

        assert!(is_hit(&sub, b"b_c"));
        assert!(!is_hit(&cache, b"ab_c"));
        assert!(!is_hit(&cache, b".1.a_b_c"));
        assert!(!is_hit(&sub_namespace(&cache, b"ab"), b"_c"));
        assert!(!is_hit(&sub_namespace(&sub, b"b"), b"_c"));
    }
}

/// `testKeysOfExternalPoolThatLookLikeSubNamespaces`, with
/// `provideExternalPools()`.
pub fn keys_of_external_pool_that_look_like_sub_namespaces() {
    let missing = std::env::temp_dir().join("symfony-cache-missing-file.php");
    let php_array = PhpArrayAdapter::new(
        php2rs_compatibility_tools::value::path::from_path(&missing),
        ArrayAdapter::new(),
    );
    for cache in [
        external(b""),
        ProxyAdapter::new(Arc::new(php_array), b"", 0).unwrap(),
    ] {
        let mut item = ArrayAdapter::new().get_item(b".1.a_b").unwrap();
        item.set(Value::from("foo"));
        cache.save(&item);

        assert!(!is_hit(&sub_namespace(&cache, b"a"), b"b"));
        assert_eq!(Value::from("foo"), value(&cache, b".1.a_b"));
        let items: Vec<_> = cache
            .get_items(&[b".1.a_b"])
            .unwrap()
            .into_iter()
            .map(|item| (item.get_key().to_vec(), item.get()))
            .collect();
        assert_eq!(vec![(b".1.a_b".to_vec(), Value::from("foo"))], items);
        assert!(cache.delete_items(&[b".1.a_b"]).unwrap());
        assert!(!cache.has_item(b".1.a_b").unwrap());
    }
}

/// `testKeysOfExternalPoolWithoutSubNamespaceKeepTheirIds`.
pub fn keys_of_external_pool_without_sub_namespace_keep_their_ids() {
    let pool = ExternalAdapter::new(0);
    let cache = ProxyAdapter::from_pool(pool.clone(), b"app", 0).unwrap();

    for key in ["a_b", ".a", "a.1.b"] {
        save(&cache, key.as_bytes(), key);
        let id = format!("app{key}");
        assert_eq!(Value::from(key), value(&pool, id.as_bytes()));
    }
}

#[test]
fn testGetAppliesDefaultLifetime() {
    get_applies_default_lifetime();
}

#[test]
fn testSavingAnItemInAnotherNamespaceDoesNotOverwriteTheSource() {
    saving_an_item_in_another_namespace_does_not_overwrite_the_source();
}

#[test]
fn testSubNamespacesOfExternalPoolDoNotShareIdsWithOtherKeys() {
    sub_namespaces_of_external_pool_do_not_share_ids_with_other_keys();
}

#[test]
fn testKeysOfExternalPoolThatLookLikeSubNamespaces() {
    keys_of_external_pool_that_look_like_sub_namespaces();
}

#[test]
fn testKeysOfExternalPoolWithoutSubNamespaceKeepTheirIds() {
    keys_of_external_pool_without_sub_namespace_keep_their_ids();
}
