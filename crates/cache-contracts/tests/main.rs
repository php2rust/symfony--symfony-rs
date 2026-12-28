//! The one test binary: `CacheTrait::doGet()` on an in-memory PSR-6 pool.
//! The package has no PHPUnit tests upstream; symfony/cache's adapter tests
//! cover `get()` through its pools.
//!
//! Upstream: none

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_cache_contracts::{ItemInterface, METADATA_CTIME, METADATA_EXPIRY, do_get};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Throwable, Ttl};

#[derive(Clone, Debug, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "a test item: its hit flag and what the test checks"
)]
struct Item {
    key: Vec<u8>,
    value: Value,
    hit: bool,
    metadata: PhpArray,
    expiry_reset: bool,
}

impl CacheItemInterface for Item {
    fn get_key(&self) -> &[u8] {
        &self.key
    }

    fn get(&self) -> Value {
        self.value.clone()
    }

    fn is_hit(&self) -> bool {
        self.hit
    }

    fn set(&mut self, value: Value) -> &mut Self {
        self.value = value;
        self
    }

    fn expires_at(&mut self, expiration: Option<&DateTimeImmutable>) -> &mut Self {
        self.expiry_reset = expiration.is_none();
        self
    }

    fn expires_after(&mut self, _: Option<Ttl>) -> &mut Self {
        self
    }
}

impl ItemInterface for Item {
    fn tag(&mut self, _: &Value) -> Result<&mut Self, Throwable> {
        Ok(self)
    }

    fn get_metadata(&self) -> PhpArray {
        self.metadata.clone()
    }
}

#[derive(Default)]
struct Pool {
    items: Mutex<HashMap<Vec<u8>, Item>>,
}

#[expect(
    clippy::unwrap_used,
    reason = "a test pool; a poisoned lock fails the test"
)]
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap()
}

impl CacheItemPoolInterface for Pool {
    type Item = Item;

    fn get_item(&self, key: &[u8]) -> Result<Item, Throwable> {
        Ok(lock(&self.items).get(key).cloned().unwrap_or_else(|| Item {
            key: key.to_vec(),
            ..Item::default()
        }))
    }

    fn get_items(&self, keys: &[&[u8]]) -> Result<Vec<Item>, Throwable> {
        keys.iter().map(|k| self.get_item(k)).collect()
    }

    fn has_item(&self, key: &[u8]) -> Result<bool, Throwable> {
        Ok(lock(&self.items).contains_key(key))
    }

    fn clear(&self) -> bool {
        lock(&self.items).clear();
        true
    }

    fn delete_item(&self, key: &[u8]) -> Result<bool, Throwable> {
        lock(&self.items).remove(key);
        Ok(true)
    }

    fn delete_items(&self, keys: &[&[u8]]) -> Result<bool, Throwable> {
        keys.iter()
            .try_for_each(|k| self.delete_item(k).map(drop))?;
        Ok(true)
    }

    fn save(&self, item: &Item) -> bool {
        let mut item = item.clone();
        item.hit = true;
        lock(&self.items).insert(item.key.clone(), item);
        true
    }

    fn save_deferred(&self, item: &Item) -> bool {
        self.save(item)
    }

    fn commit(&self) -> bool {
        true
    }
}

fn get(pool: &Pool, key: &[u8], value: i64, beta: Option<f64>) -> Result<Value, Throwable> {
    let mut metadata = PhpArray::new();
    do_get(
        pool,
        "Pool",
        key,
        &mut |_, _| Ok(Value::Int(value)),
        beta,
        &mut metadata,
        None,
    )
}

fn int(value: &Value) -> i64 {
    match value {
        Value::Int(i) => *i,
        _ => panic!("not an int"),
    }
}

#[test]
fn a_miss_is_computed_and_saved_a_hit_is_not() {
    let pool = Pool::default();
    assert_eq!(int(&get(&pool, b"k", 1, None).unwrap()), 1);
    assert_eq!(int(&get(&pool, b"k", 2, None).unwrap()), 1);
}

#[test]
fn an_infinite_beta_recomputes() {
    let pool = Pool::default();
    get(&pool, b"k", 1, None).unwrap();
    assert_eq!(int(&get(&pool, b"k", 2, Some(f64::INFINITY)).unwrap()), 2);
    assert_eq!(int(&get(&pool, b"k", 3, None).unwrap()), 2);
}

#[test]
fn a_callback_can_refuse_saving() {
    let pool = Pool::default();
    let mut metadata = PhpArray::new();
    let value = do_get(
        &pool,
        "Pool",
        b"k",
        &mut |_, save| {
            *save = false;
            Ok(Value::Int(5))
        },
        None,
        &mut metadata,
        None,
    )
    .unwrap();
    assert_eq!(int(&value), 5);
    assert!(!pool.has_item(b"k").unwrap());
}

#[test]
fn a_negative_beta_is_an_error() {
    let pool = Pool::default();
    let error = get(&pool, b"k", 1, Some(-1.0)).unwrap_err();
    assert_eq!(
        error.to_string(),
        "Argument \"$beta\" provided to \"Pool::get()\" must be a positive number, -1.000000 given."
    );
}

#[test]
fn an_expired_hit_is_recomputed_early_and_its_expiry_reset() {
    let pool = Pool::default();
    let mut metadata = PhpArray::new();
    metadata.insert(METADATA_EXPIRY, Value::Float(1.0));
    metadata.insert(METADATA_CTIME, Value::Int(1000));
    let item = Item {
        key: b"k".to_vec(),
        value: Value::Int(1),
        hit: true,
        metadata,
        expiry_reset: false,
    };
    pool.save(&item);
    let mut seen = PhpArray::new();
    let mut reset = false;
    let value = do_get(
        &pool,
        "Pool",
        b"k",
        &mut |item, _| {
            reset = item.expiry_reset;
            Ok(Value::Int(2))
        },
        Some(1.0),
        &mut seen,
        None,
    )
    .unwrap();
    assert_eq!(int(&value), 2);
    assert!(reset);
    assert_eq!(seen.len(), 2);
}
