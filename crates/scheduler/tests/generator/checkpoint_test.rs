//! Port of Tests/Generator/CheckpointTest.php.
//!
//! Upstream: symfony/scheduler Tests/Generator/CheckpointTest.php

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{Key as ArrayKey, PhpArray, Value};
use php2rs_rustfony_scheduler::exception::Class;
use php2rs_rustfony_scheduler::generator::{Checkpoint, CheckpointInterface, StateCache};
use psr_cache::CacheItemPoolInterface;
use symfony_cache::{ArrayAdapter, CacheItem};
use symfony_cache_contracts::{
    CacheInterface, Callback, ItemInterface, METADATA_EXPIRY, METADATA_SAVE_FAILED,
};
use symfony_lock::store::InMemoryStore;
use symfony_lock::{Key, Lock, LockInterface, NoLock, PersistingStoreInterface};

use crate::support::{FlakyAdapter, date, date_in};

fn pool(cache: &ArrayAdapter) -> StateCache {
    StateCache::Pool(Arc::new(cache.clone()))
}

fn no_lock() -> Arc<dyn LockInterface> {
    Arc::new(NoLock)
}

fn lock(key: &Key, store: &Arc<InMemoryStore>, auto_release: bool) -> Arc<Lock> {
    let store: Arc<dyn PersistingStoreInterface> =
        Arc::clone(store) as Arc<dyn PersistingStoreInterface>;
    Arc::new(Lock::new(key.clone(), store, Some(300.0), auto_release))
}

fn shared(lock: &Arc<Lock>) -> Arc<dyn LockInterface> {
    Arc::clone(lock) as Arc<dyn LockInterface>
}

/// `$cache->get($key, static fn () => $state, \INF)`.
fn prime(cache: &dyn CacheInterface<Item = symfony_cache::CacheItem>, key: &str, state: &[Value]) {
    let mut callback = |_: &mut _, _: &mut bool| Ok(Value::Array(PhpArray::list(state.to_vec())));
    cache
        .get(
            key.as_bytes(),
            &mut callback,
            Some(f64::INFINITY),
            &mut PhpArray::new(),
        )
        .unwrap();
}

/// `$cache->get($key, static fn () => [])`.
fn cached(cache: &ArrayAdapter, key: &str) -> PhpArray {
    let mut callback = |_: &mut _, _: &mut bool| Ok(Value::Array(PhpArray::new()));
    let value = cache
        .get(key.as_bytes(), &mut callback, None, &mut PhpArray::new())
        .unwrap();
    value.as_array().cloned().unwrap()
}

fn d(date: &DateTimeImmutable) -> Value {
    Value::new_object(date.clone())
}

fn date_of(state: &PhpArray, index: i64) -> DateTimeImmutable {
    state
        .get(&ArrayKey::Int(index))
        .and_then(Value::as_object)
        .and_then(|o| o.downcast_ref::<DateTimeImmutable>())
        .cloned()
        .unwrap()
}

/// `assertEquals([$time, $index, $from, $time, $from], $state)`.
fn assert_state(state: &PhpArray, time: &DateTimeImmutable, index: i64, from: &DateTimeImmutable) {
    assert_eq!(state.len(), 5);
    assert_eq!(&date_of(state, 0), time);
    assert_eq!(state.get(&ArrayKey::Int(1)), Some(&Value::Int(index)));
    assert_eq!(&date_of(state, 2), from);
    assert_eq!(&date_of(state, 3), time);
    assert_eq!(&date_of(state, 4), from);
}

fn base() -> DateTimeImmutable {
    date("2020-02-20 20:20:20Z")
}

fn m(date: &DateTimeImmutable, modifier: &str) -> DateTimeImmutable {
    date.modify(modifier).unwrap()
}

#[test]
fn testWithoutLockAndWithoutState() {
    let now = base();
    let later = m(&now, "1 hour");
    let checkpoint = Checkpoint::new("dummy", None, None);

    assert!(checkpoint.acquire(&now).unwrap());
    assert_eq!(now, checkpoint.time());
    assert_eq!(-1, checkpoint.index());

    checkpoint.save(&later, 7).unwrap();

    assert_eq!(later, checkpoint.time());
    assert_eq!(7, checkpoint.index());

    checkpoint.release(&later, None).unwrap();
}

#[test]
fn testWithStateInitStateOnFirstAcquiring() {
    let cache = ArrayAdapter::new();
    let checkpoint = Checkpoint::new("cache", Some(no_lock()), Some(pool(&cache)));
    let now = base();

    assert!(checkpoint.acquire(&now).unwrap());
    assert_eq!(now, checkpoint.time());
    assert_eq!(-1, checkpoint.index());
    assert_state(&cached(&cache, "cache"), &now, -1, &now);
}

#[test]
fn testWithStateLoadStateOnAcquiring() {
    let cache = ArrayAdapter::new();
    let checkpoint = Checkpoint::new("cache", Some(no_lock()), Some(pool(&cache)));
    let now = base();

    prime(&cache, "cache", &[d(&now), Value::Int(0)]);

    let started_at = m(&now, "1 min");
    assert!(checkpoint.acquire(&started_at).unwrap());
    assert_eq!(now, checkpoint.time());
    assert_eq!(0, checkpoint.index());
    let state = cached(&cache, "cache");
    assert_eq!(state.len(), 5);
    assert_eq!(date_of(&state, 0), now);
    assert_eq!(date_of(&state, 2), started_at);
    assert_eq!(date_of(&state, 3), now);
    assert_eq!(date_of(&state, 4), started_at);
}

#[test]
fn testWithLockInitStateOnFirstAcquiring() {
    let lock = lock(&Key::new("lock"), &Arc::new(InMemoryStore::new()), true);
    let checkpoint = Checkpoint::new("dummy", Some(shared(&lock)), None);
    let now = base();

    assert!(checkpoint.acquire(&now).unwrap());
    assert_eq!(now, checkpoint.time());
    assert_eq!(now, checkpoint.from());
    assert_eq!(-1, checkpoint.index());
    assert!(lock.is_acquired().unwrap());
}

#[test]
fn testWithLockLoadStateOnAcquiring() {
    let lock = lock(&Key::new("lock"), &Arc::new(InMemoryStore::new()), true);
    let checkpoint = Checkpoint::new("dummy", Some(shared(&lock)), None);
    let now = base();

    checkpoint.save(&now, 0).unwrap();

    assert!(checkpoint.acquire(&m(&now, "1 min")).unwrap());
    assert_eq!(now, checkpoint.time());
    assert_eq!(now, checkpoint.from());
    assert_eq!(0, checkpoint.index());
    assert!(lock.is_acquired().unwrap());
}

#[test]
fn testWithLockCannotAcquireIfAlreadyAcquired() {
    let store = Arc::new(InMemoryStore::new());
    let concurrent_lock = lock(&Key::new("locked"), &store, false);
    concurrent_lock.acquire(false).unwrap();
    assert!(concurrent_lock.is_acquired().unwrap());

    let lock = lock(&Key::new("locked"), &store, false);
    let checkpoint = Checkpoint::new("locked", Some(shared(&lock)), None);
    assert!(!checkpoint.acquire(&DateTimeImmutable::now()).unwrap());
}

#[test]
fn testWithCacheSave() {
    let cache = ArrayAdapter::new();
    let checkpoint = Checkpoint::new("cache", Some(no_lock()), Some(pool(&cache)));
    let now = base();
    let started_at = m(&now, "-1 hour");
    checkpoint.acquire(&started_at).unwrap();
    checkpoint.save(&now, 3).unwrap();

    assert_eq!(now, checkpoint.time());
    assert_eq!(3, checkpoint.index());
    assert_eq!(started_at, checkpoint.from());
    assert_state(&cached(&cache, "cache"), &now, 3, &started_at);
}

#[test]
fn testWithLockSave() {
    let lock = lock(&Key::new("lock"), &Arc::new(InMemoryStore::new()), true);
    let checkpoint = Checkpoint::new("dummy", Some(shared(&lock)), None);
    let now = base();

    let start_time = m(&now, "-1 hour");
    checkpoint.acquire(&start_time).unwrap();
    checkpoint.save(&now, 3).unwrap();

    assert_eq!(now, checkpoint.time());
    assert_eq!(3, checkpoint.index());
    assert_eq!(start_time, checkpoint.from());
}

#[test]
fn testWithLockAndCacheSave() {
    let lock = lock(&Key::new("lock"), &Arc::new(InMemoryStore::new()), true);
    let cache = ArrayAdapter::new();
    let checkpoint = Checkpoint::new("dummy", Some(shared(&lock)), Some(pool(&cache)));
    let now = base();

    let start_time = m(&now, "-1 hour");
    checkpoint.acquire(&start_time).unwrap();
    checkpoint.save(&now, 3).unwrap();

    assert_eq!(now, checkpoint.time());
    assert_eq!(3, checkpoint.index());
    assert_state(&cached(&cache, "dummy"), &now, 3, &start_time);
}

#[test]
fn testWithCacheFullCycle() {
    let cache = ArrayAdapter::new();
    let checkpoint = Checkpoint::new("cache", Some(no_lock()), Some(pool(&cache)));
    let now = base();

    prime(&cache, "cache", &[d(&m(&now, "-1 min")), Value::Int(3)]);

    let acquired = checkpoint.acquire(&now).unwrap();
    let last_time = checkpoint.time();
    let last_index = checkpoint.index();
    checkpoint.save(&now, 0).unwrap();
    checkpoint.release(&now, None).unwrap();

    assert!(acquired);
    assert_eq!(m(&now, "-1 min"), last_time);
    assert_eq!(3, last_index);
    assert_eq!(now, checkpoint.time());
    assert_eq!(0, checkpoint.index());
    assert_state(&cached(&cache, "cache"), &now, 0, &now);
}

#[test]
fn testWithLockResetStateAfterLockedAcquiring() {
    let store = Arc::new(InMemoryStore::new());
    let concurrent_lock = lock(&Key::new("locked"), &store, false);
    concurrent_lock.acquire(false).unwrap();
    assert!(concurrent_lock.is_acquired().unwrap());

    let lock = lock(&Key::new("locked"), &store, false);
    let checkpoint = Checkpoint::new("locked", Some(shared(&lock)), None);
    let now = base();

    checkpoint.save(&m(&now, "-2 min"), 0).unwrap();
    checkpoint.acquire(&m(&now, "-1 min")).unwrap();

    concurrent_lock.release().unwrap();

    assert!(checkpoint.acquire(&now).unwrap());
    assert_eq!(now, checkpoint.time());
    assert_eq!(-1, checkpoint.index());
    assert!(lock.is_acquired().unwrap());
    assert!(!concurrent_lock.is_acquired().unwrap());
}

#[test]
fn testWithLockResetStateAfterLockedAcquiringCache() {
    let store = Arc::new(InMemoryStore::new());
    let concurrent_lock = lock(&Key::new("locked"), &store, false);
    concurrent_lock.acquire(false).unwrap();
    assert!(concurrent_lock.is_acquired().unwrap());

    let lock = lock(&Key::new("locked"), &store, false);
    let cache = ArrayAdapter::new();
    let checkpoint = Checkpoint::new("locked", Some(shared(&lock)), Some(pool(&cache)));
    let now = base();

    let saved_time = m(&now, "-2 min");
    let saved_index = 0;
    checkpoint.save(&saved_time, saved_index).unwrap();
    checkpoint.acquire(&m(&now, "-1 min")).unwrap();

    let two = Checkpoint::new("locked", Some(shared(&lock)), Some(pool(&cache)));

    concurrent_lock.release().unwrap();

    assert!(two.acquire(&now).unwrap());
    assert_eq!(saved_time, two.time());
    assert_eq!(saved_index, two.index());
    assert!(lock.is_acquired().unwrap());
    assert!(!concurrent_lock.is_acquired().unwrap());
}

#[test]
fn testWithCacheThrowsWhenStateCannotBeSaved() {
    let cache = FlakyAdapter::default();
    cache.set_failure(Some("readonly"));
    let checkpoint = Checkpoint::new(
        "cache",
        Some(no_lock()),
        Some(StateCache::Pool(Arc::new(cache))),
    );

    let error = checkpoint.acquire(&base()).unwrap_err();
    assert_eq!(error.class(), &Class::Runtime);
    assert!(
        error
            .message()
            .contains("Failed to save the \"cache\" scheduler checkpoint")
    );
}

/// A cache that is only a `CacheInterface`, and that cannot save.
struct UnsavableCache;

impl CacheInterface for UnsavableCache {
    type Item = CacheItem;

    fn get(
        &self,
        key: &[u8],
        callback: &mut Callback<'_, CacheItem>,
        _beta: Option<f64>,
        metadata: &mut PhpArray,
    ) -> Result<Value, psr_cache::Throwable> {
        let mut save = true;
        metadata.insert(METADATA_SAVE_FAILED, Value::Bool(true));
        callback(&mut ArrayAdapter::new().get_item(key)?, &mut save)
    }

    fn delete(&self, _key: &[u8]) -> Result<bool, psr_cache::Throwable> {
        Ok(true)
    }
}

#[test]
fn testWithCacheInterfaceThrowsWhenStateCannotBeSaved() {
    let checkpoint = Checkpoint::new(
        "cache",
        Some(no_lock()),
        Some(StateCache::Cache(Arc::new(UnsavableCache))),
    );

    let error = checkpoint
        .acquire(&date("2020-02-20 20:20:20Z"))
        .unwrap_err();
    assert_eq!(error.class(), &Class::Runtime);
    assert!(
        error
            .message()
            .contains("Failed to save the \"cache\" scheduler checkpoint")
    );
}

#[test]
fn testWithCacheKeepStateWhenCacheIsCleared() {
    let cache = ArrayAdapter::new();
    let checkpoint = Checkpoint::new("cache", Some(no_lock()), Some(pool(&cache)));
    let now = base();

    let start_time = m(&now, "-1 hour");
    checkpoint.acquire(&start_time).unwrap();
    let saved_time = m(&now, "-1 min");
    checkpoint.save(&saved_time, 3).unwrap();
    CacheItemPoolInterface::clear(&cache);

    assert!(checkpoint.acquire(&now).unwrap());
    assert_eq!(saved_time, checkpoint.time());
    assert_eq!(3, checkpoint.index());
    assert_eq!(start_time, checkpoint.from());
    assert_state(&cached(&cache, "cache"), &saved_time, 3, &start_time);
}

#[test]
fn testWithLockAndCacheResetStateWhenCacheIsClearedAfterLockedAcquiring() {
    let store = Arc::new(InMemoryStore::new());
    let concurrent_lock = lock(&Key::new("locked"), &store, false);
    concurrent_lock.acquire(false).unwrap();

    let lock = lock(&Key::new("locked"), &store, false);
    let cache = ArrayAdapter::new();
    let checkpoint = Checkpoint::new("locked", Some(shared(&lock)), Some(pool(&cache)));
    let now = base();

    checkpoint.save(&m(&now, "-2 min"), 0).unwrap();
    assert!(!checkpoint.acquire(&m(&now, "-1 min")).unwrap());

    concurrent_lock.release().unwrap();
    CacheItemPoolInterface::clear(&cache);

    assert!(checkpoint.acquire(&now).unwrap());
    assert_eq!(now, checkpoint.time());
    assert_eq!(-1, checkpoint.index());

    let saved_time = m(&now, "+1 min");
    checkpoint.save(&saved_time, 0).unwrap();
    CacheItemPoolInterface::clear(&cache);

    assert!(checkpoint.acquire(&m(&now, "+2 min")).unwrap());
    assert_eq!(saved_time, checkpoint.time());
    assert_eq!(0, checkpoint.index());
}

#[test]
fn testWithLockKeepLock() {
    let lock = lock(&Key::new("lock"), &Arc::new(InMemoryStore::new()), true);
    let checkpoint = Checkpoint::new("dummy", Some(shared(&lock)), None);
    let now = base();

    checkpoint.acquire(&m(&now, "-1 min")).unwrap();
    checkpoint.release(&now, Some(&m(&now, "1 min"))).unwrap();

    assert!(lock.is_acquired().unwrap());
}

#[test]
fn testWithLockReleaseLock() {
    let lock = lock(&Key::new("lock"), &Arc::new(InMemoryStore::new()), true);
    let checkpoint = Checkpoint::new("dummy", Some(shared(&lock)), None);
    let now = base();

    checkpoint.acquire(&m(&now, "-1 min")).unwrap();
    checkpoint.release(&now, None).unwrap();

    assert!(!lock.is_acquired().unwrap());
}

/// `$this->createMock(LockInterface::class)`: `acquire()` gives true,
/// `getRemainingLifetime()` the given value; `refresh()` and `release()`
/// calls are recorded.
#[derive(Default)]
struct MockLock {
    remaining: f64,
    refreshed: Mutex<Vec<Option<f64>>>,
    released: AtomicBool,
}

impl MockLock {
    fn new(remaining: f64) -> Arc<Self> {
        Arc::new(Self {
            remaining,
            ..Self::default()
        })
    }
}

impl LockInterface for MockLock {
    fn acquire(&self, _: bool) -> symfony_lock::exception::Result<bool> {
        Ok(true)
    }

    fn refresh(&self, ttl: Option<f64>) -> symfony_lock::exception::Result<()> {
        self.refreshed.lock().unwrap().push(ttl);
        Ok(())
    }

    fn is_acquired(&self) -> symfony_lock::exception::Result<bool> {
        Ok(false)
    }

    fn release(&self) -> symfony_lock::exception::Result<()> {
        self.released.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn is_expired(&self) -> bool {
        false
    }

    fn get_remaining_lifetime(&self) -> Option<f64> {
        Some(self.remaining)
    }
}

fn mocked(lock: &Arc<MockLock>) -> Arc<dyn LockInterface> {
    Arc::clone(lock) as Arc<dyn LockInterface>
}

#[test]
fn testWithLockRefreshLock() {
    let lock = MockLock::new(120.0);
    let checkpoint = Checkpoint::new("dummy", Some(mocked(&lock)), None);
    let now = base();

    checkpoint.acquire(&m(&now, "-10 sec")).unwrap();
    checkpoint.release(&now, Some(&m(&now, "60 sec"))).unwrap();

    assert_eq!(*lock.refreshed.lock().unwrap(), vec![Some(120.0 + 60.0)]);
    assert!(!lock.released.load(Ordering::SeqCst));
}

#[test]
fn testWithLockNoRefreshWhenLockExpired() {
    let lock = MockLock::new(-190.0);
    let checkpoint = Checkpoint::new("dummy", Some(mocked(&lock)), None);
    let now = base();

    checkpoint.acquire(&m(&now, "-10 min")).unwrap();
    checkpoint.release(&now, Some(&m(&now, "60 sec"))).unwrap();

    assert!(lock.refreshed.lock().unwrap().is_empty());
    assert!(!lock.released.load(Ordering::SeqCst));
}

#[test]
fn testWithLockNoRefreshWhenLockExpiredBeforeADistantRun() {
    let lock = MockLock::new(-1.0);
    let checkpoint = Checkpoint::new("dummy", Some(mocked(&lock)), None);
    let now = base();

    checkpoint.acquire(&m(&now, "-10 min")).unwrap();
    checkpoint.release(&now, Some(&m(&now, "1 hour"))).unwrap();

    assert!(lock.refreshed.lock().unwrap().is_empty());
    assert!(!lock.released.load(Ordering::SeqCst));
}

#[test]
fn testWithLockNoRefreshWhenComputedTtlIsBelowOneSecond() {
    let lock = MockLock::new(0.4);
    let checkpoint = Checkpoint::new("dummy", Some(mocked(&lock)), None);
    let now = base();

    checkpoint.acquire(&m(&now, "-10 sec")).unwrap();
    checkpoint.release(&now, Some(&m(&now, "500 ms"))).unwrap();

    assert!(lock.refreshed.lock().unwrap().is_empty());
    assert!(!lock.released.load(Ordering::SeqCst));
}

#[test]
fn testWithLockFullCycle() {
    let lock = lock(&Key::new("lock"), &Arc::new(InMemoryStore::new()), true);
    let checkpoint = Checkpoint::new("dummy", Some(shared(&lock)), None);
    let now = base();

    checkpoint.save(&m(&now, "-1 min"), 3).unwrap();

    let acquired = checkpoint.acquire(&now).unwrap();
    let last_time = checkpoint.time();
    let last_index = checkpoint.index();
    checkpoint.save(&now, 0).unwrap();
    checkpoint.release(&now, None).unwrap();

    assert!(acquired);
    assert_eq!(m(&now, "-1 min"), last_time);
    assert_eq!(3, last_index);
    assert_eq!(now, checkpoint.time());
    assert_eq!(0, checkpoint.index());
    assert!(!lock.is_acquired().unwrap());
}

#[test]
#[expect(
    clippy::cast_precision_loss,
    reason = "PHP compares the int and float expiry"
)]
fn testCheckpointOverridesPoolDefaultLifetime() {
    let cache = ArrayAdapter::with_options(1, true, 0.0, 0, None).unwrap();
    let checkpoint = Checkpoint::new("cache", Some(no_lock()), Some(pool(&cache)));
    let now = base();

    checkpoint.acquire(&now).unwrap();
    checkpoint.save(&now, 5).unwrap();

    let metadata = ItemInterface::get_metadata(&cache.get_item(b"cache").unwrap());
    let expiry = match metadata.get(&ArrayKey::from(METADATA_EXPIRY)) {
        Some(Value::Float(f)) => *f,
        Some(Value::Int(i)) => *i as f64,
        other => panic!("no expiry: {other:?}"),
    };
    let time = DateTimeImmutable::now().get_timestamp();
    assert!(expiry > (time + 365 * 86400) as f64);
}

#[test]
fn testWithCacheKeepTimesThatHappenTwiceWhenClocksGoBack() {
    // 01:30 EST in New York and 02:30 CEST in Paris: these wall-clock
    // times happen twice on those days
    for (timezone, utc_time) in [
        ("America/New_York", "2026-11-01 06:30:00"),
        ("Europe/Paris", "2026-10-25 00:30:00"),
    ] {
        let time = date_in(utc_time, "UTC")
            .set_timezone(&php2rs_compatibility_tools::date::DateTimeZone::new(timezone).unwrap());
        let cache = ArrayAdapter::new();
        Checkpoint::new("cache", Some(no_lock()), Some(pool(&cache)))
            .acquire(&time)
            .unwrap();

        let checkpoint = Checkpoint::new("cache", Some(no_lock()), Some(pool(&cache)));
        assert!(checkpoint.acquire(&time).unwrap());
        assert_eq!(
            time.format("Y-m-d H:i:s T e"),
            checkpoint.time().format("Y-m-d H:i:s T e")
        );
        assert_eq!(
            time.format("Y-m-d H:i:s T e"),
            checkpoint.from().format("Y-m-d H:i:s T e")
        );
    }
}

#[test]
fn testWithCacheStateIsCompatibleWithOlderVersions() {
    let cache = ArrayAdapter::new();
    let time = date_in("2026-06-01 09:30:00", "America/New_York");
    let from = date_in("2026-05-01 10:00:00", "Europe/Paris");
    prime(&cache, "cache", &[d(&time), Value::Int(3), d(&from)]);

    let checkpoint = Checkpoint::new("cache", Some(no_lock()), Some(pool(&cache)));
    assert!(checkpoint.acquire(&date("2026-06-01 13:31:00Z")).unwrap());
    assert_eq!(
        "2026-06-01 09:30:00 America/New_York",
        checkpoint.time().format("Y-m-d H:i:s e")
    );
    assert_eq!(3, checkpoint.index());
    assert_eq!(
        "2026-05-01 10:00:00 Europe/Paris",
        checkpoint.from().format("Y-m-d H:i:s e")
    );

    // older versions read only the first three elements
    checkpoint
        .save(&date_in("2026-06-01 10:30:00", "America/New_York"), 0)
        .unwrap();
    let state = cached(&cache, "cache");
    let (saved_time, saved_index, saved_from) = (
        date_of(&state, 0),
        state.get(&ArrayKey::Int(1)).cloned(),
        date_of(&state, 2),
    );
    assert_eq!(
        "2026-06-01 10:30:00 America/New_York",
        saved_time.format("Y-m-d H:i:s e")
    );
    assert_eq!(Some(Value::Int(0)), saved_index);
    assert_eq!(
        "2026-05-01 10:00:00 Europe/Paris",
        saved_from.format("Y-m-d H:i:s e")
    );
}
