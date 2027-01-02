//! Upstream: symfony/lock Tests/Store/CombinedStoreTest.php
//!
//! The tests upstream inherits from `AbstractStoreTestCase`,
//! `ExpiringStoreTestTrait` and `SharedLockStoreTestTrait` run on a
//! `RedisStore` over a Predis client of `REDIS_HOST`, one at a time with
//! the other Redis tests; they skip without a server there.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use php2rs_rustfony_lock::exception::{ExceptionClass, Result};
use php2rs_rustfony_lock::persisting_store_interface::{
    PersistingStoreInterface, SharedLockStoreInterface,
};
use php2rs_rustfony_lock::store::CombinedStore;
use php2rs_rustfony_lock::store::combined_store::Strategy;
use php2rs_rustfony_lock::strategy::{ConsensusStrategy, UnanimousStrategy};
use php2rs_rustfony_lock::{Exception, Key};
use rstest::rstest;

use crate::abstract_redis_store_test_case::{self as redis, CLOCK_DELAY};
use crate::support::{Kind, MockStore, MockStrategy, method};
use crate::{
    abstract_store_test_case as base, expiring_store_test_trait as expiring,
    shared_lock_store_test_trait as shared,
};

/// `static::class`.
const CLASS: &str = "Symfony\\Component\\Lock\\Tests\\Store\\CombinedStoreTest";

/// `getStore()`: a `CombinedStore` of one `RedisStore` over `new
/// \\Predis\\Client(..., ['exceptions' => false])`, with the unanimous
/// strategy.
fn get_store() -> CombinedStore {
    let redis = symfony_cache::redis_trait::RedisConnection::Predis(redis::predis(Some(false)));
    let store = php2rs_rustfony_lock::store::RedisStore::with_connection(redis).unwrap();
    CombinedStore::new(vec![Arc::new(store)], Arc::new(UnanimousStrategy)).unwrap()
}

/// The availability check of `getStore()`, then the tests one at a time.
fn setup() -> Option<MutexGuard<'static, ()>> {
    redis::redis_available().then(redis::guard)
}

fn key(test: &str) -> Key {
    Key::new(method("Store\\CombinedStoreTest", test))
}

/// `createCombinedStore($store1, $store2, $strategy)`.
fn create_combined_store(
    store1: &Arc<MockStore>,
    store2: &Arc<MockStore>,
    strategy: &Arc<MockStrategy>,
) -> CombinedStore {
    CombinedStore::new(
        vec![store1.shared(), store2.shared()],
        Arc::clone(strategy) as Strategy,
    )
    .unwrap()
}

fn blocking() -> MockStore {
    MockStore::new(Kind::Blocking)
}

fn assert_with_key(store: &MockStore, method: &str, key: &Key) {
    for call in store.calls(method) {
        assert!(call.key.same(key), "{call:?}");
    }
}

#[test]
fn testEmptyStoreListCannotSatisfyUnanimousStrategy() {
    let e = CombinedStore::new(Vec::new(), Arc::new(UnanimousStrategy)).unwrap_err();

    assert!(
        e.is_a("Symfony\\Component\\Lock\\Exception\\InvalidArgumentException"),
        "{e:?}"
    );
    assert_eq!("At least one store must be specified.", e.message());
}

/// `$store->save($key)` or `$store->saveRead($key)`.
fn save_with(store: &CombinedStore, method: &str, key: &Key) -> Result<()> {
    if method == "save" {
        store.save(key)
    } else {
        store.save_read(key)
    }
}

/// `new LockAcquiringException('Store unavailable')`.
fn store_unavailable() -> Exception {
    Exception::new(ExceptionClass::LockAcquiring, "Store unavailable")
}

#[rstest]
#[case::save("save")]
#[case::save_read("saveRead")]
fn testStoreOutageIsNotReportedAsContention(#[case] method: &'static str) {
    let key = key("testStoreOutageIsNotReportedAsContention");
    let first = Arc::new(MockStore::new(Kind::Shared));
    let failure = store_unavailable();
    let offline = Arc::new(MockStore::new(Kind::Shared).throws(method, failure.clone()));

    let store = CombinedStore::new(
        vec![first.shared(), offline.shared()],
        Arc::new(UnanimousStrategy),
    )
    .unwrap();
    let e = save_with(&store, method, &key).unwrap_err();

    assert!(e.same(&failure), "{e:?}");
    assert_eq!(1, first.count("delete"));
    assert_with_key(&first, "delete", &key);
}

#[rstest]
#[case::save("save")]
#[case::save_read("saveRead")]
fn testContentionIsReportedWhenAnotherStoreIsOffline(#[case] method: &'static str) {
    let offline = Arc::new(MockStore::new(Kind::Shared).throws(method, store_unavailable()));
    let locked = Arc::new(MockStore::new(Kind::Shared).throws(method, Exception::conflicted()));

    let store = CombinedStore::new(
        vec![offline.shared(), locked.shared(), locked.shared()],
        Arc::new(ConsensusStrategy),
    )
    .unwrap();
    let e = save_with(
        &store,
        method,
        &key("testContentionIsReportedWhenAnotherStoreIsOffline"),
    )
    .unwrap_err();

    assert!(e.is_conflicted(), "{e:?}");
}

#[test]
fn testSaveThrowsExceptionOnFailure() {
    let key = key("testSaveThrowsExceptionOnFailure");
    let store1 = Arc::new(blocking().throws("save", Exception::conflicted()));
    let store2 = Arc::new(blocking().throws("save", Exception::conflicted()));
    let strategy = Arc::new(MockStrategy::new(true, false));

    let e = create_combined_store(&store1, &store2, &strategy)
        .save(&key)
        .unwrap_err();
    assert!(e.is_conflicted(), "{e:?}");
    assert_eq!(1, store1.count("save"));
    assert_eq!(1, store2.count("save"));
    assert_with_key(&store1, "save", &key);
    assert_with_key(&store2, "save", &key);
}

#[test]
fn testSaveCleanupOnFailure() {
    let key = key("testSaveCleanupOnFailure");
    let store1 = Arc::new(blocking().throws("save", Exception::conflicted()));
    let store2 = Arc::new(blocking().throws("save", Exception::conflicted()));
    let strategy = Arc::new(MockStrategy::new(true, false));

    // The exception is not what this test asserts.
    let _ = create_combined_store(&store1, &store2, &strategy).save(&key);

    assert_eq!(1, store1.count("save"));
    assert_eq!(1, store2.count("save"));
    assert_eq!(1, store1.count("delete"));
    assert_eq!(1, store2.count("delete"));
}

#[test]
fn testSaveAbortWhenStrategyCantBeMet() {
    let key = key("testSaveAbortWhenStrategyCantBeMet");
    let store1 = Arc::new(blocking().throws("save", Exception::conflicted()));
    let store2 = Arc::new(blocking());
    let strategy = Arc::new(MockStrategy::new(false, false));

    // The exception is not what this test asserts.
    let _ = create_combined_store(&store1, &store2, &strategy).save(&key);

    assert_eq!(1, store1.count("save"));
    assert_eq!(0, store2.count("save"));
    assert_eq!(1, strategy.calls("canBeMet").len());
}

/// `random_int(1, 10)`.
fn ttl() -> f64 {
    #[expect(clippy::cast_precision_loss, reason = "a small integer")]
    let ttl = php2rs_rustfony_lock::php::random_int(1, 10) as f64;
    ttl
}

/// `->with($key, $this->lessThanOrEqual($ttl))`.
fn assert_put_off_with(store: &MockStore, key: &Key, ttl: f64) {
    for call in store.calls("putOffExpiration") {
        assert!(call.key.same(key), "{call:?}");
        assert!(call.ttl <= ttl, "{call:?}");
    }
}

#[test]
fn testputOffExpirationThrowsExceptionOnFailure() {
    let key = key("testputOffExpirationThrowsExceptionOnFailure");
    let ttl = ttl();
    let store1 = Arc::new(blocking().throws("putOffExpiration", Exception::conflicted()));
    let store2 = Arc::new(blocking().throws("putOffExpiration", Exception::conflicted()));
    let strategy = Arc::new(MockStrategy::new(true, false));

    let e = create_combined_store(&store1, &store2, &strategy)
        .put_off_expiration(&key, ttl)
        .unwrap_err();
    assert!(e.is_conflicted(), "{e:?}");
    assert_eq!(1, store1.count("putOffExpiration"));
    assert_eq!(1, store2.count("putOffExpiration"));
    assert_put_off_with(&store1, &key, ttl);
    assert_put_off_with(&store2, &key, ttl);
}

#[test]
fn testputOffExpirationCleanupOnFailure() {
    let key = key("testputOffExpirationCleanupOnFailure");
    let ttl = ttl();
    let store1 = Arc::new(blocking().throws("putOffExpiration", Exception::conflicted()));
    let store2 = Arc::new(blocking().throws("putOffExpiration", Exception::conflicted()));
    let strategy = Arc::new(MockStrategy::new(true, false));

    // The exception is not what this test asserts.
    let _ = create_combined_store(&store1, &store2, &strategy).put_off_expiration(&key, ttl);

    assert_eq!(1, store1.count("putOffExpiration"));
    assert_eq!(1, store2.count("putOffExpiration"));
    assert_put_off_with(&store1, &key, ttl);
    assert_put_off_with(&store2, &key, ttl);
    assert_eq!(1, store1.count("delete"));
    assert_eq!(1, store2.count("delete"));
}

#[test]
fn testputOffExpirationAbortWhenStrategyCantBeMet() {
    let key = key("testputOffExpirationAbortWhenStrategyCantBeMet");
    let ttl = ttl();
    let store1 = Arc::new(blocking().throws("putOffExpiration", Exception::conflicted()));
    let store2 = Arc::new(blocking());
    let strategy = Arc::new(MockStrategy::new(false, false));

    // The exception is not what this test asserts.
    let _ = create_combined_store(&store1, &store2, &strategy).put_off_expiration(&key, ttl);

    assert_eq!(1, store1.count("putOffExpiration"));
    assert_put_off_with(&store1, &key, ttl);
    assert_eq!(0, store2.count("putOffExpiration"));
    assert_eq!(1, strategy.calls("canBeMet").len());
}

#[test]
fn testPutOffExpirationIgnoreNonExpiringStorage() {
    let store1 = Arc::new(MockStore::new(Kind::Persisting));
    let store2 = Arc::new(MockStore::new(Kind::Persisting));
    let strategy = Arc::new(MockStrategy::new(true, true));
    let store = CombinedStore::new(
        vec![store1.shared(), store2.shared()],
        Arc::clone(&strategy) as Strategy,
    )
    .unwrap();

    let key = key("testPutOffExpirationIgnoreNonExpiringStorage");
    let ttl = ttl();

    store.put_off_expiration(&key, ttl).unwrap();
    assert_eq!(vec![(2, 2)], strategy.calls("isMet"));
}

#[test]
fn testPutOffExpirationDoesNotPassATtlBelowOneSecond() {
    let ttls = Arc::new(Mutex::new(Vec::new()));
    let store = |sleep: Duration| {
        let ttls = Arc::clone(&ttls);
        Arc::new(
            MockStore::new(Kind::Persisting).on("putOffExpiration", move |_, ttl| {
                ttls.lock().unwrap().push(ttl);
                std::thread::sleep(sleep);
                Ok(true)
            }),
        )
    };
    let store1 = store(Duration::from_millis(1));
    let store2 = store(Duration::ZERO);
    let store = CombinedStore::new(
        vec![store1.shared(), store2.shared()],
        Arc::new(UnanimousStrategy),
    )
    .unwrap();

    store
        .put_off_expiration(
            &key("testPutOffExpirationDoesNotPassATtlBelowOneSecond"),
            1.0,
        )
        .unwrap();

    assert_eq!(vec![1.0, 1.0], *ttls.lock().unwrap());
    assert_eq!(1, store1.count("putOffExpiration"));
    assert_eq!(1, store2.count("putOffExpiration"));
}

#[test]
fn testExistsDontAskToEveryBody() {
    let key = key("testExistsDontAskToEveryBody");
    let store1 = Arc::new(blocking().returns("exists", &[false]));
    let store2 = Arc::new(blocking());
    let strategy = Arc::new(MockStrategy::new(true, true));

    assert!(
        create_combined_store(&store1, &store2, &strategy)
            .exists(&key)
            .unwrap()
    );
    assert_eq!(1, store1.count("exists"));
    assert_with_key(&store1, "exists", &key);
    assert_eq!(0, store2.count("exists"));
    assert_eq!(1, strategy.calls("isMet").len());
}

#[test]
fn testExistsAbortWhenStrategyCantBeMet() {
    let key = key("testExistsAbortWhenStrategyCantBeMet");
    let store1 = Arc::new(blocking().returns("exists", &[false]));
    let store2 = Arc::new(blocking());
    let strategy = Arc::new(MockStrategy::new(false, false));

    assert!(
        !create_combined_store(&store1, &store2, &strategy)
            .exists(&key)
            .unwrap()
    );
    assert_eq!(1, store1.count("exists"));
    assert_eq!(0, store2.count("exists"));
    assert_eq!(1, strategy.calls("canBeMet").len());
    assert_eq!(1, strategy.calls("isMet").len());
}

#[test]
fn testDeleteDontStopOnFailure() {
    let key = key("testDeleteDontStopOnFailure");
    let store1 = Arc::new(blocking().throws(
        "delete",
        Exception::new(php2rs_rustfony_lock::ExceptionClass::exception(), ""),
    ));
    let store2 = Arc::new(blocking());
    let strategy = Arc::new(MockStrategy::new(false, false));

    create_combined_store(&store1, &store2, &strategy)
        .delete(&key)
        .unwrap();
    assert_eq!(1, store1.count("delete"));
    assert_eq!(1, store2.count("delete"));
    assert_with_key(&store1, "delete", &key);
    assert_with_key(&store2, "delete", &key);
}

#[test]
fn testExistsDontStopOnFailure() {
    let key = key("testExistsDontStopOnFailure");
    let strategy = Arc::new(MockStrategy::new(true, false));
    let store1 = Arc::new(blocking().throws(
        "exists",
        Exception::new(php2rs_rustfony_lock::ExceptionClass::exception(), ""),
    ));
    let store2 = Arc::new(blocking().returns("exists", &[false]));

    assert!(
        !create_combined_store(&store1, &store2, &strategy)
            .exists(&key)
            .unwrap()
    );
    assert_eq!(1, store1.count("exists"));
    assert_eq!(1, store2.count("exists"));
    assert_with_key(&store2, "exists", &key);
}

#[test]
fn testSaveReadWithCompatibleStore() {
    let key = key("testSaveReadWithCompatibleStore");
    let good_store = Arc::new(MockStore::new(Kind::Shared));

    let store = CombinedStore::new(vec![good_store.shared()], Arc::new(UnanimousStrategy)).unwrap();
    store.save_read(&key).unwrap();

    assert_eq!(1, good_store.count("saveRead"));
    assert_with_key(&good_store, "saveRead", &key);
}

#[test]
fn testSave() {
    let Some(_guard) = setup() else {
        return;
    };
    base::save(&get_store(), CLASS);
}

#[test]
fn testSaveWithDifferentResources() {
    let Some(_guard) = setup() else {
        return;
    };
    base::save_with_different_resources(&get_store(), CLASS);
}

#[test]
fn testSaveWithDifferentKeysOnSameResources() {
    let Some(_guard) = setup() else {
        return;
    };
    base::save_with_different_keys_on_same_resources(&get_store(), CLASS);
}

#[test]
fn testAnotherKeyCannotRefreshTheLock() {
    let Some(_guard) = setup() else {
        return;
    };
    base::another_key_cannot_refresh_the_lock(&get_store(), CLASS);
}

#[test]
fn testSaveTwice() {
    let Some(_guard) = setup() else {
        return;
    };
    base::save_twice(&get_store(), CLASS);
}

#[test]
fn testDeleteIsolated() {
    let Some(_guard) = setup() else {
        return;
    };
    base::delete_isolated(&get_store(), CLASS);
}

#[test]
fn testExpiration() {
    let Some(_guard) = setup() else {
        return;
    };
    expiring::expiration(&get_store(), CLOCK_DELAY);
}

#[test]
fn testAbortAfterExpiration() {
    let Some(_guard) = setup() else {
        return;
    };
    expiring::abort_after_expiration(&get_store());
}

#[test]
fn testRefreshLock() {
    let Some(_guard) = setup() else {
        return;
    };
    expiring::refresh_lock(&get_store(), CLOCK_DELAY);
}

#[test]
fn testSetExpiration() {
    let Some(_guard) = setup() else {
        return;
    };
    expiring::set_expiration(&get_store());
}

#[test]
fn testExpiredLockCleaned() {
    let Some(_guard) = setup() else {
        return;
    };
    expiring::expired_lock_cleaned(&get_store(), CLASS);
}

#[test]
fn testSharedLockReadFirst() {
    let Some(_guard) = setup() else {
        return;
    };
    shared::shared_lock_read_first(&get_store(), CLASS);
}

#[test]
fn testSharedLockWriteFirst() {
    let Some(_guard) = setup() else {
        return;
    };
    shared::shared_lock_write_first(&get_store(), CLASS);
}

#[test]
fn testSharedLockReleaseReadLockFirstWriteSecondReadThird() {
    let Some(_guard) = setup() else {
        return;
    };
    shared::shared_lock_release_read_lock_first_write_second_read_third(&get_store(), CLASS);
}

#[test]
fn testSharedLockPromote() {
    let Some(_guard) = setup() else {
        return;
    };
    shared::shared_lock_promote(&get_store(), CLASS);
}

#[test]
fn testSharedLockPromoteAllowed() {
    let Some(_guard) = setup() else {
        return;
    };
    shared::shared_lock_promote_allowed(&get_store(), CLASS);
}

#[test]
fn testSharedLockDemote() {
    let Some(_guard) = setup() else {
        return;
    };
    shared::shared_lock_demote(&get_store(), CLASS);
}

#[test]
fn testPutOffExpirationOnFreshKeyThrows() {
    let Some(_guard) = setup() else {
        return;
    };
    expiring::put_off_expiration_on_fresh_key_throws(&get_store(), CLASS);
}
