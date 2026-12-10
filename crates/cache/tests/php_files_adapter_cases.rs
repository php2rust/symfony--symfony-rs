//! The AdapterTestCase.php tests that PhpFilesAdapterTest.php and
//! PhpFilesAdapterAppendOnlyTest.php inherit, for a `PhpFilesAdapter` in
//! either mode. Names and assertions are PHPUnit's. The classes are in
//! the `time-sensitive` group: phpunit-bridge's `ClockMock` mocks `time()`,
//! `microtime()` and `sleep()`, here php-value's clock
//! (`php_value::clock::mock`).
//!
//! Each test has its own directory (upstream's share
//! `sys_get_temp_dir().'/symfony-cache'`, but PHPUnit runs them one at a
//! time and Rust runs them in parallel).
//!
//! Upstream: symfony/cache Tests/Adapter/AdapterTestCase.php

use std::cell::Cell;
use std::path::PathBuf;

use php_value::clock::{mock, sleep};
use php_value::date_interval::DateInterval;
use php_value::object::Closure;
use php_value::{Key, PhpArray, PhpObject, Value};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Ttl};
use symfony_cache::{AdapterInterface, PhpFilesAdapter, PruneableInterface};
use symfony_cache_contracts::{
    CacheInterface, ItemInterface, METADATA_CTIME, METADATA_EXPIRY, NamespacedPoolInterface,
};

/// The pool a test class makes, and the directory it is in.
pub struct Pool {
    pub cache: PhpFilesAdapter,
    dir: PathBuf,
}

impl Drop for Pool {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl std::ops::Deref for Pool {
    type Target = PhpFilesAdapter;

    fn deref(&self) -> &PhpFilesAdapter {
        &self.cache
    }
}

/// `createCachePool()`: `new PhpFilesAdapter('sf-cache', 0, null,
/// $appendOnly)`, in a directory of the test's own.
pub fn create_cache_pool(append_only: bool, test: &str) -> Pool {
    let dir = std::env::temp_dir().join(format!(
        "symfony-rs-php-files-{}-{test}-{}",
        if append_only {
            "append-only"
        } else {
            "default"
        },
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let bytes = php_value::path::from_path(&dir);
    let cache = PhpFilesAdapter::create(b"sf-cache", 0, Some(&bytes), append_only).unwrap();
    Pool { cache, dir }
}

/// `@group time-sensitive`: the clock stands still until `sleep()`.
pub fn time_sensitive() -> php_value::clock::MockClock {
    mock(1_700_000_000)
}

fn get(cache: &PhpFilesAdapter, key: &[u8], f: impl FnOnce() -> Value) -> Value {
    let mut f = Some(f);
    let mut metadata = PhpArray::new();
    cache
        .get(
            key,
            &mut |_, _| Ok(f.take().map_or(Value::Null, |f| f())),
            None,
            &mut metadata,
        )
        .unwrap()
}

fn int(value: &Value) -> i64 {
    match value {
        Value::Int(i) => *i,
        other => panic!("not an int: {}", other.debug_type()),
    }
}

fn save(cache: &PhpFilesAdapter, key: &[u8], value: Value) -> bool {
    let mut item = cache.get_item(key).unwrap();
    item.set(value);
    cache.save(&item)
}

pub fn test_get(append_only: bool) {
    let _clock = time_sensitive();
    let cache = create_cache_pool(append_only, "testGet");
    cache.clear();
    let value = i64::from(u32::from_le_bytes(*b"rand")) & 0x7fff_ffff;

    let mut metadata = PhpArray::new();
    let got = cache
        .get(
            b"foo",
            &mut |item, _| {
                assert_eq!(item.get_key(), b"foo");
                Ok(Value::Int(value))
            },
            None,
            &mut metadata,
        )
        .unwrap();
    assert_eq!(int(&got), value);

    let item = cache.get_item(b"foo").unwrap();
    assert_eq!(int(&item.get()), value);

    let mut is_hit = true;
    let got = cache
        .get(
            b"foo",
            &mut |_, _| {
                is_hit = false;
                Ok(Value::Null)
            },
            Some(0.0),
            &mut metadata,
        )
        .unwrap();
    assert_eq!(int(&got), value);
    assert!(is_hit);

    let got = cache
        .get(
            b"foo",
            &mut |item, _| {
                is_hit = false;
                assert!(item.is_hit());
                assert_eq!(int(&item.get()), value);
                Ok(Value::Null)
            },
            Some(f64::INFINITY),
            &mut metadata,
        )
        .unwrap();
    assert!(got.is_null());
    assert!(!is_hit);

    // a CallbackInterface object is called as a closure is
    let got = cache
        .get(
            b"bar",
            &mut |item, _| {
                assert_eq!(item.get_key(), b"bar");
                Ok(Value::Int(value))
            },
            None,
            &mut metadata,
        )
        .unwrap();
    assert_eq!(int(&got), value);
}

pub fn test_recursive_get(append_only: bool) {
    let _clock = time_sensitive();
    let cache = create_cache_pool(append_only, "testRecursiveGet");
    let counter = Cell::new(0);
    let next = || {
        counter.set(counter.get() + 1);
        Value::Int(counter.get())
    };
    let v = get(&cache, b"k1", || {
        get(&cache, b"k2", next);
        get(&cache, b"k2", next) // ensure the callback is called once
    });
    assert_eq!(counter.get(), 1);
    assert_eq!(int(&v), 1);
    assert_eq!(int(&get(&cache, b"k2", || Value::Int(2))), 1);
}

pub fn test_dont_save_when_asked_not_to(append_only: bool) {
    let _clock = time_sensitive();
    let cache = create_cache_pool(append_only, "testDontSaveWhenAskedNotTo");
    let mut metadata = PhpArray::new();
    let v1 = cache
        .get(
            b"some-key",
            &mut |_, save| {
                *save = false;
                Ok(Value::Int(1))
            },
            None,
            &mut metadata,
        )
        .unwrap();
    assert_eq!(int(&v1), 1);

    let v2 = get(&cache, b"some-key", || Value::Int(2));
    assert_eq!(
        int(&v2),
        2,
        "First value was cached and should not have been"
    );

    let v3 = get(&cache, b"some-key", || {
        panic!("Value should have come from cache")
    });
    assert_eq!(int(&v3), 2);
}

/// Not under the mocked clock: `ClockMock` mocks `usleep()` by moving
/// `microtime()` 0.999 s, which php-value's whole-second clock cannot, so
/// the test sleeps.
pub fn test_get_metadata(append_only: bool) {
    let cache = create_cache_pool(append_only, "testGetMetadata");

    cache.delete_item(b"foo").unwrap();
    let mut metadata = PhpArray::new();
    cache
        .get(
            b"foo",
            &mut |item, _| {
                item.expires_after(Some(Ttl::Seconds(10)));
                std::thread::sleep(std::time::Duration::from_millis(999));
                Ok(Value::from("bar"))
            },
            None,
            &mut metadata,
        )
        .unwrap();

    let item = cache.get_item(b"foo").unwrap();

    let metadata = item.get_metadata();
    let ctime = metadata
        .get(&Key::from(METADATA_CTIME))
        .expect("the metadata has a ctime");
    assert!((int(ctime) - 999).abs() <= 150, "{ctime:?}");
    let expiry = metadata
        .get(&Key::from(METADATA_EXPIRY))
        .expect("the metadata has an expiry");
    assert!(
        (int(expiry) - (9 + php_value::clock::time())).abs() <= 1,
        "{expiry:?}"
    );
}

pub fn test_expiration(append_only: bool) {
    let _clock = time_sensitive();
    let cache = create_cache_pool(append_only, "testExpiration");
    let mut item = cache.get_item(b"k1").unwrap();
    item.set(Value::from("v1"))
        .expires_after(Some(Ttl::Seconds(2)));
    cache.save(&item);
    let mut item = cache.get_item(b"k2").unwrap();
    item.set(Value::from("v2"))
        .expires_after(Some(Ttl::Seconds(366 * 86400)));
    cache.save(&item);

    sleep(3);
    let item = cache.get_item(b"k1").unwrap();
    assert!(!item.is_hit());
    assert!(
        item.get().is_null(),
        "Item's value must be null when isHit() is false."
    );

    let item = cache.get_item(b"k2").unwrap();
    assert!(item.is_hit());
    assert_eq!(item.get(), Value::from("v2"));
}

/// `NotUnserializable`: upstream exports it and its `__unserialize()`
/// throws when the file is read, so the item is a miss. This port's
/// `VarExporter::export()` refuses objects, so its save fails and the
/// item is a miss as well.
#[derive(Debug)]
struct NotUnserializable;

impl PhpObject for NotUnserializable {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Cache\\Tests\\Adapter\\NotUnserializable"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

pub fn test_not_unserializable(append_only: bool) {
    let _clock = time_sensitive();
    let cache = create_cache_pool(append_only, "testNotUnserializable");

    save(&cache, b"foo", Value::new_object(NotUnserializable));
    assert!(!cache.get_item(b"foo").unwrap().is_hit());

    let mut item = cache.get_items(&[b"foo"]).unwrap().pop().unwrap();
    item.set(Value::new_object(NotUnserializable));
    cache.save(&item);
    let item = cache.get_items(&[b"foo"]).unwrap().pop().unwrap();
    assert!(!item.is_hit());
}

/// `isPruned($cache, $name)`: the item's file is gone.
fn is_pruned(cache: &PhpFilesAdapter, name: &[u8]) -> bool {
    let file = cache.backend().get_file(name, false);
    !php_value::path::to_path(&file).is_some_and(|p| p.exists())
}

pub fn test_prune(append_only: bool) {
    let _clock = time_sensitive();
    let cache = create_cache_pool(append_only, "testPrune");

    let do_set = |name: &[u8], value: &str, expires_after: Option<&str>| {
        let mut item = cache.get_item(name).unwrap();
        item.set(Value::from(value));
        if let Some(spec) = expires_after {
            let interval = DateInterval::new(spec.as_bytes()).unwrap().unwrap();
            item.expires_after(Some(Ttl::Interval(interval)));
        }
        cache.save(&item);
    };

    do_set(b"foo", "foo-val", Some("PT05S"));
    do_set(b"bar", "bar-val", Some("PT10S"));
    do_set(b"baz", "baz-val", Some("PT15S"));
    do_set(b"qux", "qux-val", Some("PT20S"));

    sleep(30);
    assert!(cache.prune());
    assert!(is_pruned(&cache, b"foo"));
    assert!(is_pruned(&cache, b"bar"));
    assert!(is_pruned(&cache, b"baz"));
    assert!(is_pruned(&cache, b"qux"));

    do_set(b"foo", "foo-val", None);
    do_set(b"bar", "bar-val", Some("PT20S"));
    do_set(b"baz", "baz-val", Some("PT40S"));
    do_set(b"qux", "qux-val", Some("PT80S"));

    assert!(cache.prune());
    assert!(!is_pruned(&cache, b"foo"));
    assert!(!is_pruned(&cache, b"bar"));
    assert!(!is_pruned(&cache, b"baz"));
    assert!(!is_pruned(&cache, b"qux"));

    sleep(30);
    assert!(cache.prune());
    assert!(!is_pruned(&cache, b"foo"));
    assert!(is_pruned(&cache, b"bar"));
    assert!(!is_pruned(&cache, b"baz"));
    assert!(!is_pruned(&cache, b"qux"));

    sleep(30);
    assert!(cache.prune());
    assert!(!is_pruned(&cache, b"foo"));
    assert!(is_pruned(&cache, b"baz"));
    assert!(!is_pruned(&cache, b"qux"));

    sleep(30);
    assert!(cache.prune());
    assert!(!is_pruned(&cache, b"foo"));
    assert!(is_pruned(&cache, b"qux"));
}

pub fn test_clear_prefix(append_only: bool) {
    let _clock = time_sensitive();
    let cache = create_cache_pool(append_only, "testClearPrefix");
    cache.clear();
    save(&cache, b"foobar", Value::Int(1));
    save(&cache, b"barfoo", Value::Int(2));
    cache.clear_prefix(b"foo");
    assert!(!cache.has_item(b"foobar").unwrap());
    assert!(cache.has_item(b"barfoo").unwrap());
}

pub fn test_clear_prefix_with_underscore(append_only: bool) {
    let _clock = time_sensitive();
    let cache = create_cache_pool(append_only, "testClearPrefixWithUnderscore");
    cache.clear();
    save(&cache, b"DC2_REGION_product_region_key", Value::Int(1));
    save(&cache, b"other_key", Value::Int(2));
    assert!(cache.clear_prefix(b"DC2_REGION_"));
    assert!(!cache.has_item(b"DC2_REGION_product_region_key").unwrap());
    assert!(cache.has_item(b"other_key").unwrap());
}

/// `provideInvalidPrefixes()`.
const INVALID_PREFIXES: [(&str, &[u8]); 6] = [
    ("single quote", b"foo' OR 1=1; --"),
    ("percent wildcard", b"foo%"),
    ("space", b"foo bar"),
    ("null byte", b"foo\0bar"),
    ("backslash", b"foo\\bar"),
    ("slash", b"foo/bar"),
];

pub fn test_clear_with_invalid_prefix(append_only: bool) {
    let _clock = time_sensitive();
    for (name, prefix) in INVALID_PREFIXES {
        let cache = create_cache_pool(append_only, "testClearWithInvalidPrefix");
        cache.clear();
        save(&cache, b"foobar", Value::Int(1));
        assert!(!cache.clear_prefix(prefix), "{name}");
        assert!(cache.has_item(b"foobar").unwrap(), "{name}");
    }
}

pub fn test_weird_data_matching_metadata_wrapped_values(append_only: bool) {
    let _clock = time_sensitive();
    let cache = create_cache_pool(append_only, "testWeirdDataMatchingMetadataWrappedValues");
    cache.clear();
    let mut inner = PhpArray::new();
    inner.push(Value::Int(1)).unwrap();
    let mut weird = PhpArray::new();
    weird.insert(1_234_567_890_i64, Value::Array(inner));
    save(&cache, b"foobar", Value::Array(weird));
    assert!(cache.has_item(b"foobar").unwrap());
}

pub fn test_null_byte_in_key(append_only: bool) {
    let cache = create_cache_pool(append_only, "testNullByteInKey");
    save(&cache, b"a\0b", Value::Int(123));
    assert_eq!(int(&cache.get_item(b"a\0b").unwrap().get()), 123);
}

pub fn test_numeric_keys_work_after_memory_leak_prevention(append_only: bool) {
    let cache = create_cache_pool(append_only, "testNumericKeysWorkAfterMemoryLeakPrevention");
    save(&cache, b"50", Value::from("value-50"));
    for i in 0..1001 {
        cache.get_item(i.to_string().as_bytes()).unwrap();
    }
    assert_eq!(
        cache.get_item(b"50").unwrap().get(),
        Value::from("value-50")
    );
}

pub fn test_errors_dont_invalidate(append_only: bool) {
    let _clock = time_sensitive();
    let cache = create_cache_pool(append_only, "testErrorsDontInvalidate");
    let mut item = cache.get_item(b"foo").unwrap();
    item.set(Value::from("bar"));
    assert!(cache.save(&item));
    assert!(cache.has_item(b"foo").unwrap());

    item.set(Closure::object(|_| Value::Null));
    assert!(!cache.save(&item));
    assert_eq!(cache.get_item(b"foo").unwrap().get(), Value::from("bar"));
}

pub fn test_namespaces(append_only: bool) {
    let _clock = time_sensitive();
    let cache = create_cache_pool(append_only, "testNamespaces");

    // assertInstanceOf(NamespacedPoolInterface::class, $cache)
    let derived: PhpFilesAdapter =
        NamespacedPoolInterface::with_sub_namespace(&*cache, b"derived").unwrap();
    save(&derived, b"foo", Value::from("Foo"));
    assert!(!cache.get_item(b"foo").unwrap().is_hit());

    save(&cache, b"bar", Value::from("Bar"));
    assert!(!derived.get_item(b"bar").unwrap().is_hit());
    assert!(cache.get_item(b"bar").unwrap().is_hit());

    let derived = cache.with_sub_namespace(b"derived").unwrap();
    assert!(derived.get_item(b"foo").unwrap().is_hit());
}
