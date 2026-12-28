//! Upstream: symfony/semaphore Tests/Store/LockStoreTest.php

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_rustfony_semaphore::store::LockStore;
use php2rs_rustfony_semaphore::{
    Key, PersistingStoreInterface as _, Semaphore, SemaphoreInterface as _,
};
use rstest::{fixture, rstest};
use symfony_lock::exception::{Exception as LockException, ExceptionClass as LockClass};
use symfony_lock::store::{FlockStore, InMemoryStore};
use symfony_lock::{
    Key as LockKey, LockFactory, LockInterface as _,
    PersistingStoreInterface as LockPersistingStoreInterface,
};

use crate::store::abstract_store_test_case as base;
use crate::support::method;

/// `__METHOD__` of a test of this class.
fn this(name: &str) -> String {
    method("Store\\LockStoreTest", name)
}

/// `getStore()`: a `LockStore` over a `FlockStore`.
#[fixture]
fn store() -> LockStore {
    LockStore::new(LockFactory::new(Arc::new(FlockStore::new(None).unwrap())))
}

/// `new LockStore(new LockFactory(new InMemoryStore()))`, shared.
fn in_memory() -> Arc<LockStore> {
    Arc::new(LockStore::new(LockFactory::new(Arc::new(
        InMemoryStore::new(),
    ))))
}

fn lock_store(inner: Arc<dyn LockPersistingStoreInterface>) -> Arc<LockStore> {
    Arc::new(LockStore::new(LockFactory::new(inner)))
}

#[rstest]
fn testSaveExistAndDelete(store: LockStore) {
    base::save_exist_and_delete(&store);
}

#[rstest]
fn testSaveWithDifferentResources(store: LockStore) {
    base::save_with_different_resources(&store);
}

#[rstest]
fn testSaveWithDifferentKeysOnSameResource(store: LockStore) {
    base::save_with_different_keys_on_same_resource(&store);
}

#[rstest]
fn testSaveWithLimitAt2(store: LockStore) {
    base::save_with_limit_at_2(&store);
}

#[rstest]
fn testSaveWithWeightAndLimitAt3(store: LockStore) {
    base::save_with_weight_and_limit_at_3(&store);
}

#[rstest]
fn testPutOffExpiration(store: LockStore) {
    base::put_off_expiration(&store);
}

#[rstest]
fn testSaveAndPutOffExpirationWithFractionalTtl(store: LockStore) {
    base::save_and_put_off_expiration_with_fractional_ttl(&store);
}

#[rstest]
fn testPutOffExpirationWhenSaveHasNotBeenCalled(store: LockStore) {
    base::put_off_expiration_when_save_has_not_been_called(&store);
}

#[rstest]
fn testSaveTwice(store: LockStore) {
    base::save_twice(&store);
}

#[test]
fn testExistsReflectsBackendStateAfterSlotLost() {
    let store = in_memory();

    let key = Key::new(this("testExistsReflectsBackendStateAfterSlotLost"), 4, 2).unwrap();
    store.save(&key, 10.0).unwrap();
    assert!(store.exists(&key).unwrap());

    let inner_locks = LockStore::existing_locks(&key);
    inner_locks[0].release().unwrap();

    assert!(!store.exists(&key).unwrap());
}

#[rstest]
#[case::two_slots_destructor_check(2, false)]
#[case::two_slots_earlier_check(2, true)]
#[case::three_slots_destructor_check(3, false)]
#[case::three_slots_earlier_check(3, true)]
fn testDestructionReleasesIncompleteAcquisitions(
    #[case] slots: i64,
    #[case] check_acquisition: bool,
) {
    let store = in_memory();
    let resource = this("testDestructionReleasesIncompleteAcquisitions");
    let key = Key::new(&resource, slots, slots).unwrap();
    let semaphore = Semaphore::with_defaults(key.clone(), store.clone());
    assert!(semaphore.acquire().unwrap());

    LockStore::existing_locks(&key)[0].release().unwrap();

    if check_acquisition {
        assert!(!semaphore.is_acquired().unwrap());
    }

    drop(semaphore);

    let replacement = Semaphore::with_defaults(Key::new(&resource, slots, slots).unwrap(), store);
    assert!(replacement.acquire().unwrap());
}

/// An `InMemoryStore` that keeps the keys it saved.
#[derive(Debug, Default)]
struct RecordingInMemoryStore {
    inner: InMemoryStore,
    keys: Mutex<Vec<LockKey>>,
}

impl LockPersistingStoreInterface for RecordingInMemoryStore {
    fn save(&self, key: &LockKey) -> symfony_lock::exception::Result<()> {
        self.inner.save(key)?;
        self.keys.lock().unwrap().push(key.clone());
        Ok(())
    }

    fn delete(&self, key: &LockKey) -> symfony_lock::exception::Result<()> {
        self.inner.delete(key)
    }

    fn exists(&self, key: &LockKey) -> symfony_lock::exception::Result<bool> {
        self.inner.exists(key)
    }

    fn put_off_expiration(&self, key: &LockKey, ttl: f64) -> symfony_lock::exception::Result<()> {
        self.inner.put_off_expiration(key, ttl)
    }
}

#[test]
fn testExistsReleasesLocallyExpiredSlots() {
    let inner_store = Arc::new(RecordingInMemoryStore::default());
    let store = lock_store(inner_store.clone());
    let resource = this("testExistsReleasesLocallyExpiredSlots");
    let key = Key::new(&resource, 2, 2).unwrap();
    store.save(&key, 10.0).unwrap();

    for lock_key in inner_store.keys.lock().unwrap().iter() {
        lock_key.reduce_lifetime(-1.0);
    }

    assert!(!store.exists(&key).unwrap());

    let replacement = Semaphore::with_defaults(Key::new(&resource, 2, 2).unwrap(), store);
    assert!(replacement.acquire().unwrap());
}

#[test]
fn testExistsPreservesSlotsOwnedByAnotherKey() {
    let store = in_memory();
    let resource = this("testExistsPreservesSlotsOwnedByAnotherKey");
    let key = Key::new(&resource, 2, 2).unwrap();
    store.save(&key, 10.0).unwrap();
    LockStore::existing_locks(&key)[0].release().unwrap();

    let other = Semaphore::with_defaults(Key::with_limit(&resource, 2).unwrap(), store.clone());
    assert!(other.acquire().unwrap());
    assert!(!store.exists(&key).unwrap());
    assert!(other.is_acquired().unwrap());

    let replacement = Semaphore::with_defaults(Key::with_limit(&resource, 2).unwrap(), store);
    assert!(replacement.acquire().unwrap());
}

#[test]
fn testSaveReacquiresSlotsLostOnTheBackend() {
    let store = in_memory();

    let key = Key::new(this("testSaveReacquiresSlotsLostOnTheBackend"), 2, 2).unwrap();
    store.save(&key, 10.0).unwrap();

    LockStore::existing_locks(&key)[0].release().unwrap();

    store.save(&key, 10.0).unwrap();

    assert!(store.exists(&key).unwrap());
}

#[test]
fn testSaveFailsWhenALostSlotWasTakenByAnotherKey() {
    let store = in_memory();
    let resource = this("testSaveFailsWhenALostSlotWasTakenByAnotherKey");

    let key1 = Key::with_limit(&resource, 1).unwrap();
    let key2 = Key::with_limit(&resource, 1).unwrap();

    store.save(&key1, 10.0).unwrap();
    LockStore::existing_locks(&key1)[0].release().unwrap();
    store.save(&key2, 10.0).unwrap();

    let e = store
        .save(&key1, 10.0)
        .expect_err("The store shouldn't save the key when its slot is held by another key");
    assert!(
        e.is_a("Symfony\\Component\\Semaphore\\Exception\\SemaphoreAcquiringException"),
        "{e:?}"
    );

    assert!(!store.exists(&key1).unwrap());
    assert!(store.exists(&key2).unwrap());
}

/// A store that keeps one key per resource, by identity.
#[derive(Debug, Default)]
struct IdentityStore {
    stored: Mutex<HashMap<String, LockKey>>,
    keys: Mutex<Vec<LockKey>>,
}

impl LockPersistingStoreInterface for IdentityStore {
    fn save(&self, key: &LockKey) -> symfony_lock::exception::Result<()> {
        let mut stored = self.stored.lock().unwrap();
        if stored
            .get(key.resource())
            .is_some_and(|other| !other.same(key))
        {
            return Err(LockException::conflicted());
        }
        stored.insert(key.resource().to_owned(), key.clone());
        self.keys.lock().unwrap().push(key.clone());
        Ok(())
    }

    fn delete(&self, key: &LockKey) -> symfony_lock::exception::Result<()> {
        let mut stored = self.stored.lock().unwrap();
        if stored
            .get(key.resource())
            .is_some_and(|other| other.same(key))
        {
            stored.remove(key.resource());
        }
        Ok(())
    }

    fn exists(&self, key: &LockKey) -> symfony_lock::exception::Result<bool> {
        Ok(self
            .stored
            .lock()
            .unwrap()
            .get(key.resource())
            .is_some_and(|other| other.same(key)))
    }

    fn put_off_expiration(&self, _key: &LockKey, _ttl: f64) -> symfony_lock::exception::Result<()> {
        Ok(())
    }
}

#[test]
fn testSaveReleasesTheSlotsThatExpiredLocally() {
    let inner_store = Arc::new(IdentityStore::default());
    let store = lock_store(inner_store.clone());

    let key = Key::with_limit(this("testSaveReleasesTheSlotsThatExpiredLocally"), 1).unwrap();
    store.save(&key, 10.0).unwrap();

    for lock_key in inner_store.keys.lock().unwrap().iter() {
        lock_key.reduce_lifetime(-1.0);
    }

    store.save(&key, 10.0).unwrap();

    assert!(store.exists(&key).unwrap());
    assert_eq!(1, inner_store.stored.lock().unwrap().len());
}

/// A store whose locks always exist and whose `putOffExpiration()`
/// reduces the key's lifetime.
#[derive(Debug, Default)]
struct AlwaysThereStore;

impl LockPersistingStoreInterface for AlwaysThereStore {
    fn save(&self, _key: &LockKey) -> symfony_lock::exception::Result<()> {
        Ok(())
    }

    fn delete(&self, _key: &LockKey) -> symfony_lock::exception::Result<()> {
        Ok(())
    }

    fn exists(&self, _key: &LockKey) -> symfony_lock::exception::Result<bool> {
        Ok(true)
    }

    fn put_off_expiration(&self, key: &LockKey, ttl: f64) -> symfony_lock::exception::Result<()> {
        key.reduce_lifetime(ttl);
        Ok(())
    }
}

#[test]
fn testSaveTwicePutsOffExpiration() {
    let store = lock_store(Arc::new(AlwaysThereStore));

    let key = Key::with_limit(this("testSaveTwicePutsOffExpiration"), 1).unwrap();
    store.save(&key, 10.0).unwrap();
    store.save(&key, 100.0).unwrap();

    let remaining = LockStore::existing_locks(&key)[0]
        .get_remaining_lifetime()
        .unwrap();
    assert!(remaining > 90.0, "{remaining}");
}

/// A store of resource names whose behaviour a test sets: `putOffExpiration()`
/// fails once, `delete()` throws after removing, `save()` fails at one call
/// or always conflicts.
#[derive(Debug, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the switches of upstream's anonymous store classes"
)]
struct ScriptedStore {
    stored: Mutex<HashMap<String, bool>>,
    refresh_calls: AtomicUsize,
    fail_once: AtomicBool,
    delete_calls: AtomicUsize,
    delete_throws: bool,
    save_calls: AtomicUsize,
    fail_at_call: Option<usize>,
    save_conflicts: bool,
}

impl ScriptedStore {
    fn stored(&self) -> usize {
        self.stored.lock().unwrap().len()
    }
}

impl LockPersistingStoreInterface for ScriptedStore {
    fn save(&self, key: &LockKey) -> symfony_lock::exception::Result<()> {
        if self.save_conflicts {
            return Err(LockException::new(
                LockClass::LockConflicted,
                "slot already held",
            ));
        }
        let call = self.save_calls.fetch_add(1, Ordering::SeqCst) + 1;
        if Some(call) == self.fail_at_call {
            return Err(LockException::runtime("forced save failure"));
        }
        self.stored
            .lock()
            .unwrap()
            .insert(key.resource().to_owned(), true);
        Ok(())
    }

    fn delete(&self, key: &LockKey) -> symfony_lock::exception::Result<()> {
        self.delete_calls.fetch_add(1, Ordering::SeqCst);
        self.stored.lock().unwrap().remove(key.resource());
        if self.delete_throws {
            return Err(LockException::new(
                LockClass::LockReleasing,
                "forced release failure",
            ));
        }
        Ok(())
    }

    fn exists(&self, key: &LockKey) -> symfony_lock::exception::Result<bool> {
        Ok(self.stored.lock().unwrap().contains_key(key.resource()))
    }

    fn put_off_expiration(&self, _key: &LockKey, _ttl: f64) -> symfony_lock::exception::Result<()> {
        self.refresh_calls.fetch_add(1, Ordering::SeqCst);
        if self.fail_once.swap(false, Ordering::SeqCst) {
            return Err(LockException::new(
                LockClass::LockConflicted,
                "forced failure",
            ));
        }
        Ok(())
    }
}

#[test]
fn testPutOffExpirationReleasesRemainingLocksOnRefreshError() {
    let inner_store = Arc::new(ScriptedStore::default());
    let store = lock_store(inner_store.clone());

    let key = Key::new(
        this("testPutOffExpirationReleasesRemainingLocksOnRefreshError"),
        4,
        2,
    )
    .unwrap();
    store.save(&key, 10.0).unwrap();
    assert_eq!(2, inner_store.stored());

    inner_store.fail_once.store(true, Ordering::SeqCst);

    let e = store
        .put_off_expiration(&key, 10.0)
        .expect_err("Expected SemaphoreExpiredException");
    assert!(
        e.is_a("Symfony\\Component\\Semaphore\\Exception\\SemaphoreExpiredException"),
        "{e:?}"
    );

    assert_eq!(0, inner_store.stored());
    assert!(!key.has_state(php2rs_rustfony_semaphore::store::lock_store::CLASS));
}

#[test]
fn testDeleteAggregatesLockReleasingExceptions() {
    let inner_store = Arc::new(ScriptedStore {
        delete_throws: true,
        ..ScriptedStore::default()
    });
    let store = lock_store(inner_store.clone());

    let key = Key::new(this("testDeleteAggregatesLockReleasingExceptions"), 4, 2).unwrap();
    store.save(&key, 10.0).unwrap();

    let e = store
        .delete(&key)
        .expect_err("Expected SemaphoreReleasingException");
    assert!(
        e.is_a("Symfony\\Component\\Semaphore\\Exception\\SemaphoreReleasingException"),
        "{e:?}"
    );

    assert_eq!(
        2,
        inner_store.delete_calls.load(Ordering::SeqCst),
        "delete() must continue past the first failing release"
    );
    assert!(!key.has_state(php2rs_rustfony_semaphore::store::lock_store::CLASS));
}

#[test]
fn testSaveCapturesAcquireExceptionAndRollsBack() {
    let inner_store = Arc::new(ScriptedStore {
        fail_at_call: Some(2),
        ..ScriptedStore::default()
    });
    let store = lock_store(inner_store.clone());

    let key = Key::new(this("testSaveCapturesAcquireExceptionAndRollsBack"), 4, 3).unwrap();

    let e = store
        .save(&key, 10.0)
        .expect_err("Expected LockAcquiringException captured by createLocks()");
    assert!(
        e.is_a("Symfony\\Component\\Lock\\Exception\\LockAcquiringException"),
        "{e:?}"
    );
    assert!(e.message().contains("Failed to acquire"), "{e:?}");

    assert_eq!(
        0,
        inner_store.stored(),
        "partial slots must be rolled back on failure"
    );
    assert!(!key.has_state(php2rs_rustfony_semaphore::store::lock_store::CLASS));
}

#[test]
fn testSaveRollsBackWhenNotEnoughSlotsAvailable() {
    let inner_store = Arc::new(ScriptedStore {
        save_conflicts: true,
        ..ScriptedStore::default()
    });
    let store = lock_store(inner_store.clone());

    let key = Key::new(this("testSaveRollsBackWhenNotEnoughSlotsAvailable"), 4, 2).unwrap();

    let e = store
        .save(&key, 10.0)
        .expect_err("Expected SemaphoreAcquiringException");
    assert!(
        e.is_a("Symfony\\Component\\Semaphore\\Exception\\SemaphoreAcquiringException"),
        "{e:?}"
    );

    assert_eq!(0, inner_store.stored());
    assert!(!key.has_state(php2rs_rustfony_semaphore::store::lock_store::CLASS));
}
