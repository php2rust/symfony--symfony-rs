//! NullAdapterTest.php at symfony/cache
//! 385f37a95296a9d4bc0204c9c49ee4765d4fe989. Names and assertions are
//! PHPUnit's.
//!
//! Upstream: symfony/cache Tests/Adapter/NullAdapterTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_cache::{NullAdapter, TagAwareAdapterInterface};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};
use symfony_cache_contracts::{CacheInterface, ItemInterface};

fn create_cache_pool() -> NullAdapter {
    NullAdapter::new()
}

#[test]
fn testGetItem() {
    let adapter = create_cache_pool();
    let item = adapter.get_item(b"key").unwrap();
    assert!(!item.is_hit());
    assert!(
        matches!(item.get(), Value::Null),
        "Item's value must be null when isHit is false."
    );
}

#[test]
fn testGet() {
    let adapter = create_cache_pool();
    let mut fetched = Vec::new();
    let mut metadata = PhpArray::new();
    adapter
        .get(
            b"myKey",
            &mut |item, _| {
                fetched.push(item.clone());
                Ok(Value::Null)
            },
            None,
            &mut metadata,
        )
        .unwrap();
    assert_eq!(fetched.len(), 1);
    let item = &fetched[0];
    assert!(!item.is_hit());
    assert!(
        matches!(item.get(), Value::Null),
        "Item's value must be null when isHit is false."
    );
    assert_eq!(item.get_key(), b"myKey");
}

#[test]
fn testHasItem() {
    assert!(!create_cache_pool().has_item(b"key").unwrap());
}

#[test]
fn testGetItems() {
    let adapter = create_cache_pool();
    let mut keys: Vec<&[u8]> = vec![b"foo", b"bar", b"baz", b"biz"];
    let items = adapter.get_items(&keys.clone()).unwrap();
    let mut count = 0;
    for item in &items {
        let key = item.get_key();
        assert!(keys.contains(&key), "Cache key cannot change.");
        assert!(!item.is_hit());
        keys.retain(|k| *k != key);
        count += 1;
    }
    assert_eq!(count, 4);
}

#[test]
fn testIsHit() {
    let adapter = create_cache_pool();
    let item = adapter.get_item(b"key").unwrap();
    assert!(!item.is_hit());
}

#[test]
fn testClear() {
    assert!(CacheItemPoolInterface::clear(&create_cache_pool()));
}

#[test]
fn testDeleteItem() {
    assert!(create_cache_pool().delete_item(b"key").unwrap());
}

#[test]
fn testDeleteItems() {
    assert!(
        create_cache_pool()
            .delete_items(&[b"key", b"foo", b"bar"])
            .unwrap()
    );
}

#[test]
fn testSave() {
    let adapter = create_cache_pool();
    let item = adapter.get_item(b"key").unwrap();
    assert!(!item.is_hit());
    assert!(
        matches!(item.get(), Value::Null),
        "Item's value must be null when isHit is false."
    );
    assert!(adapter.save(&item));
}

#[test]
fn testDeferredSave() {
    let adapter = create_cache_pool();
    let item = adapter.get_item(b"key").unwrap();
    assert!(!item.is_hit());
    assert!(
        matches!(item.get(), Value::Null),
        "Item's value must be null when isHit is false."
    );
    assert!(adapter.save_deferred(&item));
}

#[test]
fn testCommit() {
    let adapter = create_cache_pool();
    let item = adapter.get_item(b"key").unwrap();
    assert!(!item.is_hit());
    assert!(
        matches!(item.get(), Value::Null),
        "Item's value must be null when isHit is false."
    );
    assert!(adapter.save_deferred(&item));
    assert!(create_cache_pool().commit());
}

#[test]
fn testTaggable() {
    let adapter = create_cache_pool();
    let mut item = adapter.get_item(b"any_item").unwrap();
    let mut tags = PhpArray::new();
    tags.push(Value::from("tag1")).unwrap();
    item.tag(&Value::Array(tags)).unwrap();
}

#[test]
fn testInvalidateTags() {
    let adapter = create_cache_pool();
    assert!(TagAwareAdapterInterface::invalidate_tags(&adapter, &[b"foo"]).unwrap());
}
