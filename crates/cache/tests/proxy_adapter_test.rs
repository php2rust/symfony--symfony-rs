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

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_cache::{
    AdapterInterface, ArrayAdapter, CacheItem, FilesystemAdapter, ProxyAdapter,
    ResettableInterface as _,
};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Throwable};

use crate::adapter_test_case as cases;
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
