//! The AdapterTestCase.php tests that PhpFilesAdapterTest.php,
//! PhpFilesAdapterAppendOnlyTest.php, FilesystemAdapterTest.php and
//! TagAwareAdapterTest.php inherit, for a [`Case`]: a `PhpFilesAdapter` in
//! either mode, a `FilesystemAdapter`, or a `TagAwareAdapter` over one.
//! Names and assertions are PHPUnit's. The classes are in the
//! `time-sensitive` group: phpunit-bridge's `ClockMock` mocks `time()`,
//! `microtime()` and `sleep()`, here php-value's clock
//! (`php2rs_compatibility_tools::value::clock::mock`).
//!
//! Each test has its own directory (upstream's share
//! `sys_get_temp_dir().'/symfony-cache'`, but PHPUnit runs them one at a
//! time and Rust runs them in parallel).
//!
//! Upstream: symfony/cache Tests/Adapter/AdapterTestCase.php

use std::cell::Cell;
use std::path::PathBuf;

use php2rs_compatibility_tools::value::clock::{mock, sleep};
use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_compatibility_tools::value::object::Closure;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Value};
use php2rs_rustfony_cache::abstract_adapter::{AbstractAdapter, Backend};
use php2rs_rustfony_cache::abstract_tag_aware_adapter::TagStorage;
use php2rs_rustfony_cache::exception::{Exception, Kind};
use php2rs_rustfony_cache::value_wrapper::Packed;
use php2rs_rustfony_cache::{
    AdapterInterface, CacheItem, FilesystemAdapter, PhpFilesAdapter, PruneableInterface,
};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Throwable, Ttl};
use symfony_cache_contracts::{
    CacheInterface, ItemInterface, METADATA_CTIME, METADATA_EXPIRY, METADATA_SAVE_FAILED,
    NamespacedPoolInterface,
};

/// A test class: the pool its `createCachePool()` makes.
pub trait Case {
    /// The pool.
    type Pool: AdapterInterface + CacheInterface<Item = CacheItem>;

    /// A name for the test's directory.
    const LABEL: &'static str;

    /// Whether the class is in the `time-sensitive` group, whose clock
    /// is mocked; the others (the Redis classes, in the `integration`
    /// group) wait for real.
    const TIME_SENSITIVE: bool = true;

    /// `createCachePool($defaultLifetime)`, in `dir`.
    fn create(dir: &[u8], default_lifetime: i64) -> Self::Pool;

    /// `createCachePool($defaultLifetime, $testMethod)`: the pool of a
    /// test method that wants another one, else [`Case::create`].
    fn create_for(dir: &[u8], default_lifetime: i64, test: &str) -> Self::Pool {
        let _ = test;
        Self::create(dir, default_lifetime)
    }
}

/// A test class whose pool keeps one file per item and prunes them.
pub trait FileCase: Case<Pool: PruneableInterface> {
    /// `getFile($name)` of the pool, for `isPruned()`.
    fn get_file(cache: &Self::Pool, name: &[u8]) -> Vec<u8>;
}

/// `PhpFilesAdapterTest` (`APPEND_ONLY` false) and
/// `PhpFilesAdapterAppendOnlyTest`: `new PhpFilesAdapter('sf-cache', 0,
/// null, $appendOnly)`.
pub struct PhpFilesCase<const APPEND_ONLY: bool>;

impl<const APPEND_ONLY: bool> Case for PhpFilesCase<APPEND_ONLY> {
    type Pool = PhpFilesAdapter;

    const LABEL: &'static str = if APPEND_ONLY {
        "php-files-append-only"
    } else {
        "php-files-default"
    };

    fn create(dir: &[u8], _default_lifetime: i64) -> PhpFilesAdapter {
        PhpFilesAdapter::create(b"sf-cache", 0, Some(dir), APPEND_ONLY).unwrap()
    }
}

impl<const APPEND_ONLY: bool> FileCase for PhpFilesCase<APPEND_ONLY> {
    fn get_file(cache: &PhpFilesAdapter, name: &[u8]) -> Vec<u8> {
        cache.backend().get_file(name, false)
    }
}

/// `FilesystemAdapterTest`: `new FilesystemAdapter('', $defaultLifetime)`.
pub struct FilesystemCase;

impl Case for FilesystemCase {
    type Pool = FilesystemAdapter;

    const LABEL: &'static str = "filesystem";

    fn create(dir: &[u8], default_lifetime: i64) -> FilesystemAdapter {
        FilesystemAdapter::create(b"", default_lifetime, Some(dir), None).unwrap()
    }
}

impl FileCase for FilesystemCase {
    fn get_file(cache: &FilesystemAdapter, name: &[u8]) -> Vec<u8> {
        cache.backend().get_file(name, false)
    }
}

/// The pool a test class makes, and the directory it is in.
pub struct Pool<P> {
    pub cache: P,
    dir: PathBuf,
}

impl<P> Pool<P> {
    /// The directory, as PHP sees it: another pool there shares the
    /// items (upstream's pools share `sys_get_temp_dir().'/symfony-cache'`).
    pub fn dir(&self) -> Vec<u8> {
        php2rs_compatibility_tools::value::path::from_path(&self.dir)
    }
}

impl<P> Drop for Pool<P> {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl<P> std::ops::Deref for Pool<P> {
    type Target = P;

    fn deref(&self) -> &P {
        &self.cache
    }
}

/// `createCachePool()`, in a directory of the test's own.
pub fn create_cache_pool<C: Case>(test: &str) -> Pool<C::Pool> {
    create_cache_pool_with::<C>(test, 0)
}

/// `createCachePool($defaultLifetime)`, in a directory of the test's own.
pub fn create_cache_pool_with<C: Case>(test: &str, default_lifetime: i64) -> Pool<C::Pool> {
    let dir = std::env::temp_dir().join(format!(
        "symfony-rs-{}-{test}-{}",
        C::LABEL,
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let bytes = php2rs_compatibility_tools::value::path::from_path(&dir);
    let cache = C::create_for(&bytes, default_lifetime, test);
    Pool { cache, dir }
}

/// The clock of a test of `C`: mocked for a `time-sensitive` class.
pub fn clock<C: Case>() -> Option<php2rs_compatibility_tools::value::clock::MockClock> {
    C::TIME_SENSITIVE.then(time_sensitive)
}

/// `sleep($seconds)` in a test of `C`: the mocked clock moves, or the
/// test waits for real.
pub fn pause<C: Case>(seconds: i64) {
    if C::TIME_SENSITIVE {
        sleep(seconds);
    } else {
        std::thread::sleep(std::time::Duration::from_secs(seconds.unsigned_abs()));
    }
}

/// `@group time-sensitive`: the clock stands still until `sleep()`.
pub fn time_sensitive() -> php2rs_compatibility_tools::value::clock::MockClock {
    mock(1_700_000_000)
}

fn get<P: CacheInterface<Item = CacheItem>>(
    cache: &P,
    key: &[u8],
    f: impl FnOnce() -> Value,
) -> Value {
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

fn save<P: CacheItemPoolInterface<Item = CacheItem>>(cache: &P, key: &[u8], value: Value) -> bool {
    let mut item = cache.get_item(key).unwrap();
    item.set(value);
    cache.save(&item)
}

pub fn test_get<C: Case>() {
    let _clock = clock::<C>();
    let cache = create_cache_pool::<C>("testGet");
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

pub fn test_recursive_get<C: Case>() {
    let _clock = clock::<C>();
    let cache = create_cache_pool::<C>("testRecursiveGet");
    let counter = Cell::new(0);
    let next = || {
        counter.set(counter.get() + 1);
        Value::Int(counter.get())
    };
    let v = get(&*cache, b"k1", || {
        get(&*cache, b"k2", next);
        get(&*cache, b"k2", next) // ensure the callback is called once
    });
    assert_eq!(counter.get(), 1);
    assert_eq!(int(&v), 1);
    assert_eq!(int(&get(&*cache, b"k2", || Value::Int(2))), 1);
}

pub fn test_dont_save_when_asked_not_to<C: Case>() {
    let _clock = clock::<C>();
    let cache = create_cache_pool::<C>("testDontSaveWhenAskedNotTo");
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

    let v2 = get(&*cache, b"some-key", || Value::Int(2));
    assert_eq!(
        int(&v2),
        2,
        "First value was cached and should not have been"
    );

    let v3 = get(&*cache, b"some-key", || {
        panic!("Value should have come from cache")
    });
    assert_eq!(int(&v3), 2);
}

/// Not under the mocked clock: `ClockMock` mocks `usleep()` by moving
/// `microtime()` 0.999 s, which php-value's whole-second clock cannot, so
/// the test sleeps.
pub fn test_get_metadata<C: Case>() {
    let cache = create_cache_pool::<C>("testGetMetadata");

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
        (int(expiry) - (9 + php2rs_compatibility_tools::value::clock::time())).abs() <= 1,
        "{expiry:?}"
    );
}

/// `$value = static fn () => null`, which cannot be serialized.
pub fn test_get_reports_failed_saves<C: Case>() {
    let _clock = clock::<C>();
    let cache = create_cache_pool::<C>("testGetReportsFailedSaves");
    cache.delete_items(&[b"foo", b"bar"]).unwrap();
    let failed = Key::from(METADATA_SAVE_FAILED);

    let value = Closure::object(|_| Value::Null);
    let mut metadata = PhpArray::new();
    let got = cache
        .get(b"foo", &mut |_, _| Ok(value.clone()), None, &mut metadata)
        .unwrap();
    assert!(got.identical(&value));
    assert_eq!(Some(&Value::Bool(true)), metadata.get(&failed));

    let got = cache
        .get(
            b"bar",
            &mut |_, _| Ok(Value::from("bar")),
            None,
            &mut metadata,
        )
        .unwrap();
    assert_eq!(Value::from("bar"), got);
    assert!(!metadata.contains_key(&failed));
}

pub fn test_expiration<C: Case>() {
    let _clock = clock::<C>();
    let cache = create_cache_pool::<C>("testExpiration");
    let mut item = cache.get_item(b"k1").unwrap();
    item.set(Value::from("v1"))
        .expires_after(Some(Ttl::Seconds(2)));
    cache.save(&item);
    let mut item = cache.get_item(b"k2").unwrap();
    item.set(Value::from("v2"))
        .expires_after(Some(Ttl::Seconds(366 * 86400)));
    cache.save(&item);

    pause::<C>(3);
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

pub fn test_not_unserializable<C: Case>() {
    let _clock = clock::<C>();
    let cache = create_cache_pool::<C>("testNotUnserializable");

    save(&*cache, b"foo", Value::new_object(NotUnserializable));
    assert!(!cache.get_item(b"foo").unwrap().is_hit());

    let mut item = cache.get_items(&[b"foo"]).unwrap().pop().unwrap();
    item.set(Value::new_object(NotUnserializable));
    cache.save(&item);
    let item = cache.get_items(&[b"foo"]).unwrap().pop().unwrap();
    assert!(!item.is_hit());
}

/// `isPruned($cache, $name)`: the item's file is gone.
/// A test class whose `testPrune` runs: `isPruned($cache, $name)`.
pub trait PruneCase: Case<Pool: PruneableInterface> {
    fn is_pruned(cache: &Self::Pool, name: &[u8]) -> bool;
}

impl<C: FileCase> PruneCase for C {
    /// The item's file is gone.
    fn is_pruned(cache: &C::Pool, name: &[u8]) -> bool {
        let file = C::get_file(cache, name);
        !php2rs_compatibility_tools::value::path::to_path(&file).is_some_and(|p| p.exists())
    }
}

fn is_pruned<C: PruneCase>(cache: &C::Pool, name: &[u8]) -> bool {
    C::is_pruned(cache, name)
}

pub fn test_prune<C: PruneCase>() {
    let _clock = clock::<C>();
    let cache = create_cache_pool::<C>("testPrune");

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

    pause::<C>(30);
    assert!(cache.prune());
    assert!(is_pruned::<C>(&cache, b"foo"));
    assert!(is_pruned::<C>(&cache, b"bar"));
    assert!(is_pruned::<C>(&cache, b"baz"));
    assert!(is_pruned::<C>(&cache, b"qux"));

    do_set(b"foo", "foo-val", None);
    do_set(b"bar", "bar-val", Some("PT20S"));
    do_set(b"baz", "baz-val", Some("PT40S"));
    do_set(b"qux", "qux-val", Some("PT80S"));

    assert!(cache.prune());
    assert!(!is_pruned::<C>(&cache, b"foo"));
    assert!(!is_pruned::<C>(&cache, b"bar"));
    assert!(!is_pruned::<C>(&cache, b"baz"));
    assert!(!is_pruned::<C>(&cache, b"qux"));

    pause::<C>(30);
    assert!(cache.prune());
    assert!(!is_pruned::<C>(&cache, b"foo"));
    assert!(is_pruned::<C>(&cache, b"bar"));
    assert!(!is_pruned::<C>(&cache, b"baz"));
    assert!(!is_pruned::<C>(&cache, b"qux"));

    pause::<C>(30);
    assert!(cache.prune());
    assert!(!is_pruned::<C>(&cache, b"foo"));
    assert!(is_pruned::<C>(&cache, b"baz"));
    assert!(!is_pruned::<C>(&cache, b"qux"));

    pause::<C>(30);
    assert!(cache.prune());
    assert!(!is_pruned::<C>(&cache, b"foo"));
    assert!(is_pruned::<C>(&cache, b"qux"));
}

pub fn test_clear_prefix<C: Case>() {
    let _clock = clock::<C>();
    let cache = create_cache_pool::<C>("testClearPrefix");
    cache.clear();
    save(&*cache, b"foobar", Value::Int(1));
    save(&*cache, b"barfoo", Value::Int(2));
    cache.clear_prefix(b"foo");
    assert!(!cache.has_item(b"foobar").unwrap());
    assert!(cache.has_item(b"barfoo").unwrap());
}

pub fn test_clear_prefix_with_underscore<C: Case>() {
    let _clock = clock::<C>();
    let cache = create_cache_pool::<C>("testClearPrefixWithUnderscore");
    cache.clear();
    save(&*cache, b"DC2_REGION_product_region_key", Value::Int(1));
    save(&*cache, b"other_key", Value::Int(2));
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

pub fn test_clear_with_invalid_prefix<C: Case>() {
    let _clock = clock::<C>();
    for (name, prefix) in INVALID_PREFIXES {
        let cache = create_cache_pool::<C>("testClearWithInvalidPrefix");
        cache.clear();
        save(&*cache, b"foobar", Value::Int(1));
        assert!(!cache.clear_prefix(prefix), "{name}");
        assert!(cache.has_item(b"foobar").unwrap(), "{name}");
    }
}

pub fn test_weird_data_matching_metadata_wrapped_values<C: Case>() {
    let _clock = clock::<C>();
    let cache = create_cache_pool::<C>("testWeirdDataMatchingMetadataWrappedValues");
    cache.clear();
    let mut inner = PhpArray::new();
    inner.push(Value::Int(1)).unwrap();
    let mut weird = PhpArray::new();
    weird.insert(1_234_567_890_i64, Value::Array(inner));
    save(&*cache, b"foobar", Value::Array(weird));
    assert!(cache.has_item(b"foobar").unwrap());
}

/// Keys are checked in every case here: PHP's `zend.assertions` has no
/// Rust counterpart.
pub fn test_invalid_key_without_assertions<C: Case>() {
    let _clock = clock::<C>();
    let cache = create_cache_pool::<C>("testInvalidKeyWithoutAssertions");

    let error = cache.get_item(b"user@name").unwrap_err();
    assert!(
        error.to_string().contains("contains reserved characters"),
        "{error}"
    );
}

pub fn test_null_byte_in_key<C: Case>() {
    let cache = create_cache_pool::<C>("testNullByteInKey");
    save(&*cache, b"a\0b", Value::Int(123));
    assert_eq!(int(&cache.get_item(b"a\0b").unwrap().get()), 123);
}

pub fn test_numeric_keys_work_after_memory_leak_prevention<C: Case>() {
    let cache = create_cache_pool::<C>("testNumericKeysWorkAfterMemoryLeakPrevention");
    save(&*cache, b"50", Value::from("value-50"));
    for i in 0..1001 {
        cache.get_item(i.to_string().as_bytes()).unwrap();
    }
    assert_eq!(
        cache.get_item(b"50").unwrap().get(),
        Value::from("value-50")
    );
}

pub fn test_errors_dont_invalidate<C: Case>() {
    let _clock = clock::<C>();
    let cache = create_cache_pool::<C>("testErrorsDontInvalidate");
    let mut item = cache.get_item(b"foo").unwrap();
    item.set(Value::from("bar"));
    assert!(cache.save(&item));
    assert!(cache.has_item(b"foo").unwrap());

    item.set(Closure::object(|_| Value::Null));
    assert!(!cache.save(&item));
    assert_eq!(cache.get_item(b"foo").unwrap().get(), Value::from("bar"));
}

pub fn test_namespaces<C: Case>()
where
    C::Pool: NamespacedPoolInterface,
{
    let _clock = clock::<C>();
    let cache = create_cache_pool::<C>("testNamespaces");

    // assertInstanceOf(NamespacedPoolInterface::class, $cache)
    let derived: C::Pool =
        NamespacedPoolInterface::with_sub_namespace(&*cache, b"derived").unwrap();
    save(&derived, b"foo", Value::from("Foo"));
    assert!(!cache.get_item(b"foo").unwrap().is_hit());

    save(&*cache, b"bar", Value::from("Bar"));
    assert!(!derived.get_item(b"bar").unwrap().is_hit());
    assert!(cache.get_item(b"bar").unwrap().is_hit());

    let derived = cache.with_sub_namespace(b"derived").unwrap();
    assert!(derived.get_item(b"foo").unwrap().is_hit());

    let mut item = cache.get_item(b"baz").unwrap();
    item.set(Value::from("Baz"));
    cache.save_deferred(&item);
    let derived: C::Pool = cache.with_sub_namespace(b"derived").unwrap();

    assert!(!derived.get_item(b"baz").unwrap().is_hit());
    assert!(cache.get_item(b"baz").unwrap().is_hit());
}

pub fn test_delete_items_keeps_deferred_items_when_a_key_is_invalid<C: Case>() {
    let _clock = clock::<C>();
    let cache = create_cache_pool::<C>("testDeleteItemsKeepsDeferredItemsWhenAKeyIsInvalid");
    // markTestSkipped('The pool does not store cache items.')
    if !save(&*cache, b"key0", Value::from("value")) || !cache.has_item(b"key0").unwrap() {
        return;
    }

    let mut item = cache.get_item(b"key1").unwrap();
    item.set(Value::from("value"));
    cache.save_deferred(&item);

    let error = cache
        .delete_items(&[b"key1", b"invalid{key"])
        .expect_err("InvalidArgumentException expected.");
    assert_eq!(
        Kind::InvalidArgument,
        Exception::of(&*error).expect("a cache exception").kind
    );

    cache.commit();

    assert!(cache.has_item(b"key1").unwrap());
}

pub fn test_default_life_time<C: Case>() {
    let _clock = clock::<C>();
    let cache = create_cache_pool_with::<C>("testDefaultLifeTime", 2);

    let mut item = cache.get_item(b"key.dlt").unwrap();
    item.set(Value::from("value"));
    cache.save(&item);
    pause::<C>(1);

    let item = cache.get_item(b"key.dlt").unwrap();
    assert!(item.is_hit());

    pause::<C>(2);
    let item = cache.get_item(b"key.dlt").unwrap();
    assert!(!item.is_hit());
}

/// `testClearWithSubNamespaceContainingSql`, for the SQL pools.
pub fn test_clear_with_sub_namespace_containing_sql<C: Case>()
where
    C::Pool: NamespacedPoolInterface,
{
    let _clock = clock::<C>();
    let cache = create_cache_pool::<C>("testClearWithSubNamespaceContainingSql");
    cache.clear();

    let derived: C::Pool = cache.with_sub_namespace(b"derived' OR 1=1 -- ").unwrap();
    let other: C::Pool = cache.with_sub_namespace(b"other").unwrap();
    save(&derived, b"foo", Value::from("Foo"));
    save(&other, b"foo", Value::from("Bar"));

    assert!(derived.clear());
    assert!(!derived.get_item(b"foo").unwrap().is_hit());
    assert!(other.get_item(b"foo").unwrap().is_hit());
}

/// `testClearWithSubNamespaceContainingLikeWildcards`, for the SQL pools.
pub fn test_clear_with_sub_namespace_containing_like_wildcards<C: Case>()
where
    C::Pool: NamespacedPoolInterface,
{
    let _clock = clock::<C>();
    let cache = create_cache_pool::<C>("testClearWithSubNamespaceContainingLikeWildcards");

    for (namespace, other_namespace) in [("a%", "abc"), ("a_", "ab"), ("a!b", "ab"), ("a!_", "a!x")]
    {
        cache.clear();

        let derived: C::Pool = cache.with_sub_namespace(namespace.as_bytes()).unwrap();
        let other: C::Pool = cache
            .with_sub_namespace(other_namespace.as_bytes())
            .unwrap();
        save(&derived, b"foo", Value::from("Foo"));
        save(&other, b"foo", Value::from("Bar"));

        assert!(derived.clear());
        assert!(
            !derived.get_item(b"foo").unwrap().is_hit(),
            "Clearing \"{namespace}\" left its own item."
        );
        assert!(
            other.get_item(b"foo").unwrap().is_hit(),
            "Clearing \"{namespace}\" deleted the item of \"{other_namespace}\"."
        );
    }
}

/// Runs `f` while `path` is read-only: `chmod($path, $mode)` before it,
/// `chmod($path, $restored)` after. It does not run when the user can write
/// there all the same (root, whom upstream's test does not expect).
#[cfg(unix)]
fn while_protected(path: &std::path::Path, f: impl FnOnce()) {
    use std::os::unix::fs::PermissionsExt;
    let dir = path.parent().unwrap();
    let chmod = |path: &std::path::Path, mode| {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    chmod(path, 0o444);
    chmod(dir, 0o555);
    let probe = dir.join("probe");
    if std::fs::write(&probe, b"").is_ok() {
        let _ = std::fs::remove_file(probe);
        eprintln!("skipped: this user can write in read-only directories");
    } else {
        f();
    }
    chmod(dir, 0o777);
    chmod(path, 0o666);
}

/// Windows doesn't delete read-only files.
#[cfg(windows)]
fn while_protected(path: &std::path::Path, f: impl FnOnce()) {
    let readonly = |on| {
        let mut permissions = std::fs::metadata(path).unwrap().permissions();
        permissions.set_readonly(on);
        std::fs::set_permissions(path, permissions).unwrap();
    };
    readonly(true);
    f();
    readonly(false);
}

pub fn test_delete_items_when_unlink_fails<C: FileCase>() {
    let _clock = clock::<C>();
    let cache = create_cache_pool::<C>("testDeleteItemsWhenUnlinkFails");

    save(&*cache, b"foo", Value::from("foo"));
    save(&*cache, b"bar", Value::from("bar"));

    let file =
        php2rs_compatibility_tools::value::path::to_path(&C::get_file(&cache, b"foo")).unwrap();
    while_protected(&file, || {
        assert!(!cache.delete_items(&[b"foo", b"bar"]).unwrap());
        assert!(cache.has_item(b"foo").unwrap());
        assert!(!cache.has_item(b"bar").unwrap());
    });
}

/// Upstream skips it on Windows, where files cannot be made unreadable.
#[cfg(unix)]
pub fn test_delete_items_when_file_is_not_readable<C: FileCase>() {
    use std::os::unix::fs::PermissionsExt;
    let _clock = clock::<C>();
    let cache = create_cache_pool::<C>("testDeleteItemsWhenFileIsNotReadable");

    save(&*cache, b"foo", Value::from("foo"));
    let file =
        php2rs_compatibility_tools::value::path::to_path(&C::get_file(&cache, b"foo")).unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();

    assert!(cache.delete_items(&[b"foo"]).unwrap());
    assert!(!cache.has_item(b"foo").unwrap());
}

/// Whether this is the separate process (`#[RunInSeparateProcess]`) of
/// `test`, in which no file can be longer than 64 KiB (128 KiB where `sh`
/// is bash) and the signal of a longer write is ignored. Else the test
/// runs again in such a process, and has to pass there.
#[cfg(unix)]
pub fn with_limited_file_size(test: &str) -> bool {
    const VARIABLE: &str = "SYMFONY_CACHE_LIMITED_FILE_SIZE";
    if std::env::var_os(VARIABLE).is_some() {
        return true;
    }
    let output = std::process::Command::new("sh")
        .args(["-c", "trap '' XFSZ; ulimit -f 128; exec \"$@\"", "sh"])
        .arg(std::env::current_exe().unwrap())
        .args(["--exact", test])
        .env(VARIABLE, "1")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && stdout.contains("1 passed"),
        "{stdout}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    false
}

/// A pool whose `doDelete()` gives `false`.
pub struct NoDelete<B>(pub B);

impl<B: Backend> Backend for NoDelete<B> {
    const CLASS: &'static str = B::CLASS;

    fn do_fetch(&self, ids: &[Vec<u8>]) -> Result<Vec<(Vec<u8>, Packed)>, Throwable> {
        self.0.do_fetch(ids)
    }

    fn do_have(&self, id: &[u8]) -> Result<bool, Throwable> {
        self.0.do_have(id)
    }

    fn do_clear(&self, namespace: &[u8]) -> Result<bool, Throwable> {
        self.0.do_clear(namespace)
    }

    fn do_delete(&self, _: &[Vec<u8>]) -> Result<bool, Throwable> {
        Ok(false)
    }

    fn do_save(&self, values: &[(Vec<u8>, Packed)], lifetime: i64) -> Result<bool, Throwable> {
        self.0.do_save(values, lifetime)
    }

    fn tag_storage(&self) -> Option<&dyn TagStorage> {
        self.0.tag_storage()
    }

    fn duplicate(&self) -> Self {
        Self(self.0.duplicate())
    }
}

/// `testFailedRemovalOfExpiredItemFailsCommit`.
pub fn failed_removal_of_expired_item_fails_commit<B: Backend>(backend: B) {
    let pool = AbstractAdapter::new(NoDelete(backend), b"", 0).unwrap();
    save(&pool, b"expired", Value::from("old"));
    let mut item = pool.get_item(b"expired").unwrap();
    item.expires_after(Some(Ttl::Seconds(-1)));
    pool.save_deferred(&item);

    assert!(!pool.commit());
    assert!(pool.has_item(b"expired").unwrap());
}
