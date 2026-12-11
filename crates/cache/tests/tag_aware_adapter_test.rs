//! TagAwareAdapterTest.php at symfony/cache: `new TagAwareAdapter(new
//! FilesystemAdapter('', $defaultLifetime))`, with the AdapterTestCase.php
//! tests it inherits (`adapter_test_case`) and TagAwareTestTrait.php's
//! (`tag_aware_test_trait`, whose `testGetMetadata` replaces
//! `AdapterTestCase`'s). Upstream skips the two SQL tests; they are `n/a`
//! in the parity manifest. The PHPUnit mocks of `testPrune` are
//! [`PoolStub`]s; the reflection of
//! `testResetClearsInternalStateEvenOnCommitFailure` is
//! `TagAwareAdapter`'s `known_tags()`, `deferred_keys()` and
//! `set_known_tag_version()`. The `testToleranceForStringsAsTagVersions*`
//! tests perform no assertions upstream: they pass when nothing fails.
//!
//! Upstream: symfony/cache Tests/Adapter/TagAwareAdapterTest.php Tests/Adapter/AdapterTestCase.php Tests/Adapter/TagAwareTestTrait.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php_value::clock::sleep;
use php_value::{PhpArray, PhpString, Value};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Throwable, Ttl};
use symfony_cache::tag_aware_adapter::TAGS_PREFIX;
use symfony_cache::{
    AdapterInterface, ArrayAdapter, CacheItem, FilesystemAdapter, PruneableInterface,
    ResettableInterface, TagAwareAdapter, TagAwareAdapterInterface,
};
use symfony_cache_contracts::ItemInterface;

use crate::adapter_test_case::{self as cases, Pool, create_cache_pool, time_sensitive};
use crate::tag_aware_test_trait as tag_cases;

/// `createCachePool($defaultLifetime)`.
struct Case;

impl cases::Case for Case {
    type Pool = TagAwareAdapter;

    const LABEL: &'static str = "tag-aware";

    fn create(dir: &[u8], default_lifetime: i64) -> TagAwareAdapter {
        let items = FilesystemAdapter::create(b"", default_lifetime, Some(dir), None).unwrap();
        TagAwareAdapter::new(Arc::new(items), None, None)
    }
}

/// `new FilesystemAdapter()` in the test's directory.
fn filesystem_adapter(pool: &Pool<TagAwareAdapter>) -> FilesystemAdapter {
    FilesystemAdapter::create(b"", 0, Some(&pool.dir()), None).unwrap()
}

fn tag_id(tag: &str) -> Vec<u8> {
    [tag.as_bytes(), TAGS_PREFIX].concat()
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
fn testInvalidTag() {
    tag_cases::test_invalid_tag::<Case>();
}

#[test]
fn testInvalidateTags() {
    tag_cases::test_invalidate_tags::<Case>();
}

#[test]
fn testInvalidateCommits() {
    tag_cases::test_invalidate_commits::<Case>();
}

#[test]
fn testTagsAreCleanedOnSave() {
    tag_cases::test_tags_are_cleaned_on_save::<Case>();
}

#[test]
fn testTagsAreCleanedOnDelete() {
    tag_cases::test_tags_are_cleaned_on_delete::<Case>();
}

#[test]
fn testTagsAreKeptOnSaveAfterConcurrentRemoval() {
    tag_cases::test_tags_are_kept_on_save_after_concurrent_removal::<Case>();
}

#[test]
fn testTagItemExpiry() {
    tag_cases::test_tag_item_expiry::<Case>();
}

#[test]
fn testGetMetadata() {
    tag_cases::test_get_metadata::<Case>();
}

#[test]
fn testRefreshAfterExpires() {
    tag_cases::test_refresh_after_expires::<Case>();
}

#[test]
fn testNamespacesAndTags() {
    tag_cases::test_namespaces_and_tags::<Case>();
}

/// A PHPUnit mock of a pool: `createMock(PrunableAdapter::class)` with
/// `prune()` giving `prune`, or `createStub(AdapterInterface::class)`
/// (`prune` `None`: not a `PruneableInterface`). Counts the `prune()`
/// calls.
struct PoolStub {
    prune: Option<bool>,
    prune_calls: AtomicUsize,
}

impl PoolStub {
    fn new(prune: Option<bool>) -> Arc<Self> {
        Arc::new(Self {
            prune,
            prune_calls: AtomicUsize::new(0),
        })
    }
}

impl CacheItemPoolInterface for PoolStub {
    type Item = CacheItem;

    fn get_item(&self, key: &[u8]) -> Result<CacheItem, Throwable> {
        Ok(CacheItem::with_key(key))
    }

    fn get_items(&self, keys: &[&[u8]]) -> Result<Vec<CacheItem>, Throwable> {
        Ok(keys.iter().map(|key| CacheItem::with_key(key)).collect())
    }

    fn has_item(&self, _: &[u8]) -> Result<bool, Throwable> {
        Ok(false)
    }

    fn clear(&self) -> bool {
        false
    }

    fn delete_item(&self, _: &[u8]) -> Result<bool, Throwable> {
        Ok(false)
    }

    fn delete_items(&self, _: &[&[u8]]) -> Result<bool, Throwable> {
        Ok(false)
    }

    fn save(&self, _: &CacheItem) -> bool {
        false
    }

    fn save_deferred(&self, _: &CacheItem) -> bool {
        false
    }

    fn commit(&self) -> bool {
        false
    }
}

impl AdapterInterface for PoolStub {
    fn clear_prefix(&self, _: &[u8]) -> bool {
        false
    }

    fn debug_type(&self) -> String {
        "MockObject_PrunableAdapter".to_owned()
    }

    fn prune_pool(&self) -> Option<bool> {
        let prune = self.prune?;
        self.prune_calls.fetch_add(1, Ordering::SeqCst);
        Some(prune)
    }
}

#[test]
fn testPrune() {
    let pruneable = PoolStub::new(Some(true));
    let cache = TagAwareAdapter::new(pruneable.clone(), None, None);
    assert!(cache.prune());
    assert!(pruneable.prune_calls.load(Ordering::SeqCst) >= 1);

    let cache = TagAwareAdapter::new(PoolStub::new(None), None, None);
    assert!(!cache.prune());

    let pruneable = PoolStub::new(Some(false));
    let cache = TagAwareAdapter::new(pruneable.clone(), None, None);
    assert!(!cache.prune());
    assert!(pruneable.prune_calls.load(Ordering::SeqCst) >= 1);
}

#[test]
fn testKnownTagVersionsTtl() {
    let _clock = time_sensitive();
    let dir = create_cache_pool::<Case>("testKnownTagVersionsTtl");
    let items_pool = FilesystemAdapter::create(b"", 10, Some(&dir.dir()), None).unwrap();
    let tags_pool = Arc::new(ArrayAdapter::new());

    let pool = TagAwareAdapter::new(Arc::new(items_pool), Some(tags_pool.clone()), Some(10.0));

    let mut item = pool.get_item(b"foo").unwrap();
    item.tag(&Value::Array(PhpArray::from_iter([(
        0_i64,
        Value::from("baz"),
    )])))
    .unwrap();
    item.expires_after(Some(Ttl::Seconds(100)));

    let mut tag = tags_pool.get_item(&tag_id("baz")).unwrap();
    tags_pool.save(tag.set(Value::Int(10)));

    pool.save(&item);
    assert!(pool.get_item(b"foo").unwrap().is_hit());

    tags_pool.delete_item(&tag_id("baz")).unwrap(); // tag invalidation

    assert!(pool.get_item(b"foo").unwrap().is_hit()); // known tag version is used

    sleep(10);

    assert!(pool.get_item(b"foo").unwrap().is_hit()); // known tag version is still used

    sleep(1);

    assert!(!pool.get_item(b"foo").unwrap().is_hit()); // known tag version has expired
}

#[test]
fn testGetItemsWithNumericStringKeys() {
    let _clock = time_sensitive();
    let adapter = TagAwareAdapter::new(Arc::new(ArrayAdapter::new()), None, None);

    let mut item = adapter.get_item(b"123").unwrap();
    item.set(Value::from("foo-val"));
    adapter.save(&item);

    let mut keys = Vec::new();
    for item in adapter.get_items(&[b"123", b"456"]).unwrap() {
        keys.push(item.get_key().to_vec());
    }

    assert_eq!(vec![b"123".to_vec(), b"456".to_vec()], keys);
}

#[test]
fn testInvalidateTagsWithArrayAdapter() {
    let _clock = time_sensitive();
    let adapter = TagAwareAdapter::new(Arc::new(ArrayAdapter::new()), None, None);

    let mut item = adapter.get_item(b"foo").unwrap();

    assert!(!item.is_hit());

    item.tag(&Value::from("bar")).unwrap();
    item.expires_after(Some(Ttl::Seconds(100)));
    adapter.save(&item);

    assert!(adapter.get_item(b"foo").unwrap().is_hit());

    adapter.invalidate_tags(&[b"bar"]).unwrap();

    assert!(!adapter.get_item(b"foo").unwrap().is_hit());
}

fn binary(bytes: &[u8]) -> Value {
    Value::String(PhpString::from(bytes.to_vec()))
}

#[test]
fn testToleranceForStringsAsTagVersionsCase1() {
    let _clock = time_sensitive();
    let pool = create_cache_pool::<Case>("testToleranceForStringsAsTagVersionsCase1");
    let adapter = filesystem_adapter(&pool);

    let item_key: &[u8] = b"foo";
    let mut tag = adapter.get_item(&tag_id("bar")).unwrap();
    adapter.save(tag.set(binary(b"\x00abc\xff")));
    let mut item = pool.get_item(item_key).unwrap();
    pool.save(item.tag(&Value::from("bar")).unwrap());
    pool.has_item(item_key).unwrap();
    pool.get_item(item_key).unwrap();
}

#[test]
fn testToleranceForStringsAsTagVersionsCase2() {
    let _clock = time_sensitive();
    let pool = create_cache_pool::<Case>("testToleranceForStringsAsTagVersionsCase2");
    let adapter = filesystem_adapter(&pool);

    let item_key: &[u8] = b"foo";
    let mut tag = adapter.get_item(&tag_id("bar")).unwrap();
    adapter.save(tag.set(binary(b"\x00abc\xff")));
    let mut item = pool.get_item(item_key).unwrap();
    pool.save(item.tag(&Value::from("bar")).unwrap());
    sleep(100);
    pool.get_item(item_key).unwrap();
    pool.has_item(item_key).unwrap();
}

#[test]
fn testToleranceForStringsAsTagVersionsCase3() {
    let _clock = time_sensitive();
    let pool = create_cache_pool::<Case>("testToleranceForStringsAsTagVersionsCase3");
    let adapter = filesystem_adapter(&pool);

    let item_key: &[u8] = b"foo";
    adapter.delete_item(&tag_id("bar")).unwrap();
    let mut item = pool.get_item(item_key).unwrap();
    pool.save(item.tag(&Value::from("bar")).unwrap());
    pool.get_item(item_key).unwrap();

    let mut tag = adapter.get_item(&tag_id("bar")).unwrap();
    adapter.save(tag.set(binary(b"\x00abc\xff")));

    pool.has_item(item_key).unwrap();
    pool.get_item(item_key).unwrap();
    sleep(100);
    pool.get_item(item_key).unwrap();
    pool.has_item(item_key).unwrap();
}

#[test]
fn testToleranceForStringsAsTagVersionsCase4() {
    let _clock = time_sensitive();
    let pool = create_cache_pool::<Case>("testToleranceForStringsAsTagVersionsCase4");
    let adapter = filesystem_adapter(&pool);

    let item_key: &[u8] = b"foo";
    let mut tag = adapter.get_item(&tag_id("bar")).unwrap();
    adapter.save(tag.set(Value::from("abcABC")));

    let mut item = pool.get_item(item_key).unwrap();
    pool.save(item.tag(&Value::from("bar")).unwrap());

    let mut tag = adapter.get_item(&tag_id("bar")).unwrap();
    adapter.save(tag.set(Value::from("001122")));

    pool.invalidate_tags(&[b"bar"]).unwrap();
    pool.get_item(item_key).unwrap();
}

#[test]
fn testToleranceForStringsAsTagVersionsCase5() {
    let _clock = time_sensitive();
    let pool = create_cache_pool::<Case>("testToleranceForStringsAsTagVersionsCase5");
    let pool2 = <Case as cases::Case>::create(&pool.dir(), 0);
    let adapter = filesystem_adapter(&pool);

    let item_key1: &[u8] = b"foo";
    let mut item = pool.get_item(item_key1).unwrap();
    pool.save(item.tag(&Value::from("bar")).unwrap());

    let mut tag = adapter.get_item(&tag_id("bar")).unwrap();
    adapter.save(tag.set(Value::from("abcABC")));

    let item_key2: &[u8] = b"baz";
    let mut item = pool2.get_item(item_key2).unwrap();
    pool2.save(item.tag(&Value::from("bar")).unwrap());
    for _item in pool.get_items(&[item_key1, item_key2]).unwrap() {
        // run generator
    }
}

/// `new class extends ArrayAdapter { function commit(): bool { return
/// false; } }`.
struct FailingCommit(ArrayAdapter);

impl CacheItemPoolInterface for FailingCommit {
    type Item = CacheItem;

    fn get_item(&self, key: &[u8]) -> Result<CacheItem, Throwable> {
        self.0.get_item(key)
    }

    fn get_items(&self, keys: &[&[u8]]) -> Result<Vec<CacheItem>, Throwable> {
        self.0.get_items(keys)
    }

    fn has_item(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.0.has_item(key)
    }

    fn clear(&self) -> bool {
        self.0.clear()
    }

    fn delete_item(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.0.delete_item(key)
    }

    fn delete_items(&self, keys: &[&[u8]]) -> Result<bool, Throwable> {
        self.0.delete_items(keys)
    }

    fn save(&self, item: &CacheItem) -> bool {
        self.0.save(item)
    }

    fn save_deferred(&self, item: &CacheItem) -> bool {
        self.0.save_deferred(item)
    }

    fn commit(&self) -> bool {
        false
    }
}

impl AdapterInterface for FailingCommit {
    fn clear_prefix(&self, prefix: &[u8]) -> bool {
        self.0.clear_prefix(prefix)
    }

    fn debug_type(&self) -> String {
        "ArrayAdapter@anonymous".to_owned()
    }

    fn reset_pool(&self) {
        self.0.reset();
    }
}

#[test]
fn testResetClearsInternalStateEvenOnCommitFailure() {
    let _clock = time_sensitive();
    let pool = Arc::new(FailingCommit(ArrayAdapter::new()));

    let adapter = TagAwareAdapter::new(pool, None, None);
    let mut item = adapter.get_item(b"foo").unwrap();
    item.set(Value::from("bar"));
    adapter.save_deferred(&item);

    // Simulate some known tag versions
    adapter.set_known_tag_version(b"tag1", 0.0, Value::Int(1));

    adapter.reset();

    assert!(
        adapter.deferred_keys().is_empty(),
        "The deferred items must be cleared even if commit fails."
    );
    assert!(
        adapter.known_tags().is_empty(),
        "The known tag versions must be cleared even if commit fails."
    );
}
