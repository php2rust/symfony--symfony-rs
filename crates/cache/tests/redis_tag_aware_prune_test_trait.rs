//! RedisTagAwarePruneTestTrait.php at symfony/cache, for the pool of a
//! [`Case`]: `class` is the test class's namespace, and `redis` its
//! `self::$redis`.
//!
//! Upstream: symfony/cache Tests/Adapter/RedisTagAwarePruneTestTrait.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_cache::redis_tag_aware_adapter::RedisTagAwareAdapter;
use php2rs_rustfony_cache::redis_trait::RedisConnection;
use php2rs_rustfony_cache::{PruneableInterface, TagAwareAdapterInterface};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};
use symfony_cache_contracts::{ItemInterface, NamespacedPoolInterface};

use crate::adapter_test_case::{Case, Pool, create_cache_pool};
use crate::redis_adapter_test::namespace;

/// `self::$redis` and the raw keys of the pool's items.
struct Raw<'a> {
    redis: &'a RedisConnection,
    namespace: Vec<u8>,
}

impl<'a> Raw<'a> {
    fn new<C: Case>(class: &str, redis: &'a RedisConnection, pool: &Pool<C::Pool>) -> Self {
        Self {
            redis,
            namespace: namespace(class, &pool.dir()),
        }
    }

    /// `getPruneRawKey($key)`.
    fn key(&self, key: &[u8]) -> Vec<u8> {
        [&self.namespace, &b":"[..], key].concat()
    }

    /// `getPruneRawTagKey($tag)`.
    fn tag_key(&self, tag: &str) -> Vec<u8> {
        self.key(&[b"\x01tags\x01", tag.as_bytes()].concat())
    }

    fn del(&self, key: &[u8]) {
        self.redis.call("DEL", key, &[]).unwrap().unwrap();
    }

    /// `(int) self::$redis->exists($key)`.
    fn exists(&self, key: &[u8]) -> i64 {
        let reply = self.redis.call("EXISTS", key, &[]).unwrap().unwrap();
        php2rs_compatibility_tools::value::ops::to_int(&reply)
    }
}

fn save_tagged(pool: &RedisTagAwareAdapter, key: &[u8], tag: &str) {
    let mut item = pool.get_item(key).unwrap();
    item.set(Value::from("value"));
    item.tag(&Value::from(tag)).unwrap();
    pool.save(&item);
}

pub fn test_prune_removes_dangling_references<C>(class: &str, redis: &RedisConnection)
where
    C: Case<Pool = RedisTagAwareAdapter>,
{
    let pool = create_cache_pool::<C>("testPruneRemovesDanglingReferencesFromTagSets");
    let raw = Raw::new::<C>(class, redis, &pool);

    let tag = "prune-tag-dangling";
    for key in [&b"prune-live"[..], b"prune-dead"] {
        save_tagged(&pool, key, tag);
    }

    // simulate expiry or eviction happening behind the adapter's back
    raw.del(&raw.key(b"prune-dead"));

    assert!(pool.prune());

    let members = redis.call("SMEMBERS", &raw.tag_key(tag), &[]).unwrap();
    assert_eq!(
        Value::Array(PhpArray::list([Value::String(
            raw.key(b"prune-live").into()
        )])),
        members.unwrap()
    );
    assert!(pool.get_item(b"prune-live").unwrap().is_hit());

    pool.invalidate_tags(&[tag.as_bytes()]).unwrap();
    assert!(!pool.get_item(b"prune-live").unwrap().is_hit());
}

pub fn test_prune_removes_orphaned_tag_sets<C>(class: &str, redis: &RedisConnection)
where
    C: Case<Pool = RedisTagAwareAdapter>,
{
    let pool = create_cache_pool::<C>("testPruneRemovesOrphanedTagSets");
    let raw = Raw::new::<C>(class, redis, &pool);

    let tag = "prune-tag-orphaned";
    save_tagged(&pool, b"prune-orphaned", tag);

    assert_eq!(1, raw.exists(&raw.tag_key(tag)));

    raw.del(&raw.key(b"prune-orphaned"));

    assert!(pool.prune());

    assert_eq!(0, raw.exists(&raw.tag_key(tag)));
}

pub fn test_prune_removes_references_to_sub_namespaced_items<C>(
    class: &str,
    redis: &RedisConnection,
) where
    C: Case<Pool = RedisTagAwareAdapter>,
{
    let pool = create_cache_pool::<C>("testPruneRemovesDanglingReferencesToSubNamespacedItems");
    let raw = Raw::new::<C>(class, redis, &pool);
    let sub_pool = pool.with_sub_namespace(b"prune-sub").unwrap();

    let tag = "prune-tag-sub";
    save_tagged(&sub_pool, b"prune-sub-item", tag);

    raw.del(&raw.key(b"prune-sub:prune-sub-item"));

    assert!(pool.prune());

    assert_eq!(0, raw.exists(&raw.tag_key(tag)));
}

fn save(pool: &RedisTagAwareAdapter, key: &[u8]) {
    let mut item = pool.get_item(key).unwrap();
    item.set(Value::from("value"));
    pool.save(&item);
}

pub fn test_prune_skips_keys_that_are_not_tag_sets<C>()
where
    C: Case<Pool = RedisTagAwareAdapter>,
{
    let pool = create_cache_pool::<C>("testPruneSkipsKeysThatAreNotTagSets");

    let key = b"prune-str\x01tags\x01inside";
    save(&pool, key);

    assert!(pool.prune());

    assert!(pool.get_item(key).unwrap().is_hit());

    pool.delete_item(key).unwrap();
}

pub fn test_prune_skips_keys_after_a_command_failed<C>(class: &str, redis: &RedisConnection)
where
    C: Case<Pool = RedisTagAwareAdapter>,
{
    let pool = create_cache_pool::<C>("testPruneSkipsKeysThatAreNotTagSetsAfterACommandFailed");
    let raw = Raw::new::<C>(class, redis, &pool);

    let key = b"prune-err\x01tags\x01inside";
    save(&pool, key);

    let reply = redis.call("SMEMBERS", &raw.key(key), &[]);
    assert!(!matches!(reply, Ok(Ok(Value::Array(_)))));

    assert!(pool.prune());
    assert!(pool.get_item(key).unwrap().is_hit());

    pool.delete_item(key).unwrap();
}
