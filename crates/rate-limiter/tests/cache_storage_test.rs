//! Upstream: symfony/rate-limiter Tests/Storage/CacheStorageTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::serialize::{Classes, serialize, unserialize};
use php2rs_compatibility_tools::value::{PhpObject, Value};
use php2rs_rustfony_rate_limiter::policy::rate::Rate;
use php2rs_rustfony_rate_limiter::policy::sliding_window::SlidingWindow;
use php2rs_rustfony_rate_limiter::policy::token_bucket::TokenBucket;
use php2rs_rustfony_rate_limiter::policy::window::Window;
use php2rs_rustfony_rate_limiter::state_classes::StateClasses;
use php2rs_rustfony_rate_limiter::storage::cache_storage::CacheStorage;
use php2rs_rustfony_rate_limiter::storage::storage_interface::StorageInterface;
use php2rs_rustfony_rate_limiter::{State, php};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Throwable, Ttl};
use symfony_cache::filesystem_adapter::FilesystemAdapter;

use crate::support::time_sensitive;

/// What the mocks saw.
#[derive(Debug, Default)]
struct Calls {
    get_item: Vec<Vec<u8>>,
    expires_after: Vec<Option<i64>>,
    save: Vec<Vec<u8>>,
    delete_item: Vec<Vec<u8>>,
}

/// `createMock(CacheItemInterface::class)`.
#[derive(Debug, Clone)]
struct ItemMock {
    key: Vec<u8>,
    value: Value,
    hit: bool,
    calls: Arc<Mutex<Calls>>,
}

impl CacheItemInterface for ItemMock {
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

    fn expires_at(&mut self, _expiration: Option<&DateTimeImmutable>) -> &mut Self {
        self
    }

    fn expires_after(&mut self, time: Option<Ttl>) -> &mut Self {
        let seconds = match time {
            Some(Ttl::Seconds(seconds)) => Some(seconds),
            _ => None,
        };
        self.calls.lock().unwrap().expires_after.push(seconds);
        self
    }
}

/// `createMock(CacheItemPoolInterface::class)`: `getItem()` gives an item
/// holding `value`.
#[derive(Debug, Clone, Default)]
struct PoolMock {
    value: Value,
    hit: bool,
    calls: Arc<Mutex<Calls>>,
}

impl PoolMock {
    fn returning(value: Value, hit: bool) -> Self {
        Self {
            value,
            hit,
            calls: Arc::default(),
        }
    }
}

impl CacheItemPoolInterface for PoolMock {
    type Item = ItemMock;

    fn get_item(&self, key: &[u8]) -> Result<ItemMock, Throwable> {
        self.calls.lock().unwrap().get_item.push(key.to_vec());
        Ok(ItemMock {
            key: key.to_vec(),
            value: self.value.clone(),
            hit: self.hit,
            calls: Arc::clone(&self.calls),
        })
    }

    fn get_items(&self, _keys: &[&[u8]]) -> Result<Vec<ItemMock>, Throwable> {
        unreachable!("not expected")
    }

    fn has_item(&self, _key: &[u8]) -> Result<bool, Throwable> {
        unreachable!("not expected")
    }

    fn clear(&self) -> bool {
        unreachable!("not expected")
    }

    fn delete_item(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.calls.lock().unwrap().delete_item.push(key.to_vec());
        Ok(true)
    }

    fn delete_items(&self, _keys: &[&[u8]]) -> Result<bool, Throwable> {
        unreachable!("not expected")
    }

    fn save(&self, item: &ItemMock) -> bool {
        self.calls.lock().unwrap().save.push(item.key.clone());
        true
    }

    fn save_deferred(&self, _item: &ItemMock) -> bool {
        unreachable!("not expected")
    }

    fn commit(&self) -> bool {
        unreachable!("not expected")
    }
}

fn sha1_test() -> Vec<u8> {
    php::sha1("test").into_bytes()
}

#[test]
fn testSave() {
    let _clock = time_sensitive();
    let pool = PoolMock::default();
    let storage = CacheStorage::new(pool.clone());

    let window: State = Arc::new(Window::new("test", 10, 20, None));
    storage.save(&window).unwrap();

    let data = serialize(&Value::Object(Arc::clone(&window) as _));
    let window = StateClasses::new().unserialize(data.as_bytes()).unwrap();
    storage.save(&window).unwrap();

    let calls = pool.calls.lock().unwrap();
    // expects($this->exactly(2))->method('expiresAfter')->with(10)
    assert_eq!(vec![Some(10), Some(10)], calls.expires_after);
    // expects($this->exactly(2))->method('save')->with($cacheItem)
    assert_eq!(vec![sha1_test(), sha1_test()], calls.save);
}

#[test]
fn testFetchExistingState() {
    let _clock = time_sensitive();
    let window = Window::new("test", 10, 20, None);
    let pool = PoolMock::returning(Value::Object(Arc::new(window.clone()) as State as _), true);
    let storage = CacheStorage::new(pool.clone());

    let fetched = storage.fetch("test").unwrap().unwrap();
    let fetched: &dyn PhpObject = &*fetched;
    assert_eq!(Some(&window), fetched.downcast_ref::<Window>());
    assert_eq!(vec![sha1_test()], pool.calls.lock().unwrap().get_item);
}

/// What a storage reads from a pool that does not know the classes of the
/// states: such a pool gives a `__PHP_Incomplete_Class` back.
fn assert_unlisted_state_is_read(state: State) {
    let data = serialize(&Value::Object(state as _));
    let stored = unserialize(data.as_bytes(), &Classes::new(), &Registry::empty()).unwrap();
    let storage = CacheStorage::new(PoolMock::returning(stored, true));

    let fetched = storage.fetch("test").unwrap().unwrap();
    assert_eq!(data, serialize(&Value::Object(fetched as _)));
}

#[test]
fn a_window_from_a_pool_without_its_class_keeps_its_hits() {
    let _clock = time_sensitive();
    let mut window = Window::new("test", 10, 20, None);
    window.add(3, None);
    assert_unlisted_state_is_read(Arc::new(window));
}

#[test]
fn a_sliding_window_from_a_pool_without_its_class_keeps_its_hits() {
    let _clock = time_sensitive();
    let mut window = SlidingWindow::new("test", 10).unwrap();
    window.add(3);
    assert_unlisted_state_is_read(Arc::new(window));
}

#[test]
fn a_token_bucket_from_a_pool_without_its_class_keeps_its_tokens() {
    let _clock = time_sensitive();
    let mut bucket = TokenBucket::new("test", 10, Rate::per_second(10).unwrap(), None).unwrap();
    bucket.set_tokens(4);
    assert_unlisted_state_is_read(Arc::new(bucket));
}

/// `cache.rate_limiter`: a pool that writes its values in files.
#[test]
fn a_pool_of_files_keeps_the_hits() {
    let _clock = time_sensitive();
    let folder = concat!(env!("CARGO_TARGET_TMPDIR"), "/rate-limiter");
    let pool = FilesystemAdapter::create(b"", 0, Some(folder.as_bytes()), None).unwrap();
    let storage = CacheStorage::new(pool);
    let mut window = Window::new("test", 60, 5, None);
    window.add(3, None);
    storage.save(&(Arc::new(window.clone()) as State)).unwrap();

    let fetched = storage.fetch("test").unwrap().unwrap();
    let fetched: &dyn PhpObject = &*fetched;
    assert_eq!(Some(&window), fetched.downcast_ref::<Window>());
}

#[test]
fn an_unknown_class_is_no_state() {
    let data = b"O:7:\"Unknown\":0:{}";
    let stored = unserialize(data, &Classes::new(), &Registry::empty()).unwrap();
    let storage = CacheStorage::new(PoolMock::returning(stored, true));
    assert!(storage.fetch("test").unwrap().is_none());
}

#[test]
fn testFetchExistingJunk() {
    let pool = PoolMock::returning(Value::from("junk"), true);
    let storage = CacheStorage::new(pool.clone());

    assert!(storage.fetch("test").unwrap().is_none());
    assert_eq!(vec![sha1_test()], pool.calls.lock().unwrap().get_item);
}

#[test]
fn testFetchNonExistingState() {
    let pool = PoolMock::returning(Value::Null, false);
    let storage = CacheStorage::new(pool.clone());

    assert!(storage.fetch("test").unwrap().is_none());
    assert_eq!(vec![sha1_test()], pool.calls.lock().unwrap().get_item);
}

#[test]
fn testDelete() {
    let pool = PoolMock::default();
    let storage = CacheStorage::new(pool.clone());

    storage.delete("test").unwrap();
    assert_eq!(vec![sha1_test()], pool.calls.lock().unwrap().delete_item);
}
