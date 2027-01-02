//! ChainAdapterTest.php at symfony/cache: `new ChainAdapter([new
//! ArrayAdapter($defaultLifetime), new ExternalAdapter($defaultLifetime),
//! new FilesystemAdapter('', $defaultLifetime)], $defaultLifetime)` (two
//! `FilesystemAdapter`s for `testGetMetadata`), with the
//! AdapterTestCase.php tests it inherits (`adapter_test_case`). The
//! `ExternalAdapter` is wrapped in a `ProxyAdapter`, as upstream's
//! constructor does. Upstream skips the two SQL tests; they are `n/a` in
//! the parity manifest, as is `testInvalidAdapterException` (a pool is an
//! `AdapterInterface` by type). The PHPUnit mocks are [`PoolStub`]s and
//! [`SaveMock`]s; the reflection on `expiry` is `CacheItem::expiry()`.
//!
//! Upstream: symfony/cache Tests/Adapter/ChainAdapterTest.php Tests/Adapter/AdapterTestCase.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::clock::sleep;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_cache::exception::Kind;
use php2rs_rustfony_cache::{
    AdapterInterface, ArrayAdapter, CacheItem, CallbackWrapper, ChainAdapter, Exception,
    FilesystemAdapter, FilesystemTagAwareAdapter, ProxyAdapter, PruneableInterface,
    ResettableInterface as _, TagAwareAdapter,
};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Throwable, Ttl};
use rstest::rstest;
use symfony_cache_contracts::{
    CacheInterface, Callback, ItemInterface, METADATA_CTIME, METADATA_EXPIRY, METADATA_SAVE_FAILED,
    METADATA_TAGS,
};

use crate::adapter_test_case::{self as cases, create_cache_pool, time_sensitive};
use crate::contracts_trait_test::{tag_list, wrapped};
use crate::external_adapter::ExternalAdapter;
use crate::pool_stub::PoolStub;
use crate::reset_adapters::ResetPool;

/// `createCachePool($defaultLifetime, $testMethod)`.
struct Case;

fn filesystem(namespace: &[u8], dir: &[u8], default_lifetime: i64) -> Arc<dyn AdapterInterface> {
    Arc::new(FilesystemAdapter::create(namespace, default_lifetime, Some(dir), None).unwrap())
}

fn array(default_lifetime: i64) -> Arc<ArrayAdapter> {
    Arc::new(ArrayAdapter::with_options(default_lifetime, true, 0.0, 0, None).unwrap())
}

impl cases::Case for Case {
    type Pool = ChainAdapter;

    const LABEL: &'static str = "chain";

    fn create(dir: &[u8], default_lifetime: i64) -> ChainAdapter {
        let external =
            ProxyAdapter::from_pool(ExternalAdapter::new(default_lifetime), b"", 0).unwrap();
        ChainAdapter::new(
            vec![
                array(default_lifetime),
                Arc::new(external),
                filesystem(b"", dir, default_lifetime),
            ],
            default_lifetime,
        )
        .unwrap()
    }

    fn create_for(dir: &[u8], default_lifetime: i64, test: &str) -> ChainAdapter {
        if test == "testGetMetadata" {
            return ChainAdapter::new(
                vec![
                    filesystem(b"a", dir, default_lifetime),
                    filesystem(b"b", dir, default_lifetime),
                ],
                default_lifetime,
            )
            .unwrap();
        }
        Self::create(dir, default_lifetime)
    }
}

fn save(cache: &dyn AdapterInterface, key: &[u8], value: &str) {
    let mut item = cache.get_item(key).unwrap();
    item.set(Value::from(value));
    cache.save(&item);
}

fn assert_hit(cache: &dyn AdapterInterface, key: &[u8], value: &str) {
    let item = cache.get_item(key).unwrap();
    assert!(item.is_hit());
    assert_eq!(item.get(), Value::from(value));
}

fn assert_miss(cache: &dyn AdapterInterface, key: &[u8]) {
    assert!(!cache.get_item(key).unwrap().is_hit());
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
fn testEmptyAdaptersException() {
    let error = ChainAdapter::new(Vec::new(), 0).unwrap_err();
    let exception = Exception::of(&*error).unwrap();
    assert_eq!(exception.kind, Kind::InvalidArgument);
    assert_eq!(exception.message, "At least one adapter must be specified.");
}

#[test]
fn testPrune() {
    let _clock = time_sensitive();
    let first = PoolStub::new(Some(true));
    let last = PoolStub::new(Some(true));
    let cache =
        ChainAdapter::new(vec![first.clone(), PoolStub::new(None), last.clone()], 0).unwrap();
    assert!(cache.prune());
    assert!(first.prune_calls.load(Ordering::SeqCst) >= 1);
    assert!(last.prune_calls.load(Ordering::SeqCst) >= 1);

    let first = PoolStub::new(Some(true));
    let failing = PoolStub::new(Some(false));
    let last = PoolStub::new(Some(true));
    let cache = ChainAdapter::new(vec![first.clone(), failing.clone(), last.clone()], 0).unwrap();
    assert!(!cache.prune());
    assert!(first.prune_calls.load(Ordering::SeqCst) >= 1);
    assert!(failing.prune_calls.load(Ordering::SeqCst) >= 1);
    assert!(last.prune_calls.load(Ordering::SeqCst) >= 1);
}

#[test]
fn testMultipleCachesExpirationWhenCommonTtlIsNotSet() {
    let _clock = time_sensitive();
    let adapter1 = array(4);
    let adapter2 = array(2);

    let cache = ChainAdapter::new(vec![adapter1.clone(), adapter2.clone()], 0).unwrap();

    save(&cache, b"key", "value");

    assert_hit(&*adapter1, b"key", "value");
    assert_hit(&*adapter2, b"key", "value");

    sleep(2);

    assert_hit(&*adapter1, b"key", "value");
    assert_miss(&*adapter2, b"key");

    sleep(2);

    assert_miss(&*adapter1, b"key");

    save(&*adapter2, b"key1", "value1");

    assert_hit(&cache, b"key1", "value1");

    sleep(2);

    assert_hit(&*adapter1, b"key1", "value1");
    assert_miss(&*adapter2, b"key1");

    sleep(2);

    assert_miss(&*adapter1, b"key1");
}

#[test]
fn testMultipleCachesExpirationWhenCommonTtlIsSet() {
    let _clock = time_sensitive();
    let adapter1 = array(4);
    let adapter2 = array(2);

    let cache = ChainAdapter::new(vec![adapter1.clone(), adapter2.clone()], 6).unwrap();

    save(&cache, b"key", "value");

    assert_hit(&*adapter1, b"key", "value");
    assert_hit(&*adapter2, b"key", "value");

    sleep(2);

    assert_hit(&*adapter1, b"key", "value");
    assert_miss(&*adapter2, b"key");

    sleep(2);

    assert_miss(&*adapter1, b"key");

    save(&*adapter2, b"key1", "value1");

    assert_hit(&cache, b"key1", "value1");

    sleep(2);

    assert_hit(&*adapter1, b"key1", "value1");
    assert_miss(&*adapter2, b"key1");

    sleep(2);

    assert_hit(&*adapter1, b"key1", "value1");

    sleep(2);

    assert_miss(&*adapter1, b"key1");
}

#[test]
fn testItemExpiryIsPreservedWhenPropagatedToPreviousAdapters() {
    let _clock = time_sensitive();
    let adapter1 = array(100);
    let adapter2 = array(100);

    let cache = ChainAdapter::new(vec![adapter1.clone(), adapter2.clone()], 100).unwrap();

    // Save with an explicit 2-second TTL
    let mut item = cache.get_item(b"key").unwrap();
    item.expires_after(Some(Ttl::Seconds(2)))
        .set(Value::from("value"));
    cache.save(&item);

    // Simulate adapter1 miss
    adapter1.clear();
    assert!(!adapter1.has_item(b"key").unwrap());
    assert!(adapter2.has_item(b"key").unwrap());

    // This should propagate the item from adapter2 to adapter1,
    // preserving the original 2-second TTL (not the 100-second defaultLifetime)
    cache.get_item(b"key").unwrap();
    assert!(adapter1.has_item(b"key").unwrap());

    sleep(3);

    assert!(
        !adapter2.get_item(b"key").unwrap().is_hit(),
        "Item should have expired in adapter2"
    );
    assert!(
        !adapter1.get_item(b"key").unwrap().is_hit(),
        "Item should have expired in adapter1 with original TTL, not defaultLifetime"
    );
}

#[test]
fn testItemExpiryIsPreservedWhenPropagatedToPreviousAdaptersUsingGetMethod() {
    let _clock = time_sensitive();
    let adapter1 = array(100);
    let adapter2 = array(100);

    let cache = ChainAdapter::new(vec![adapter1.clone(), adapter2.clone()], 100).unwrap();

    // Save with an explicit 2-second TTL via get() callback
    let mut metadata = PhpArray::new();
    cache
        .get(
            b"key",
            &mut |item, _| {
                item.expires_after(Some(Ttl::Seconds(2)));
                Ok(Value::from("value"))
            },
            None,
            &mut metadata,
        )
        .unwrap();

    // Simulate adapter1 miss
    adapter1.clear();
    assert!(!adapter1.has_item(b"key").unwrap());
    assert!(adapter2.has_item(b"key").unwrap());

    // This should propagate the item from adapter2 to adapter1,
    // preserving the original 2-second TTL (not the 100-second defaultLifetime)
    cache
        .get(
            b"key",
            &mut |_, _| panic!("Callback should not be called when item exists in adapter2"),
            None,
            &mut metadata,
        )
        .unwrap();
    assert!(adapter1.has_item(b"key").unwrap());

    sleep(3);

    assert!(
        !adapter2.get_item(b"key").unwrap().is_hit(),
        "Item should have expired in adapter2"
    );
    assert!(
        !adapter1.get_item(b"key").unwrap().is_hit(),
        "Item should have expired in adapter1 with original TTL, not defaultLifetime"
    );
}

/// `getMockBuilder(FilesystemAdapter::class)->onlyMethods(['save'])`:
/// a `FilesystemAdapter` whose `save()` checks the item's expiry with
/// `$itemValidator`, returns `true` and counts its calls.
struct SaveMock {
    pool: FilesystemAdapter,
    saves: AtomicUsize,
}

impl SaveMock {
    fn new(dir: &[u8], default_lifetime: i64) -> Arc<Self> {
        Arc::new(Self {
            pool: FilesystemAdapter::create(b"", default_lifetime, Some(dir), None).unwrap(),
            saves: AtomicUsize::new(0),
        })
    }
}

impl CacheItemPoolInterface for SaveMock {
    type Item = CacheItem;

    fn get_item(&self, key: &[u8]) -> Result<CacheItem, Throwable> {
        self.pool.get_item(key)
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
        // $itemValidator
        #[expect(
            clippy::cast_precision_loss,
            reason = "PHP subtracts an int from a float"
        )]
        let ttl =
            item.expiry().unwrap_or(0.0) - php2rs_compatibility_tools::value::clock::time() as f64;
        assert!(
            ttl > 10.0,
            "Item should be saved with the given ttl, not the default for the adapter."
        );
        self.saves.fetch_add(1, Ordering::SeqCst);
        true
    }

    fn save_deferred(&self, item: &CacheItem) -> bool {
        self.pool.save_deferred(item)
    }

    fn commit(&self) -> bool {
        self.pool.commit()
    }
}

impl AdapterInterface for SaveMock {
    fn clear_prefix(&self, prefix: &[u8]) -> bool {
        self.pool.clear_prefix(prefix)
    }

    fn debug_type(&self) -> String {
        "MockObject_FilesystemAdapter".to_owned()
    }

    fn as_cache(&self) -> Option<&dyn CacheInterface<Item = CacheItem>> {
        Some(self)
    }
}

impl CacheInterface for SaveMock {
    type Item = CacheItem;

    /// The mock's `get()` is `FilesystemAdapter`'s, which saves through
    /// the mocked `save()`.
    fn get(
        &self,
        key: &[u8],
        callback: &mut Callback<'_, CacheItem>,
        beta: Option<f64>,
        metadata: &mut PhpArray,
    ) -> Result<Value, Throwable> {
        symfony_cache_contracts::do_get(
            self,
            "MockObject_FilesystemAdapter",
            key,
            callback,
            beta,
            metadata,
            None,
        )
    }

    fn delete(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.delete_item(key)
    }
}

#[test]
fn testExpirationOnAllAdapters() {
    let _clock = time_sensitive();
    let dir = create_cache_pool::<Case>("testExpirationOnAllAdapters");
    let adapter1 = SaveMock::new(&dir.dir(), 2);
    let adapter2 = SaveMock::new(&dir.dir(), 4);

    let cache = ChainAdapter::new(vec![adapter1.clone(), adapter2.clone()], 6).unwrap();
    let mut metadata = PhpArray::new();
    cache
        .get(
            b"test_key",
            &mut |item, _| {
                item.expires_after(Some(Ttl::Seconds(15)));
                Ok(Value::from("chain"))
            },
            None,
            &mut metadata,
        )
        .unwrap();

    // expects($this->once())
    assert_eq!(adapter1.saves.load(Ordering::SeqCst), 1);
    assert_eq!(adapter2.saves.load(Ordering::SeqCst), 1);
}

#[test]
fn testSetCallbackWrapperPropagation() {
    let pools = create_cache_pool::<Case>("testSetCallbackWrapperPropagation");
    let adapter1 = Arc::new(ArrayAdapter::new());
    let adapter2 = filesystem(b"", &pools.dir(), 0);

    let chain = ChainAdapter::new(vec![adapter1, adapter2], 0).unwrap();

    let callback_wrapper_called = Arc::new(AtomicBool::new(false));
    let called = Arc::clone(&callback_wrapper_called);
    let custom_wrapper: CallbackWrapper = Arc::new(move |callback, item, save, _| {
        called.store(true, Ordering::SeqCst);
        callback(item, save)
    });

    chain.set_callback_wrapper(Some(custom_wrapper));

    chain.delete(b"test-callback-wrapper").unwrap();

    let mut metadata = PhpArray::new();
    let result = chain
        .get(
            b"test-callback-wrapper",
            &mut |_, _| Ok(Value::from("computed-value")),
            None,
            &mut metadata,
        )
        .unwrap();

    assert!(callback_wrapper_called.load(Ordering::SeqCst));
    assert_eq!(result, Value::from("computed-value"));
}

fn save_expiring(cache: &dyn AdapterInterface, key: &[u8], ttl: i64) -> CacheItem {
    let mut item = cache.get_item(key).unwrap();
    item.expires_after(Some(Ttl::Seconds(ttl)));
    item.set(Value::from("value"));
    cache.save(&item);
    item
}

/// `provideDefaultLifetimes()`.
#[rstest]
#[case::without_default_lifetime(0)]
#[case::with_default_lifetime(100)]
fn testItemExpiredByCallbackIsNotKeptInPreviousAdapters(#[case] default_lifetime: i64) {
    let dir = create_cache_pool::<Case>(&format!("expired-by-callback-{default_lifetime}"));
    let adapters = [array(0), filesystem(b"", &dir.dir(), 0), array(0)];
    let cache = ChainAdapter::new(adapters.to_vec(), default_lifetime).unwrap();
    cache.clear();
    let get = |value: &'static str, beta: Option<f64>| {
        let mut callback = |item: &mut CacheItem, _: &mut bool| {
            if beta.is_some() {
                item.expires_after(Some(Ttl::Seconds(0)));
            }
            Ok(Value::from(value))
        };
        cache
            .get(b"key", &mut callback, beta, &mut PhpArray::new())
            .unwrap()
    };
    get("old", None);

    let value = get("new", Some(f64::INFINITY));

    assert_eq!(Value::from("new"), value);
    for adapter in &adapters {
        assert!(!adapter.has_item(b"key").unwrap());
    }
    assert_eq!(Value::from("newer"), get("newer", None));
}

#[test]
fn testItemExpiryIsPreservedWhenPropagatedFromFilesystemAdapter() {
    let _clock = time_sensitive();
    let pools = create_cache_pool::<Case>("testItemExpiryIsPreserved");
    let adapter1 = array(100);
    let adapter2 = filesystem(b"", &pools.dir(), 100);
    let cache = ChainAdapter::new(vec![adapter1.clone(), adapter2.clone()], 100).unwrap();

    save_expiring(&cache, b"key", 2);

    adapter1.clear();
    cache.get_item(b"key").unwrap();
    assert!(adapter1.has_item(b"key").unwrap());

    sleep(3);

    assert!(!adapter2.get_item(b"key").unwrap().is_hit());
    assert!(!adapter1.get_item(b"key").unwrap().is_hit());
}

#[test]
fn testItemSavedAgainWithoutExpiryIsPropagatedWithDefaultLifetime() {
    let _clock = time_sensitive();
    let pools = create_cache_pool::<Case>("testItemSavedAgainWithoutExpiry");
    let adapter1 = array(100);
    let adapter2 = filesystem(b"", &pools.dir(), 100);
    let cache = ChainAdapter::new(vec![adapter1.clone(), adapter2.clone()], 100).unwrap();

    let mut item = save_expiring(&cache, b"key", 2);
    item.expires_after(None);
    cache.save(&item);

    adapter1.clear();
    cache.get_item(b"key").unwrap();

    sleep(3);

    assert!(adapter2.get_item(b"key").unwrap().is_hit());
    assert!(adapter1.get_item(b"key").unwrap().is_hit());
}

#[test]
fn testPropagationToTagAwareAdapterWithDefaultLifetime() {
    let _clock = time_sensitive();
    let pools = create_cache_pool::<Case>("testPropagationToTagAwareAdapter");
    let adapter1: Arc<dyn AdapterInterface> = Arc::new(
        FilesystemTagAwareAdapter::create(b"tag-aware", 0, Some(&pools.dir()), None).unwrap(),
    );
    let adapter2 = filesystem(b"plain", &pools.dir(), 0);

    save(&*adapter2, b"key", "value");

    let cache = ChainAdapter::new(vec![adapter1.clone(), adapter2], 100).unwrap();
    assert_eq!(Value::from("value"), cache.get_item(b"key").unwrap().get());
    assert!(adapter1.commit());
    assert!(adapter1.get_item(b"key").unwrap().is_hit());
}

#[test]
fn testDefaultLifetimeAppliesToTaggedItemsPropagatedToPreviousAdapters() {
    let _clock = time_sensitive();
    let pools = create_cache_pool::<Case>("testDefaultLifetimeAppliesToTaggedItems");
    let adapter1 = array(2);
    let adapter2 = filesystem(b"", &pools.dir(), 2);
    let chain = ChainAdapter::new(vec![adapter1.clone(), adapter2.clone()], 2).unwrap();
    let cache = TagAwareAdapter::new(Arc::new(chain), None, None);

    let mut metadata = PhpArray::new();
    cache
        .get(
            b"key",
            &mut |item, _| {
                item.tag(&Value::from("tag")).unwrap();
                Ok(Value::from("value"))
            },
            None,
            &mut metadata,
        )
        .unwrap();
    adapter1.clear();
    assert!(cache.get_item(b"key").unwrap().is_hit());
    assert!(adapter1.has_item(b"key").unwrap());

    sleep(3);

    assert!(!adapter2.get_item(b"key").unwrap().is_hit());
    assert!(!cache.get_item(b"key").unwrap().is_hit());
}

/// An [`ExternalAdapter`] whose `foo` is `new $wrapper($value, [...])`, in a
/// `ProxyAdapter`.
fn external_with(value: &str, expiry: i64, tags: &[&str]) -> Arc<dyn AdapterInterface> {
    let first = ExternalAdapter::new(0);
    let mut item = first.get_item(b"foo").unwrap();
    item.set(wrapped(value, expiry, tags));
    first.save(&item);
    Arc::new(ProxyAdapter::from_pool(first, b"", 0).unwrap())
}

/// `$cache->get('foo', static fn () => $value, $beta, $metadata)`; without
/// a value, the callback fails.
fn get_foo(
    cache: &ChainAdapter,
    value: Option<&str>,
    beta: Option<f64>,
    metadata: &mut PhpArray,
) -> Value {
    cache
        .get(
            b"foo",
            &mut |_, _| Ok(Value::from(value.expect("Callback should not be called"))),
            beta,
            metadata,
        )
        .unwrap()
}

#[test]
fn testGetReturnsHitOfFirstAdapterWithItsMetadata() {
    let _clock = time_sensitive();
    let first = external_with(
        "cached",
        php2rs_compatibility_tools::value::clock::time() + 1000,
        &["bar"],
    );
    let cache = ChainAdapter::new(vec![first, Arc::new(ArrayAdapter::new())], 0).unwrap();
    let expected = cache.get_item(b"foo").unwrap().get_metadata();

    let mut metadata = PhpArray::new();
    assert_eq!(
        Value::from("cached"),
        get_foo(&cache, None, None, &mut metadata)
    );
    assert_eq!(expected, metadata);
    assert_eq!(
        Some(&tag_list(&["bar"])),
        metadata.get(&Key::from(METADATA_TAGS))
    );
    assert!(metadata.contains_key(&Key::from(METADATA_CTIME)));
}

#[test]
fn testGetRecomputesExpiredHitOfFirstAdapter() {
    let _clock = time_sensitive();
    let first = external_with(
        "stale",
        php2rs_compatibility_tools::value::clock::time() - 1000,
        &[],
    );
    let cache = ChainAdapter::new(vec![first, Arc::new(ArrayAdapter::new())], 0).unwrap();

    let mut metadata = PhpArray::new();
    assert_eq!(
        Value::from("fresh"),
        get_foo(&cache, Some("fresh"), None, &mut metadata)
    );
    assert_eq!(
        Value::from("fresh"),
        get_foo(&cache, None, None, &mut metadata)
    );
}

#[test]
fn testGetElectsHitForEarlyExpirationWithSingleAdapter() {
    let _clock = time_sensitive();
    let first = external_with(
        "stale",
        php2rs_compatibility_tools::value::clock::time() + 1000,
        &[],
    );
    let cache = ChainAdapter::new(vec![first], 0).unwrap();

    let mut metadata = PhpArray::new();
    assert_eq!(
        Value::from("fresh"),
        get_foo(&cache, Some("fresh"), Some(f64::MAX), &mut metadata)
    );
}

#[test]
fn testGetReportsFailedSavesOfLowerAdapters() {
    let _clock = time_sensitive();
    let pools = create_cache_pool::<Case>("testGetReportsFailedSavesOfLowerAdapters");
    let tag_aware =
        || Arc::new(FilesystemTagAwareAdapter::create(b"a", 0, Some(&pools.dir()), None).unwrap());
    // `new class extends ArrayAdapter` whose `save()` gives `false`
    let failing = PoolStub::new(None);
    let cache = ChainAdapter::new(vec![tag_aware(), failing], 0).unwrap();
    cache.clear();

    let mut metadata = PhpArray::new();
    assert_eq!(
        Value::from("bar"),
        get_foo(&cache, Some("bar"), None, &mut metadata)
    );
    assert_eq!(
        Some(&Value::Bool(true)),
        metadata.get(&Key::from(METADATA_SAVE_FAILED))
    );
    assert!(
        !tag_aware()
            .get_item(b"foo")
            .unwrap()
            .get_metadata()
            .contains_key(&Key::from(METADATA_EXPIRY))
    );
}

#[test]
fn testResetForwardsTheShutdownFlagToShutdownAwarePoolsOnly() {
    let shutdown_aware = ResetPool::shutdown_aware();
    let resettable = ResetPool::resettable();
    let pool = ChainAdapter::new(vec![shutdown_aware.clone(), resettable.clone()], 0).unwrap();
    pool.reset();
    pool.reset_with(true);

    assert_eq!(vec![vec![false], vec![true]], shutdown_aware.resets());
    assert_eq!(vec![Vec::<bool>::new(); 2], resettable.resets());
}
