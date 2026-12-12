//! Upstream: symfony/lock Tests/Store/CombinedStoreTest.php
//!
//! The tests upstream inherits from `AbstractStoreTestCase`,
//! `ExpiringStoreTestTrait` and `SharedLockStoreTestTrait` combine a
//! Redis server (`REDIS_HOST`) and are not ported: there is no `RedisStore`.

use std::sync::Arc;

use symfony_lock::persisting_store_interface::{
    PersistingStoreInterface, SharedLockStoreInterface,
};
use symfony_lock::store::CombinedStore;
use symfony_lock::store::combined_store::Strategy;
use symfony_lock::strategy::UnanimousStrategy;
use symfony_lock::{Exception, Key};

use crate::support::{Kind, MockStore, MockStrategy, method};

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
    let ttl = symfony_lock::php::random_int(1, 10) as f64;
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
    );

    let key = key("testPutOffExpirationIgnoreNonExpiringStorage");
    let ttl = ttl();

    store.put_off_expiration(&key, ttl).unwrap();
    assert_eq!(vec![(2, 2)], strategy.calls("isMet"));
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
        Exception::new(symfony_lock::ExceptionClass::exception(), ""),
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
        Exception::new(symfony_lock::ExceptionClass::exception(), ""),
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

    let store = CombinedStore::new(vec![good_store.shared()], Arc::new(UnanimousStrategy));
    store.save_read(&key).unwrap();

    assert_eq!(1, good_store.count("saveRead"));
    assert_with_key(&good_store, "saveRead", &key);
}
