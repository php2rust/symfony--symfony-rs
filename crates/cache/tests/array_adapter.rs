//! ArrayAdapterTest.php at symfony/cache
//! 385f37a95296a9d4bc0204c9c49ee4765d4fe989, with the AdapterTestCase.php
//! tests it inherits. Names and assertions are PHPUnit's. The class is in
//! the `time-sensitive` group: phpunit-bridge's `ClockMock` mocks
//! `microtime()` and `sleep()`, here php-value's clock
//! (`php2rs_compatibility_tools::value::clock::mock`). The tests `ArrayAdapterTest` skips are `n/a`
//! in the parity manifest.
//!
//! Upstream: symfony/cache Tests/Adapter/ArrayAdapterTest.php Tests/Adapter/AdapterTestCase.php

use std::cell::Cell;
use std::sync::Arc;

use php2rs_compatibility_tools::value::clock::{mock, sleep};
use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_compatibility_tools::value::deep_clone::{DeepCloner, NotInstantiable};
use php2rs_compatibility_tools::value::object::{Closure, EnumCase};
use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_compatibility_tools::value::value::{Object, new_object, same_object};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Value};
use php2rs_rustfony_cache::array_adapter::StoredValue;
use php2rs_rustfony_cache::exception::{Exception, Kind};
use php2rs_rustfony_cache::{AdapterInterface, ArrayAdapter};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Ttl};
use psr_log::{Context, LogLevel, LoggerInterface};
use symfony_cache_contracts::{CacheInterface, METADATA_SAVE_FAILED, NamespacedPoolInterface};
use symfony_clock::MockClock;

fn create_cache_pool(default_lifetime: i64) -> ArrayAdapter {
    ArrayAdapter::with_options(default_lifetime, true, 0.0, 0, None).unwrap()
}

/// `@group time-sensitive`: the clock stands still until `sleep()`.
fn time_sensitive() -> php2rs_compatibility_tools::value::clock::MockClock {
    mock(1_700_000_000)
}

fn get(cache: &ArrayAdapter, key: &[u8], f: impl FnOnce() -> Value) -> Value {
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

fn string(value: &Value) -> String {
    match value {
        Value::String(s) => String::from_utf8_lossy(s.as_bytes()).into_owned(),
        other => panic!("not a string: {}", other.debug_type()),
    }
}

fn save(cache: &ArrayAdapter, key: &[u8], value: Value) -> bool {
    let mut item = cache.get_item(key).unwrap();
    item.set(value);
    cache.save(&item)
}

#[test]
fn testGet() {
    let _clock = time_sensitive();
    let cache = create_cache_pool(0);
    cache.clear();
    let value = 4_711_i64;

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
    assert!(matches!(got, Value::Null));
    assert!(!is_hit);

    // A CallbackInterface object is a closure here.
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

#[test]
fn testRecursiveGet() {
    let _clock = time_sensitive();
    let cache = create_cache_pool(0);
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

/// `$value = static fn () => null`, which cannot be serialized.
#[test]
fn testGetReportsFailedSaves() {
    let _clock = time_sensitive();
    let cache = create_cache_pool(0);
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

#[test]
fn testDontSaveWhenAskedNotTo() {
    let _clock = time_sensitive();
    let cache = create_cache_pool(0);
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

#[test]
fn testDefaultLifeTime() {
    let _clock = time_sensitive();
    let cache = create_cache_pool(2);
    save(&cache, b"key.dlt", Value::from("value"));
    sleep(1);
    assert!(cache.get_item(b"key.dlt").unwrap().is_hit());
    sleep(2);
    assert!(!cache.get_item(b"key.dlt").unwrap().is_hit());
}

#[test]
fn testExpiration() {
    let _clock = time_sensitive();
    let cache = create_cache_pool(0);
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
        matches!(item.get(), Value::Null),
        "Item's value must be null when isHit() is false."
    );

    let item = cache.get_item(b"k2").unwrap();
    assert!(item.is_hit());
    assert_eq!(string(&item.get()), "v2");
}

/// `NotUnserializable`: `__unserialize()` throws, so `DeepCloner`
/// accepts it but its copy cannot be read back. Its copy here is a
/// `Frozen` whose own copy fails with that message.
#[derive(Debug)]
struct NotUnserializable;

#[derive(Debug)]
struct Frozen;

impl PhpObject for NotUnserializable {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Cache\\Tests\\Adapter\\NotUnserializable"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn deep_clone(&self, _: &mut DeepCloner) -> Result<Object, NotInstantiable> {
        Ok(new_object(Frozen))
    }
}

impl PhpObject for Frozen {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Cache\\Tests\\Adapter\\NotUnserializable"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn deep_clone(&self, _: &mut DeepCloner) -> Result<Object, NotInstantiable> {
        Err(NotInstantiable(PhpString::from(self.class())))
    }
}

#[test]
fn testNotUnserializable() {
    let _clock = time_sensitive();
    let cache = create_cache_pool(0);
    save(&cache, b"foo", Value::new_object(NotUnserializable));
    assert!(!cache.get_item(b"foo").unwrap().is_hit());

    let mut item = cache.get_items(&[b"foo"]).unwrap().pop().unwrap();
    item.set(Value::new_object(NotUnserializable));
    cache.save(&item);
    let item = cache.get_items(&[b"foo"]).unwrap().pop().unwrap();
    assert!(!item.is_hit());
}

#[test]
fn testClearPrefix() {
    let _clock = time_sensitive();
    let cache = create_cache_pool(0);
    cache.clear();
    save(&cache, b"foobar", Value::Int(1));
    save(&cache, b"barfoo", Value::Int(2));
    cache.clear_prefix(b"foo");
    assert!(!cache.has_item(b"foobar").unwrap());
    assert!(cache.has_item(b"barfoo").unwrap());
}

#[test]
fn testClearPrefixWithUnderscore() {
    let _clock = time_sensitive();
    let cache = create_cache_pool(0);
    cache.clear();
    save(&cache, b"DC2_REGION_product_region_key", Value::Int(1));
    save(&cache, b"other_key", Value::Int(2));
    assert!(cache.clear_prefix(b"DC2_REGION_"));
    assert!(!cache.has_item(b"DC2_REGION_product_region_key").unwrap());
    assert!(cache.has_item(b"other_key").unwrap());
}

#[test]
fn testWeirdDataMatchingMetadataWrappedValues() {
    let _clock = time_sensitive();
    let cache = create_cache_pool(0);
    cache.clear();
    let mut inner = PhpArray::new();
    inner.push(Value::Int(1)).unwrap();
    let mut weird = PhpArray::new();
    weird.insert(1_234_567_890_i64, Value::Array(inner));
    save(&cache, b"foobar", Value::Array(weird));
    assert!(cache.has_item(b"foobar").unwrap());
}

#[test]
fn testNullByteInKey() {
    let _clock = time_sensitive();
    let cache = create_cache_pool(0);
    save(&cache, b"a\0b", Value::Int(123));
    assert_eq!(int(&cache.get_item(b"a\0b").unwrap().get()), 123);
}

#[test]
fn testNumericKeysWorkAfterMemoryLeakPrevention() {
    let _clock = time_sensitive();
    let cache = create_cache_pool(0);
    save(&cache, b"50", Value::from("value-50"));
    for i in 0..1001 {
        cache.get_item(i.to_string().as_bytes()).unwrap();
    }
    assert_eq!(string(&cache.get_item(b"50").unwrap().get()), "value-50");
}

#[test]
fn testErrorsDontInvalidate() {
    let _clock = time_sensitive();
    let cache = create_cache_pool(0);
    let mut item = cache.get_item(b"foo").unwrap();
    item.set(Value::from("bar"));
    assert!(cache.save(&item));
    assert!(cache.has_item(b"foo").unwrap());

    item.set(Closure::object(|_| Value::Null));
    assert!(!cache.save(&item));
    assert_eq!(string(&cache.get_item(b"foo").unwrap().get()), "bar");
}

#[test]
fn testNamespaces() {
    let _clock = time_sensitive();
    let cache = create_cache_pool(0);

    let derived = cache.with_sub_namespace(b"derived").unwrap();
    save(&derived, b"foo", Value::from("Foo"));
    assert!(!cache.get_item(b"foo").unwrap().is_hit());

    save(&cache, b"bar", Value::from("Bar"));
    assert!(!derived.get_item(b"bar").unwrap().is_hit());
    assert!(cache.get_item(b"bar").unwrap().is_hit());

    let derived = cache.with_sub_namespace(b"derived").unwrap();
    assert!(derived.get_item(b"foo").unwrap().is_hit());

    let mut item = cache.get_item(b"baz").unwrap();
    item.set(Value::from("Baz"));
    cache.save_deferred(&item);
    let derived = cache.with_sub_namespace(b"derived").unwrap();

    assert!(!derived.get_item(b"baz").unwrap().is_hit());
    assert!(cache.get_item(b"baz").unwrap().is_hit());
}

#[test]
fn testDeleteItemsKeepsDeferredItemsWhenAKeyIsInvalid() {
    let _clock = time_sensitive();
    let cache = create_cache_pool(0);
    let mut item = cache.get_item(b"key1").unwrap();
    item.set(Value::from("value"));
    cache.save_deferred(&item);

    let error = cache.delete_items(&[b"key1", b"invalid{key"]).unwrap_err();
    assert_eq!(
        Exception::of(error.as_ref()).unwrap().kind,
        Kind::InvalidArgument
    );

    cache.commit();

    assert!(cache.has_item(b"key1").unwrap());
}

#[test]
fn testDeleteItemsValidatesEveryKeyBeforeDeleting() {
    let _clock = time_sensitive();
    let cache = create_cache_pool(0);
    save(&cache, b"key1", Value::from("value"));
    let error = cache.delete_items(&[b"key1", b"invalid{key"]).unwrap_err();
    assert_eq!(
        Exception::of(error.as_ref()).unwrap().kind,
        Kind::InvalidArgument
    );
    assert!(cache.has_item(b"key1").unwrap());
}

fn values(cache: &ArrayAdapter, raw: bool) -> Vec<(String, StoredValue)> {
    cache
        .get_values(raw)
        .into_iter()
        .map(|(k, v)| (String::from_utf8_lossy(&k).into_owned(), v))
        .collect()
}

fn value_of<'a>(values: &'a [(String, StoredValue)], key: &str) -> &'a StoredValue {
    &values
        .iter()
        .find(|(k, _)| k == key)
        .unwrap_or_else(|| panic!("no {key}"))
        .1
}

#[test]
fn testGetValuesHitAndMiss() {
    let _clock = time_sensitive();
    let cache = create_cache_pool(0);

    // Hit
    save(&cache, b"foo", Value::from("::4711"));
    let foo_item = cache.get_item(b"foo").unwrap();
    assert!(foo_item.is_hit());
    assert_eq!(string(&foo_item.get()), "::4711");

    // Miss (should be present as NULL in $values)
    cache.get_item(b"bar").unwrap();

    // Fail (should be missing from $values)
    save(&cache, b"buz", Closure::object(|_| Value::Null));

    let values = values(&cache, false);
    assert_eq!(values.len(), 2);
    let StoredValue::Plain(Value::String(foo)) = value_of(&values, "foo") else {
        panic!()
    };
    assert_eq!(foo.as_bytes(), serialize(&Value::from("::4711")).as_bytes());
    assert!(matches!(value_of(&values, "bar"), StoredValue::Miss));
}

#[test]
fn testGetValuesDistinguishesRecordedNullFromMiss() {
    let _clock = time_sensitive();
    let cache = create_cache_pool(0);

    // a deliberately cached null is a hit...
    save(&cache, b"recorded", Value::Null);
    assert!(cache.get_item(b"recorded").unwrap().is_hit());
    // ...while a looked-up but absent key is a tracked miss
    assert!(!cache.get_item(b"miss").unwrap().is_hit());

    // getValues() keeps them apart: the recorded null is serialized, the miss stays a bare null
    let values = values(&cache, false);
    let StoredValue::Plain(Value::String(recorded)) = value_of(&values, "recorded") else {
        panic!()
    };
    assert_eq!(recorded.as_bytes(), b"N;");
    assert!(matches!(value_of(&values, "miss"), StoredValue::Miss));

    // same in raw mode: the recorded null is wrapped in a DeepCloner
    let raw = self::values(&cache, true);
    assert!(matches!(value_of(&raw, "recorded"), StoredValue::Cloner(_)));
    assert!(matches!(value_of(&raw, "miss"), StoredValue::Miss));
}

#[test]
fn testGetValuesKeepsPlainStaticValuesUnwrapped() {
    let _clock = time_sensitive();
    let cache = create_cache_pool(0);
    save(&cache, b"plain", Value::from("no-colon"));
    save(&cache, b"int", Value::Int(42));
    save(&cache, b"colon", Value::from("a:b"));

    let raw = values(&cache, true);
    // plain static values stay unwrapped for performance
    let StoredValue::Plain(plain) = value_of(&raw, "plain") else {
        panic!()
    };
    assert_eq!(string(plain), "no-colon");
    let StoredValue::Plain(int_value) = value_of(&raw, "int") else {
        panic!()
    };
    assert_eq!(int(int_value), 42);
    // a string holding a colon is wrapped so it can't be mistaken for a serialized value
    let StoredValue::Cloner(colon) = value_of(&raw, "colon") else {
        panic!()
    };
    assert_eq!(string(colon), "a:b");
}

#[test]
fn testMaxLifetime() {
    let _clock = time_sensitive();
    let cache = ArrayAdapter::with_options(0, false, 1.0, 0, None).unwrap();
    let mut item = cache.get_item(b"foo").unwrap();
    item.expires_after(Some(Ttl::Seconds(2)));
    item.set(Value::Int(123));
    cache.save(&item);

    assert!(cache.has_item(b"foo").unwrap());
    sleep(1);
    assert!(!cache.has_item(b"foo").unwrap());
}

#[test]
fn testMaxItems() {
    let _clock = time_sensitive();
    let cache = ArrayAdapter::with_options(0, false, 0.0, 2, None).unwrap();
    for key in [b"foo", b"bar", b"buz"] {
        cache.save(&cache.get_item(key).unwrap());
    }
    assert!(!cache.has_item(b"foo").unwrap());
    assert!(cache.has_item(b"bar").unwrap());
    assert!(cache.has_item(b"buz").unwrap());

    cache.save(&cache.get_item(b"foo").unwrap());

    assert!(!cache.has_item(b"bar").unwrap());
    assert!(cache.has_item(b"buz").unwrap());
    assert!(cache.has_item(b"foo").unwrap());
}

#[test]
fn testClearKeepsLiveSubNamespaces() {
    let cache = ArrayAdapter::new();
    let child = cache
        .with_sub_namespace(b"parent")
        .unwrap()
        .with_sub_namespace(b"child")
        .unwrap();
    child.save(&child.get_item(b"before").unwrap());

    cache.clear();

    assert!(!child.has_item(b"before").unwrap());
    child.save(&child.get_item(b"after").unwrap());
    drop(child);

    assert!(
        cache
            .with_sub_namespace(b"parent")
            .unwrap()
            .with_sub_namespace(b"child")
            .unwrap()
            .has_item(b"after")
            .unwrap()
    );
}

/// A logger that lives as long as the pools that have it.
struct HoldingLogger {
    _value: Arc<()>,
}

impl LoggerInterface for HoldingLogger {
    fn log(&self, _: LogLevel, _: &str, _: Context) {}
}

/// The `\WeakReference` of the child: an item it held is gone from the
/// pool of the same namespace asked for afterwards, and no value is left.
#[test]
fn testClearReleasesUnusedSubNamespaces() {
    let cache = ArrayAdapter::new();
    let value = Arc::new(());
    let released = Arc::downgrade(&value);
    {
        let child = cache
            .with_sub_namespace(b"parent")
            .unwrap()
            .with_sub_namespace(b"child")
            .unwrap();
        child.set_logger(Arc::new(HoldingLogger { _value: value }));
    }
    assert!(released.upgrade().is_some());

    cache.clear();

    assert!(released.upgrade().is_none());
}

#[test]
fn testExpiredItemDoesNotEvictOlderLiveItem() {
    let clock = Arc::new(MockClock::new("now", None).unwrap());
    let cache = ArrayAdapter::with_options(0, true, 0.0, 2, Some(clock.clone())).unwrap();

    cache.save(&cache.get_item(b"live").unwrap());
    let mut short = cache.get_item(b"short").unwrap();
    short.expires_after(Some(Ttl::Seconds(1)));
    cache.save(&short);
    clock.sleep(2.0).unwrap();
    cache.save(&cache.get_item(b"new").unwrap());

    assert!(cache.has_item(b"live").unwrap());
    assert!(!cache.has_item(b"short").unwrap());
    assert!(cache.has_item(b"new").unwrap());
}

#[test]
fn testExpiredLeastRecentlyUsedItemsAreVacuumedBeforeThePoolIsFull() {
    let clock = Arc::new(MockClock::new("now", None).unwrap());
    let cache = ArrayAdapter::with_options(0, true, 0.0, 3, Some(clock.clone())).unwrap();

    let mut short = cache.get_item(b"short").unwrap();
    short.expires_after(Some(Ttl::Seconds(1)));
    cache.save(&short);
    cache.save(&cache.get_item(b"live").unwrap());
    clock.sleep(2.0).unwrap();
    cache.save(&cache.get_item(b"new").unwrap());

    let keys: Vec<Vec<u8>> = cache
        .get_values(false)
        .into_iter()
        .map(|(key, _)| key)
        .collect();
    assert_eq!(vec![b"live".to_vec(), b"new".to_vec()], keys);
}

#[test]
fn testValueThatFailsToUnserializeStaysAMiss() {
    let _clock = time_sensitive();
    let cache = create_cache_pool(0);
    save(&cache, b"foo", Value::new_object(NotUnserializable));

    assert!(!cache.get_item(b"foo").unwrap().is_hit());
    assert!(!cache.get_item(b"foo").unwrap().is_hit());
    assert!(!cache.get_items(&[b"foo"]).unwrap()[0].is_hit());
    assert!(!cache.has_item(b"foo").unwrap());
    assert_eq!(
        Value::from("computed"),
        get(&cache, b"foo", || Value::from("computed"))
    );
}

#[test]
fn testEnum() {
    let _clock = time_sensitive();
    let cache = ArrayAdapter::new();
    let foo = EnumCase::new(
        "Symfony\\Component\\Cache\\Tests\\Fixtures\\TestEnum",
        "Foo",
        None,
    )
    .object();
    save(&cache, b"foo", Value::Object(foo.clone()));
    let Value::Object(got) = cache.get_item(b"foo").unwrap().get() else {
        panic!()
    };
    assert!(same_object(&foo, &got));
}

#[test]
fn testClockAware() {
    let clock = Arc::new(MockClock::new("now", None).unwrap());
    let cache = ArrayAdapter::with_options(10, false, 0.0, 0, Some(clock.clone())).unwrap();
    cache.save(&cache.get_item(b"foo").unwrap());
    assert!(cache.has_item(b"foo").unwrap());
    clock.modify("+11 seconds").unwrap();
    assert!(!cache.has_item(b"foo").unwrap());
}

#[test]
fn testExpiresAfterFollowsTheClock() {
    for now in ["2000-01-01 00:00:00", "2037-01-01 00:00:00"] {
        let clock = Arc::new(MockClock::new(now, None).unwrap());
        let cache = ArrayAdapter::with_options(0, false, 0.0, 0, Some(clock.clone())).unwrap();

        let mut foo = cache.get_item(b"foo").unwrap();
        foo.expires_after(Some(Ttl::Seconds(10)));
        cache.save(&foo);
        let mut bar = cache.get_items(&[b"bar"]).unwrap().pop().unwrap();
        bar.expires_after(Some(Ttl::Interval(
            DateInterval::new(b"PT10S").unwrap().unwrap(),
        )));
        cache.save(&bar);

        assert!(cache.has_item(b"foo").unwrap());
        assert!(cache.has_item(b"bar").unwrap());

        clock.sleep(11).unwrap();

        assert!(!cache.has_item(b"foo").unwrap());
        assert!(!cache.has_item(b"bar").unwrap());
    }
}
