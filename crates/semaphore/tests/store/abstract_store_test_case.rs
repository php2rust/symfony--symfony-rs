//! `AbstractStoreTestCase`: the tests every store passes, as functions of
//! the store that the test classes call.
//!
//! Upstream: symfony/semaphore Tests/Store/AbstractStoreTestCase.php

use php2rs_rustfony_semaphore::{Key, PersistingStoreInterface};

const METHOD: &str = "Symfony\\Component\\Semaphore\\Tests\\Store\\AbstractStoreTestCase::";

/// `uniqid($prefix, true)`: unique per call.
pub fn uniqid(prefix: &str) -> String {
    use php2rs_rustfony_semaphore::php::random_int;
    format!(
        "{prefix}{:x}.{}",
        random_int(0, u64::MAX),
        random_int(0, 99_999_999)
    )
}

/// `new Key(uniqid(__METHOD__, true), $limit, $weight)`.
fn unique_key(test: &str, limit: i64, weight: i64) -> Key {
    Key::new(uniqid(&format!("{METHOD}{test}")), limit, weight).unwrap()
}

/// `catch (SemaphoreAcquiringException)` after a save that must fail.
fn assert_not_saved(store: &dyn PersistingStoreInterface, key: &Key, message: &str) {
    let e = store.save(key, 10.0).expect_err(message);
    assert!(
        e.is_a("Symfony\\Component\\Semaphore\\Exception\\SemaphoreAcquiringException"),
        "{e:?}"
    );
}

fn exists(store: &dyn PersistingStoreInterface, key: &Key) -> bool {
    store.exists(key).unwrap()
}

/// `testSaveExistAndDelete`.
pub fn save_exist_and_delete(store: &dyn PersistingStoreInterface) {
    let key = unique_key("testSaveExistAndDelete", 1, 1);

    assert!(!exists(store, &key));
    store.save(&key, 10.0).unwrap();
    assert!(exists(store, &key));
    store.delete(&key).unwrap();
    assert!(!exists(store, &key));
}

/// `testSaveWithDifferentResources`.
pub fn save_with_different_resources(store: &dyn PersistingStoreInterface) {
    let key1 = unique_key("testSaveWithDifferentResources", 1, 1);
    let key2 = unique_key("testSaveWithDifferentResources", 1, 1);

    store.save(&key1, 10.0).unwrap();
    assert!(exists(store, &key1));
    assert!(!exists(store, &key2));

    store.save(&key2, 10.0).unwrap();
    assert!(exists(store, &key1));
    assert!(exists(store, &key2));

    store.delete(&key1).unwrap();
    assert!(!exists(store, &key1));
    assert!(exists(store, &key2));

    store.delete(&key2).unwrap();
    assert!(!exists(store, &key1));
    assert!(!exists(store, &key2));
}

/// `testSaveWithDifferentKeysOnSameResource`.
pub fn save_with_different_keys_on_same_resource(store: &dyn PersistingStoreInterface) {
    let resource = uniqid(&format!("{METHOD}testSaveWithDifferentKeysOnSameResource"));
    let key1 = Key::new(&resource, 1, 1).unwrap();
    let key2 = Key::new(&resource, 1, 1).unwrap();

    store.save(&key1, 10.0).unwrap();
    assert!(exists(store, &key1));
    assert!(!exists(store, &key2));

    assert_not_saved(store, &key2, "The store shouldn't save the second key");

    // The failure of previous attempt should not impact the state of
    // current semaphores.
    assert!(exists(store, &key1));
    assert!(!exists(store, &key2));

    store.delete(&key1).unwrap();
    assert!(!exists(store, &key1));
    assert!(!exists(store, &key2));

    store.save(&key2, 10.0).unwrap();
    assert!(!exists(store, &key1));
    assert!(exists(store, &key2));

    store.delete(&key2).unwrap();
    assert!(!exists(store, &key1));
    assert!(!exists(store, &key2));
}

/// The body of `testSaveWithLimitAt2` and `testSaveWithWeightAndLimitAt3`:
/// three keys on one resource, two of which fit.
fn three_keys_two_fit(store: &dyn PersistingStoreInterface, test: &str, limit: i64, weight: i64) {
    let resource = uniqid(&format!("{METHOD}{test}"));
    let key1 = Key::new(&resource, limit, weight).unwrap();
    let key2 = Key::new(&resource, limit, weight).unwrap();
    let key3 = Key::new(&resource, limit, weight).unwrap();

    store.save(&key1, 10.0).unwrap();
    assert!(exists(store, &key1));
    assert!(!exists(store, &key2));
    assert!(!exists(store, &key3));

    store.save(&key2, 10.0).unwrap();
    assert!(exists(store, &key1));
    assert!(exists(store, &key2));
    assert!(!exists(store, &key3));

    assert_not_saved(store, &key3, "The store shouldn't save the third key");

    // The failure of previous attempt should not impact the state of
    // current semaphores.
    assert!(exists(store, &key1));
    assert!(exists(store, &key2));
    assert!(!exists(store, &key3));

    store.delete(&key1).unwrap();
    assert!(!exists(store, &key1));
    assert!(exists(store, &key2));
    assert!(!exists(store, &key3));

    store.save(&key3, 10.0).unwrap();
    assert!(!exists(store, &key1));
    assert!(exists(store, &key2));
    assert!(exists(store, &key3));

    store.delete(&key2).unwrap();
    store.delete(&key3).unwrap();
}

/// `testSaveWithLimitAt2`.
pub fn save_with_limit_at_2(store: &dyn PersistingStoreInterface) {
    three_keys_two_fit(store, "testSaveWithLimitAt2", 2, 1);
}

/// `testSaveWithWeightAndLimitAt3`.
pub fn save_with_weight_and_limit_at_3(store: &dyn PersistingStoreInterface) {
    three_keys_two_fit(store, "testSaveWithWeightAndLimitAt3", 4, 2);
}

/// `testPutOffExpiration`: it does not throw.
pub fn put_off_expiration(store: &dyn PersistingStoreInterface) {
    let key = unique_key("testPutOffExpiration", 4, 2);
    store.save(&key, 20.0).unwrap();

    store.put_off_expiration(&key, 20.0).unwrap();
}

/// `testSaveAndPutOffExpirationWithFractionalTtl`.
pub fn save_and_put_off_expiration_with_fractional_ttl(store: &dyn PersistingStoreInterface) {
    let key = unique_key("testSaveAndPutOffExpirationWithFractionalTtl", 1, 1);

    store.save(&key, 2.5).unwrap();
    assert!(exists(store, &key));

    store.put_off_expiration(&key, 3.5).unwrap();
    assert!(exists(store, &key));

    store.delete(&key).unwrap();
    assert!(!exists(store, &key));
}

/// `testPutOffExpirationWhenSaveHasNotBeenCalled`: the key has expired,
/// as it does not exist.
pub fn put_off_expiration_when_save_has_not_been_called(store: &dyn PersistingStoreInterface) {
    let key1 = Key::new(
        format!("{METHOD}testPutOffExpirationWhenSaveHasNotBeenCalled"),
        4,
        2,
    )
    .unwrap();

    let e = store
        .put_off_expiration(&key1, 20.0)
        .expect_err("SemaphoreExpiredException");
    assert!(
        e.is_a("Symfony\\Component\\Semaphore\\Exception\\SemaphoreExpiredException"),
        "{e:?}"
    );
}

/// `testSaveTwice`: it does not throw.
pub fn save_twice(store: &dyn PersistingStoreInterface) {
    let key = unique_key("testSaveTwice", 1, 1);

    store.save(&key, 10.0).unwrap();
    store.save(&key, 10.0).unwrap();

    store.delete(&key).unwrap();
}
