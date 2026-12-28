//! Psr16CacheTest.php at symfony/cache: the tests the class declares (the
//! cache/integration-tests `SimpleCacheTest` ones it inherits are not in
//! the manifest). `createSimpleCache($defaultLifetime)` is `new
//! Psr16Cache(new FilesystemAdapter('', $defaultLifetime))`, here in a
//! directory of the test's own. The class is in the `time-sensitive`
//! group: `sleep()` moves the mocked clock.
//!
//! Upstream: symfony/cache Tests/Psr16CacheTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use php2rs_rustfony_cache::psr16_cache::Psr16Cache;
use php2rs_rustfony_cache::{
    ArrayAdapter, FilesystemAdapter, PruneableInterface, ResettableInterface as _, TagAwareAdapter,
};
use psr_simple_cache::{CacheInterface, Ttl};

use crate::adapter_test_case::{
    FileCase, FilesystemCase, Pool, create_cache_pool_with, time_sensitive,
};
use crate::external_adapter::ExternalAdapter;
use crate::reset_adapters::reset_forwards_the_shutdown_flag;

/// `createSimpleCache($defaultLifetime)`, and a `FilesystemAdapter` in
/// the same directory and namespace, whose `getFile()` names the files of
/// the one the cache wraps (upstream reads that one from the private
/// `pool` property).
fn create_simple_cache(test: &str, default_lifetime: i64) -> (Psr16Cache, Pool<FilesystemAdapter>) {
    let pool = create_cache_pool_with::<FilesystemCase>(test, default_lifetime);
    let filesystem =
        FilesystemAdapter::create(b"", default_lifetime, Some(&pool.dir()), None).unwrap();
    (Psr16Cache::new(Arc::new(filesystem)), pool)
}

/// `class NotUnserializable`, whose `__unserialize()` throws.
#[derive(Debug)]
struct NotUnserializable;

impl PhpObject for NotUnserializable {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Cache\\Tests\\NotUnserializable"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

fn interval(spec: &str) -> Ttl {
    Ttl::Interval(DateInterval::new(spec.as_bytes()).unwrap().unwrap())
}

#[test]
fn testDefaultLifeTime() {
    let _clock = time_sensitive();
    let (cache, _pool) = create_simple_cache("psr16-testDefaultLifeTime", 2);
    cache.clear();

    cache.set(b"key.dlt", Value::from("value"), None).unwrap();
    php2rs_compatibility_tools::value::clock::sleep(1);

    assert!(
        cache
            .get(b"key.dlt", Value::Null)
            .unwrap()
            .identical(&Value::from("value"))
    );

    php2rs_compatibility_tools::value::clock::sleep(2);
    assert!(
        cache
            .get(b"key.dlt", Value::Null)
            .unwrap()
            .identical(&Value::Null)
    );

    cache.clear();
}

#[test]
fn testNotUnserializable() {
    let _clock = time_sensitive();
    let (cache, _pool) = create_simple_cache("psr16-testNotUnserializable", 0);
    cache.clear();

    let _ = cache.set(b"foo", Value::new_object(NotUnserializable), None);

    assert!(
        cache
            .get(b"foo", Value::Null)
            .unwrap()
            .identical(&Value::Null)
    );

    let _ = cache.set_multiple(&[(b"foo", Value::new_object(NotUnserializable))], None);

    let values = cache.get_multiple(&[b"foo"], Value::Null).unwrap();
    let (_, value) = values.last().unwrap();
    assert!(value.identical(&Value::Null));

    cache.clear();
}

#[test]
fn testPrune() {
    let _clock = time_sensitive();
    let (cache, pool) = create_simple_cache("psr16-testPrune", 0);
    let is_pruned = |name: &[u8]| {
        let file = FilesystemCase::get_file(&pool, name);
        !php2rs_compatibility_tools::value::path::to_path(&file).is_some_and(|p| p.exists())
    };
    cache.clear();

    cache
        .set(b"foo", Value::from("foo-val"), Some(interval("PT05S")))
        .unwrap();
    cache
        .set(b"bar", Value::from("bar-val"), Some(interval("PT10S")))
        .unwrap();
    cache
        .set(b"baz", Value::from("baz-val"), Some(interval("PT15S")))
        .unwrap();
    cache
        .set(b"qux", Value::from("qux-val"), Some(interval("PT20S")))
        .unwrap();

    php2rs_compatibility_tools::value::clock::sleep(30);
    cache.prune();
    assert!(is_pruned(b"foo"));
    assert!(is_pruned(b"bar"));
    assert!(is_pruned(b"baz"));
    assert!(is_pruned(b"qux"));

    cache.set(b"foo", Value::from("foo-val"), None).unwrap();
    cache
        .set(b"bar", Value::from("bar-val"), Some(interval("PT20S")))
        .unwrap();
    cache
        .set(b"baz", Value::from("baz-val"), Some(interval("PT40S")))
        .unwrap();
    cache
        .set(b"qux", Value::from("qux-val"), Some(interval("PT80S")))
        .unwrap();

    cache.prune();
    assert!(!is_pruned(b"foo"));
    assert!(!is_pruned(b"bar"));
    assert!(!is_pruned(b"baz"));
    assert!(!is_pruned(b"qux"));

    php2rs_compatibility_tools::value::clock::sleep(30);
    cache.prune();
    assert!(!is_pruned(b"foo"));
    assert!(is_pruned(b"bar"));
    assert!(!is_pruned(b"baz"));
    assert!(!is_pruned(b"qux"));

    php2rs_compatibility_tools::value::clock::sleep(30);
    cache.prune();
    assert!(!is_pruned(b"foo"));
    assert!(is_pruned(b"baz"));
    assert!(!is_pruned(b"qux"));

    php2rs_compatibility_tools::value::clock::sleep(30);
    cache.prune();
    assert!(!is_pruned(b"foo"));
    assert!(is_pruned(b"qux"));

    cache.clear();
}

/// `assertSame(['foo' => 'foo-val', 'bar' => 'bar-val'], ...)`.
fn assert_foo_bar(values: &[(Vec<u8>, Value)]) {
    assert_eq!(values.len(), 2);
    assert_eq!(values[0].0, b"foo");
    assert!(values[0].1.identical(&Value::from("foo-val")));
    assert_eq!(values[1].0, b"bar");
    assert!(values[1].1.identical(&Value::from("bar-val")));
}

#[test]
fn testGetMultipleWithTagAwareAdapter() {
    let cache = Psr16Cache::new(Arc::new(TagAwareAdapter::new(
        Arc::new(ArrayAdapter::new()),
        None,
        None,
    )));

    cache.set(b"foo", Value::from("foo-val"), None).unwrap();
    cache.set(b"bar", Value::from("bar-val"), None).unwrap();

    assert!(
        cache
            .get(b"foo", Value::Null)
            .unwrap()
            .identical(&Value::from("foo-val"))
    );
    assert!(
        cache
            .get(b"bar", Value::Null)
            .unwrap()
            .identical(&Value::from("bar-val"))
    );

    assert_foo_bar(&cache.get_multiple(&[b"foo", b"bar"], Value::Null).unwrap());
}

#[test]
fn testGetMultipleWithTtl() {
    let cache = Psr16Cache::new(Arc::new(ArrayAdapter::new()));

    cache
        .set(b"foo", Value::from("foo-val"), Some(Ttl::Seconds(60)))
        .unwrap();
    cache
        .set(b"bar", Value::from("bar-val"), Some(Ttl::Seconds(60)))
        .unwrap();

    assert!(
        cache
            .get(b"foo", Value::Null)
            .unwrap()
            .identical(&Value::from("foo-val"))
    );
    assert!(
        cache
            .get(b"bar", Value::Null)
            .unwrap()
            .identical(&Value::from("bar-val"))
    );

    assert_foo_bar(&cache.get_multiple(&[b"foo", b"bar"], Value::Null).unwrap());
}

/// `providePools()`: `'adapter'` and `'external pool'`.
fn provide_pools() -> [(&'static str, Psr16Cache); 2] {
    [
        ("adapter", Psr16Cache::new(Arc::new(ArrayAdapter::new()))),
        (
            "external pool",
            Psr16Cache::from_pool(ExternalAdapter::new(0)),
        ),
    ]
}

#[test]
fn testGetMultipleWithNumericStringKeys() {
    for (name, cache) in provide_pools() {
        cache.set(b"123", Value::from("foo-val"), None).unwrap();

        let values = cache.get_multiple(&[b"123", b"456"], Value::Null).unwrap();

        assert_eq!(values.len(), 2, "{name}");
        assert_eq!(values[0].0, b"123", "{name}");
        assert!(values[0].1.identical(&Value::from("foo-val")), "{name}");
        assert_eq!(values[1].0, b"456", "{name}");
        assert!(values[1].1.identical(&Value::Null), "{name}");
    }
}

#[test]
fn testGetMultipleReturnsUsableKeys() {
    for (name, cache) in provide_pools() {
        cache.set(b"123", Value::from("foo-val"), None).unwrap();

        let keys: Vec<Vec<u8>> = cache
            .get_multiple(&[b"123"], Value::Null)
            .unwrap()
            .into_iter()
            .map(|(key, _)| key)
            .collect();

        assert!(
            cache
                .get(&keys[0], Value::Null)
                .unwrap()
                .identical(&Value::from("foo-val")),
            "{name}"
        );
    }
}

#[test]
fn testResetForwardsTheShutdownFlagToShutdownAwarePoolsOnly() {
    reset_forwards_the_shutdown_flag(|inner| {
        let pool = Psr16Cache::new(inner);
        move |shutdown| pool.reset_with(shutdown)
    });
}
