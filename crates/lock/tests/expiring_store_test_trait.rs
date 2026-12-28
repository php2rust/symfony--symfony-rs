//! `ExpiringStoreTestTrait`: the expiration tests of a store whose locks
//! expire.
//!
//! Upstream: symfony/lock Tests/Store/ExpiringStoreTestTrait.php

use php2rs_rustfony_lock::persisting_store_interface::PersistingStoreInterface;
use php2rs_rustfony_lock::{Key, php};

const METHOD: &str = "Symfony\\Component\\Lock\\Tests\\Store\\ExpiringStoreTestTrait::";

/// `testExpiration`: the store deletes the key when it expires.
/// `clock_delay` is `getClockDelay()`, in microseconds.
pub fn expiration(store: &dyn PersistingStoreInterface, clock_delay: i32) {
    let key = Key::new(format!("{METHOD}testExpiration"));

    store.save(&key).unwrap();
    store
        .put_off_expiration(&key, 2.0 * f64::from(clock_delay) / 1_000_000.0)
        .unwrap();
    assert!(store.exists(&key).unwrap());

    php::usleep(3 * i64::from(clock_delay));
    assert!(!store.exists(&key).unwrap());
}

/// `testAbortAfterExpiration`: a TTL that has passed throws
/// `LockExpiredException`.
pub fn abort_after_expiration(store: &dyn PersistingStoreInterface) {
    let key = Key::new(format!("{METHOD}testAbortAfterExpiration"));

    store.save(&key).unwrap();
    let e = store
        .put_off_expiration(&key, 1.0 / 1_000_000.0)
        .expect_err("LockExpiredException");
    assert!(
        e.is_a("Symfony\\Component\\Lock\\Exception\\LockExpiredException"),
        "{e:?}"
    );
}

/// `testRefreshLock`: the refresh can push the limits to the expiration.
pub fn refresh_lock(store: &dyn PersistingStoreInterface, clock_delay: i32) {
    let key = Key::new(format!("{METHOD}testRefreshLock"));

    store.save(&key).unwrap();
    store
        .put_off_expiration(&key, 2.0 * f64::from(clock_delay) / 1_000_000.0)
        .unwrap();
    assert!(store.exists(&key).unwrap());

    php::usleep(3 * i64::from(clock_delay));
    assert!(!store.exists(&key).unwrap());
}

/// `testSetExpiration`.
pub fn set_expiration(store: &dyn PersistingStoreInterface) {
    let key = Key::new(format!("{METHOD}testSetExpiration"));

    store.save(&key).unwrap();
    store.put_off_expiration(&key, 10.0).unwrap();
    let remaining = key.get_remaining_lifetime().unwrap();
    assert!(remaining >= 0.0, "{remaining}");
    assert!(remaining <= 10.0, "{remaining}");

    store.delete(&key).unwrap();
}

/// `testExpiredLockCleaned`, for the test class `class`
/// (`static::class`).
pub fn expired_lock_cleaned(store: &dyn PersistingStoreInterface, class: &str) {
    let key1 = Key::new(format!("{class}{METHOD}testExpiredLockCleaned"));
    let key2 = Key::new(format!("{class}{METHOD}testExpiredLockCleaned"));

    key1.reduce_lifetime(0.0);

    assert!(key1.is_expired());
    let e = store
        .save(&key1)
        .expect_err("The store shouldn't have save an expired key");
    assert!(
        e.is_a("Symfony\\Component\\Lock\\Exception\\LockExpiredException"),
        "{e:?}"
    );

    assert!(!store.exists(&key1).unwrap());

    store.save(&key2).unwrap();
    assert!(store.exists(&key2).unwrap());

    store.delete(&key2).unwrap();
}

/// `testPutOffExpirationOnFreshKeyThrows`, for the test class `class`
/// (`static::class`).
pub fn put_off_expiration_on_fresh_key_throws(store: &dyn PersistingStoreInterface, class: &str) {
    let key = Key::new(format!(
        "{class}{METHOD}testPutOffExpirationOnFreshKeyThrows"
    ));

    let e = store
        .put_off_expiration(&key, 10.0)
        .expect_err("The store should not extend a lock that the key does not own.");
    assert!(e.is_conflicted(), "{e:?}");

    let state = key.serialize_data().unwrap();
    assert_eq!(
        Some(&php2rs_compatibility_tools::value::Value::Array(
            php2rs_compatibility_tools::value::PhpArray::new()
        )),
        state.get(&php2rs_compatibility_tools::value::Key::from("state"))
    );
}
