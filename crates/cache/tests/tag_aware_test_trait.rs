//! The TagAwareTestTrait.php tests, for a [`Case`] whose pool is tag
//! aware. Names and assertions are PHPUnit's. Another `createCachePool()`
//! in the same test is a pool in the same directory (upstream's share one).
//!
//! Upstream: symfony/cache Tests/Adapter/TagAwareTestTrait.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_cache::TagAwareAdapterInterface;
use php2rs_rustfony_cache::exception::{Exception, Kind};
use php2rs_rustfony_cache::psr16_cache::Psr16Cache;
use php2rs_rustfony_cache::tag_aware_adapter::TAGS_PREFIX;
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Ttl};
use psr_simple_cache::CacheInterface as _;
use symfony_cache_contracts::{
    ItemInterface, METADATA_EXPIRY, METADATA_TAGS, NamespacedPoolInterface,
};

use crate::adapter_test_case::{
    Case, Pool, clock, create_cache_pool, create_cache_pool_with, pause,
};

fn tag(value: &str) -> Value {
    Value::from(value)
}

/// Another `createCachePool()` in the test: a pool over the same items.
fn another<C: Case>(pool: &Pool<C::Pool>) -> C::Pool {
    C::create(&pool.dir(), 0)
}

fn hit<P: CacheItemPoolInterface>(pool: &P, key: &[u8]) -> bool {
    pool.get_item(key).unwrap().is_hit()
}

pub fn test_invalid_tag<C: Case>()
where
    C::Pool: TagAwareAdapterInterface,
{
    let _clock = clock::<C>();
    let pool = create_cache_pool::<C>("testInvalidTag");
    let mut item = pool.get_item(b"foo").unwrap();

    let error = item.tag(&tag(":")).map(|_| ()).unwrap_err();
    let e = Exception::of(error.as_ref()).expect("a cache exception");
    assert_eq!(e.kind, Kind::InvalidArgument);
}

pub fn test_invalidate_tags<C: Case>()
where
    C::Pool: TagAwareAdapterInterface,
{
    let _clock = clock::<C>();
    let pool = create_cache_pool::<C>("testInvalidateTags");

    let mut i0 = pool.get_item(b"i0").unwrap();
    let mut i1 = pool.get_item(b"i1").unwrap();
    let mut i2 = pool.get_item(b"i2").unwrap();
    let mut i3 = pool.get_item(b"i3").unwrap();
    let foo_item = pool.get_item(b"foo").unwrap();

    pool.save(i0.tag(&tag("bar")).unwrap());
    pool.save(i1.tag(&tag("foo")).unwrap());
    pool.save(i2.tag(&tag("foo")).unwrap().tag(&tag("bar")).unwrap());
    pool.save(i3.tag(&tag("foo")).unwrap().tag(&tag("baz")).unwrap());
    pool.save(&foo_item);

    pool.invalidate_tags(&[b"bar"]).unwrap();

    assert!(!hit(&*pool, b"i0"));
    assert!(hit(&*pool, b"i1"));
    assert!(!hit(&*pool, b"i2"));
    assert!(hit(&*pool, b"i3"));
    assert!(hit(&*pool, b"foo"));

    pool.invalidate_tags(&[b"foo"]).unwrap();

    assert!(!hit(&*pool, b"i1"));
    assert!(!hit(&*pool, b"i3"));
    assert!(hit(&*pool, b"foo"));

    let another_pool_instance = another::<C>(&pool);

    assert!(!hit(&another_pool_instance, b"i1"));
    assert!(!hit(&another_pool_instance, b"i3"));
    assert!(hit(&another_pool_instance, b"foo"));
}

pub fn test_invalidate_commits<C: Case>()
where
    C::Pool: TagAwareAdapterInterface,
{
    let _clock = clock::<C>();
    let pool = create_cache_pool::<C>("testInvalidateCommits");

    let mut foo_item = pool.get_item(b"foo").unwrap();
    foo_item.tag(&tag("tag")).unwrap();

    pool.save_deferred(foo_item.set(Value::from("foo")));
    pool.invalidate_tags(&[b"tag"]).unwrap();

    let foo_item = pool.get_item(b"foo").unwrap();

    assert!(foo_item.is_hit());
}

pub fn test_tags_are_cleaned_on_save<C: Case>()
where
    C::Pool: TagAwareAdapterInterface,
{
    let _clock = clock::<C>();
    let pool = create_cache_pool::<C>("testTagsAreCleanedOnSave");

    let mut i = pool.get_item(b"k").unwrap();
    pool.save(i.tag(&tag("foo")).unwrap());

    let mut i = pool.get_item(b"k").unwrap();
    pool.save(i.tag(&tag("bar")).unwrap());

    pool.invalidate_tags(&[b"foo"]).unwrap();
    assert!(hit(&*pool, b"k"));
}

pub fn test_tags_are_cleaned_on_delete<C: Case>()
where
    C::Pool: TagAwareAdapterInterface,
{
    let _clock = clock::<C>();
    let pool = create_cache_pool::<C>("testTagsAreCleanedOnDelete");

    let mut i = pool.get_item(b"k").unwrap();
    pool.save(i.tag(&tag("foo")).unwrap());
    pool.delete_item(b"k").unwrap();

    pool.save(&pool.get_item(b"k").unwrap());
    pool.invalidate_tags(&[b"foo"]).unwrap();

    assert!(hit(&*pool, b"k"));
}

pub fn test_tags_are_kept_on_save_after_concurrent_removal<C: Case>()
where
    C::Pool: TagAwareAdapterInterface,
{
    let _clock = clock::<C>();
    let pool = create_cache_pool::<C>("testTagsAreKeptOnSaveAfterConcurrentRemoval");
    pool.save(pool.get_item(b"k").unwrap().tag(&tag("foo")).unwrap());

    let mut i = pool.get_item(b"k").unwrap();
    another::<C>(&pool).invalidate_tags(&[b"foo"]).unwrap();
    pool.save(i.tag(&tag("foo")).unwrap());
    pool.invalidate_tags(&[b"foo"]).unwrap();

    assert!(!hit(&*pool, b"k"));

    pool.save(pool.get_item(b"k").unwrap().tag(&tag("foo")).unwrap());

    let mut i = pool.get_item(b"k").unwrap();
    another::<C>(&pool).delete_item(b"k").unwrap();
    pool.save(i.tag(&tag("foo")).unwrap());
    pool.invalidate_tags(&[b"foo"]).unwrap();

    assert!(!hit(&*pool, b"k"));
}

pub fn test_tag_item_expiry<C: Case>()
where
    C::Pool: TagAwareAdapterInterface,
{
    let _clock = clock::<C>();
    let pool = create_cache_pool_with::<C>("testTagItemExpiry", 10);

    let mut item = pool.get_item(b"foo").unwrap();
    item.tag(&Value::Array(PhpArray::from_iter([(0_i64, tag("baz"))])))
        .unwrap();
    item.expires_after(Some(Ttl::Seconds(100)));

    pool.save(&item);
    pool.invalidate_tags(&[b"baz"]).unwrap();
    assert!(!hit(&*pool, b"foo"));

    pause::<C>(20);

    assert!(!hit(&*pool, b"foo"));
}

fn tags_of(metadata: &PhpArray) -> Option<Value> {
    metadata.get(&Key::from(METADATA_TAGS)).cloned()
}

pub fn test_get_metadata<C: Case>()
where
    C::Pool: TagAwareAdapterInterface,
{
    let _clock = clock::<C>();
    let pool = create_cache_pool::<C>("testGetMetadata");
    let foo_tags = || {
        let mut tags = PhpArray::new();
        tags.insert("foo", Value::from("foo"));
        Some(Value::Array(tags))
    };

    let mut i = pool.get_item(b"k").unwrap();
    assert_eq!(PhpArray::new(), i.get_metadata());
    pool.save(i.tag(&tag("foo")).unwrap());
    assert_eq!(foo_tags(), tags_of(&i.get_metadata()));

    let i = pool.get_item(b"k").unwrap();
    assert_eq!(foo_tags(), tags_of(&i.get_metadata()));
    assert_eq!(None, i.get_metadata().get(&Key::from(METADATA_EXPIRY)));
}

pub fn test_refresh_after_expires<C: Case>()
where
    C::Pool: TagAwareAdapterInterface,
{
    let _clock = clock::<C>();
    let pool = create_cache_pool::<C>("testRefreshAfterExpires");
    pool.clear();

    let mut cache_item = pool.get_item(b"test").unwrap();

    assert!(!cache_item.is_hit());

    // write cache with expires
    cache_item.set(Value::from("test"));
    cache_item.tag(&tag("1234")).unwrap();
    cache_item.expires_after(Some(Ttl::Seconds(1)));

    pool.save(&cache_item);

    let cache_item = pool.get_item(b"test").unwrap();
    assert!(cache_item.is_hit());

    // wait until expired
    pause::<C>(2);

    // item should not longer be a hit
    let mut cache_item = pool.get_item(b"test").unwrap();
    assert!(!cache_item.is_hit());

    // update expired item
    cache_item.set(Value::from("test"));
    cache_item.tag(&tag("1234")).unwrap();
    cache_item.expires_after(Some(Ttl::Seconds(1)));

    pool.save(&cache_item);

    // item should be again a hit
    let cache_item = pool.get_item(b"test").unwrap();
    assert!(cache_item.is_hit());
}

pub fn test_namespaces_and_tags<C: Case>()
where
    C::Pool: TagAwareAdapterInterface + NamespacedPoolInterface,
{
    let _clock = clock::<C>();
    let pool = create_cache_pool::<C>("testNamespacesAndTags");
    pool.clear();

    let mut item = pool.get_item(b"foo").unwrap();
    item.tag(&tag("baz")).unwrap();
    pool.save(&item);

    let derived = pool.with_sub_namespace(b"derived").unwrap();
    let mut item = derived.get_item(b"bar").unwrap();
    item.tag(&tag("baz")).unwrap();
    derived.save(&item);

    assert!(hit(&*pool, b"foo"));
    assert!(hit(&derived, b"bar"));

    pool.invalidate_tags(&[b"baz"]).unwrap();

    assert!(!hit(&*pool, b"foo"));
    assert!(!hit(&derived, b"bar"));
}

/// The PSR-6 trait of the port has no error for `save()`: a reserved key
/// gives `false`.
pub fn test_keys_cannot_overwrite_tags<C: Case>()
where
    C::Pool: TagAwareAdapterInterface + 'static,
{
    let _clock = clock::<C>();
    let pool = create_cache_pool::<C>("testKeysCannotOverwriteTags");
    let mut item = pool.get_item(b"foo").unwrap();
    item.set(Value::from("Foo"));
    pool.save(item.tag(&tag("bar")).unwrap());
    let psr16 = Psr16Cache::new(Arc::new(another::<C>(&pool)));
    psr16.get(b"baz", Value::Null).unwrap();

    for key in [
        [b"bar", TAGS_PREFIX].concat(),
        [TAGS_PREFIX, b"bar"].concat(),
        b"\0tags\0foo".to_vec(),
    ] {
        let key = &*key;
        // InvalidArgumentException is caught
        if let Ok(mut item) = pool.get_item(key) {
            item.set(Value::Array(PhpArray::new()));
            pool.save(&item);
        }
        let _ = psr16.set(key, Value::Array(PhpArray::new()), None);
    }

    pool.invalidate_tags(&[b"bar"]).unwrap();
    assert!(!hit(&*pool, b"foo"));
}
