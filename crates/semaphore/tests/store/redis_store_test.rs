//! Upstream: symfony/semaphore Tests/Store/RedisStoreTest.php

use std::sync::Arc;

use php2rs_rustfony_semaphore::store::redis_store::RedisStore;
use php2rs_rustfony_semaphore::{Key, PersistingStoreInterface as _};
use rstest::{fixture, rstest};
use symfony_cache::redis_trait::{RedisConnection, create_connection};

use crate::store::abstract_redis_store_test_case::{self as redis, Case};
use crate::store::abstract_store_test_case as base;

/// `setUpBeforeClass()` and `getRedisConnection()`: a `\\Redis` of `REDIS_HOST`, or `None`
/// (skipped) without a server.
#[fixture]
fn connection() -> Option<Case> {
    redis::redis_available()
        .then(|| Case::new(|| RedisConnection::Redis(Arc::new(redis::phpredis().unwrap()))))
}

#[rstest]
fn testSaveExistAndDelete(#[from(connection)] case: Option<Case>) {
    let Some(case) = case else {
        return;
    };
    base::save_exist_and_delete(&case.store());
}

#[rstest]
fn testSaveWithDifferentResources(#[from(connection)] case: Option<Case>) {
    let Some(case) = case else {
        return;
    };
    base::save_with_different_resources(&case.store());
}

#[rstest]
fn testSaveWithDifferentKeysOnSameResource(#[from(connection)] case: Option<Case>) {
    let Some(case) = case else {
        return;
    };
    base::save_with_different_keys_on_same_resource(&case.store());
}

#[rstest]
fn testSaveWithLimitAt2(#[from(connection)] case: Option<Case>) {
    let Some(case) = case else {
        return;
    };
    base::save_with_limit_at_2(&case.store());
}

#[rstest]
fn testSaveWithWeightAndLimitAt3(#[from(connection)] case: Option<Case>) {
    let Some(case) = case else {
        return;
    };
    base::save_with_weight_and_limit_at_3(&case.store());
}

#[rstest]
fn testPutOffExpiration(#[from(connection)] case: Option<Case>) {
    let Some(case) = case else {
        return;
    };
    base::put_off_expiration(&case.store());
}

#[rstest]
fn testSaveAndPutOffExpirationWithFractionalTtl(#[from(connection)] case: Option<Case>) {
    let Some(case) = case else {
        return;
    };
    base::save_and_put_off_expiration_with_fractional_ttl(&case.store());
}

#[rstest]
fn testPutOffExpirationWhenSaveHasNotBeenCalled(#[from(connection)] case: Option<Case>) {
    let Some(case) = case else {
        return;
    };
    base::put_off_expiration_when_save_has_not_been_called(&case.store());
}

#[rstest]
fn testSaveTwice(#[from(connection)] case: Option<Case>) {
    let Some(case) = case else {
        return;
    };
    base::save_twice(&case.store());
}

#[rstest]
fn testSaveTwicePutsOffExpiration(#[from(connection)] case: Option<Case>) {
    let Some(case) = case else {
        return;
    };
    redis::save_twice_puts_off_expiration(&case);
}

#[rstest]
fn testExpirationIsNotTruncatedToTheSecond(#[from(connection)] case: Option<Case>) {
    let Some(case) = case else {
        return;
    };
    redis::expiration_is_not_truncated_to_the_second(&case);
}

/// `StoreFactory::createStore()` gives a store of this connection; the test
/// makes it here, because upstream reads the private `$redis` of the store.
#[test]
fn testCloseResetsALazyConnection() {
    if !redis::redis_available() {
        return;
    }
    let mut options = php2rs_compatibility_tools::value::PhpArray::new();
    options.insert("lazy", php2rs_compatibility_tools::value::Value::Bool(true));
    let dsn = format!("redis://{}", redis::redis_host());
    let connection = create_connection(&dsn, &options).unwrap();
    let RedisConnection::Redis(redis) = &connection else {
        panic!("a RedisProxy is expected, got {connection:?}");
    };
    let redis = Arc::clone(redis);
    let store = RedisStore::new(connection);
    let key = Key::new("testCloseResetsALazyConnection", 1, 1).unwrap();

    store.save(&key, 10.0).unwrap();
    assert!(redis.is_lazy_object_initialized());

    store.close();
    assert!(!redis.is_lazy_object_initialized());

    assert!(store.exists(&key).unwrap());
    store.delete(&key).unwrap();
}

#[test]
fn testCloseKeepsAnEagerConnection() {
    let Some(redis) = redis::phpredis().map(Arc::new) else {
        return;
    };
    let store = RedisStore::new(RedisConnection::Redis(Arc::clone(&redis)));

    store.close();

    assert!(redis.is_connected());
}

#[rstest]
fn testStoreWorksWhenTheScriptCommandIsNotAvailable(#[from(connection)] case: Option<Case>) {
    let Some(case) = case else {
        return;
    };
    redis::store_works_when_the_script_command_is_not_available(&case);
}

#[rstest]
fn testExpiredPermitDoesNotExistBeforeCleanup(#[from(connection)] case: Option<Case>) {
    let Some(case) = case else {
        return;
    };
    redis::expired_permit_does_not_exist_before_cleanup(&case);
}
