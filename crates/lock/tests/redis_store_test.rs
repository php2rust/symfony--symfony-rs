//! Upstream: symfony/lock Tests/Store/RedisStoreTest.php

use std::sync::{Arc, MutexGuard};

use php2rs_rustfony_lock::Key;
use php2rs_rustfony_lock::persisting_store_interface::PersistingStoreInterface as _;
use php2rs_rustfony_lock::store::RedisStore;
use symfony_cache::redis_trait::RedisConnection;

use crate::abstract_redis_store_test_case::{self as redis, CLOCK_DELAY, Case};
use crate::{
    abstract_store_test_case as base, expiring_store_test_trait as expiring,
    fresh_key_test_trait as fresh, shared_lock_store_test_trait as shared,
};

const CLASS: &str = "Symfony\\Component\\Lock\\Tests\\Store\\RedisStoreTest";

const CASE: Case = Case {
    class: CLASS,
    connection,
};

/// `getRedisConnection()`: a `\\Redis` of `REDIS_HOST`.
fn connection() -> RedisConnection {
    RedisConnection::Redis(Arc::new(redis::phpredis().unwrap()))
}

/// `setUpBeforeClass()`, then the tests one at a time.
fn setup() -> Option<MutexGuard<'static, ()>> {
    redis::redis_available().then(redis::guard)
}

#[test]
fn testSave() {
    let Some(_guard) = setup() else {
        return;
    };
    base::save(&CASE.store(), CLASS);
}

#[test]
fn testSaveWithDifferentResources() {
    let Some(_guard) = setup() else {
        return;
    };
    base::save_with_different_resources(&CASE.store(), CLASS);
}

#[test]
fn testSaveWithDifferentKeysOnSameResources() {
    let Some(_guard) = setup() else {
        return;
    };
    base::save_with_different_keys_on_same_resources(&CASE.store(), CLASS);
}

#[test]
fn testSaveTwice() {
    let Some(_guard) = setup() else {
        return;
    };
    base::save_twice(&CASE.store(), CLASS);
}

#[test]
fn testDeleteIsolated() {
    let Some(_guard) = setup() else {
        return;
    };
    base::delete_isolated(&CASE.store(), CLASS);
}

#[test]
fn testExpiration() {
    let Some(_guard) = setup() else {
        return;
    };
    expiring::expiration(&CASE.store(), CLOCK_DELAY);
}

#[test]
fn testAbortAfterExpiration() {
    let Some(_guard) = setup() else {
        return;
    };
    expiring::abort_after_expiration(&CASE.store());
}

#[test]
fn testRefreshLock() {
    let Some(_guard) = setup() else {
        return;
    };
    expiring::refresh_lock(&CASE.store(), CLOCK_DELAY);
}

#[test]
fn testSetExpiration() {
    let Some(_guard) = setup() else {
        return;
    };
    expiring::set_expiration(&CASE.store());
}

#[test]
fn testExpiredLockCleaned() {
    let Some(_guard) = setup() else {
        return;
    };
    expiring::expired_lock_cleaned(&CASE.store(), CLASS);
}

#[test]
fn testBackwardCompatibility() {
    let Some(_guard) = setup() else {
        return;
    };
    redis::backward_compatibility(&CASE);
}

#[test]
fn testSaveReportsErrorReplies() {
    let Some(_guard) = setup() else {
        return;
    };
    redis::reports_error_replies(&CASE, "testSaveReportsErrorReplies", false);
}

#[test]
fn testExistsReportsErrorReplies() {
    let Some(_guard) = setup() else {
        return;
    };
    redis::reports_error_replies(&CASE, "testExistsReportsErrorReplies", true);
}

#[test]
fn testWriteMemberIsNotOwnedByTheKeyThatNamesIt() {
    let Some(_guard) = setup() else {
        return;
    };
    redis::write_member_is_not_owned_by_the_key_that_names_it(&CASE);
}

#[test]
fn testWriteMemberDoesNotGrantASecondWriteLock() {
    let Some(_guard) = setup() else {
        return;
    };
    redis::write_member_does_not_grant_a_second_write_lock(&CASE);
}

#[test]
fn testWriteMemberCannotBeDeletedByAnotherKey() {
    let Some(_guard) = setup() else {
        return;
    };
    redis::write_member_cannot_be_deleted_by_another_key(&CASE);
}

#[test]
fn testSharedLockReadFirst() {
    let Some(_guard) = setup() else {
        return;
    };
    shared::shared_lock_read_first(&CASE.store(), CLASS);
}

#[test]
fn testSharedLockWriteFirst() {
    let Some(_guard) = setup() else {
        return;
    };
    shared::shared_lock_write_first(&CASE.store(), CLASS);
}

#[test]
fn testSharedLockReleaseReadLockFirstWriteSecondReadThird() {
    let Some(_guard) = setup() else {
        return;
    };
    shared::shared_lock_release_read_lock_first_write_second_read_third(&CASE.store(), CLASS);
}

#[test]
fn testSharedLockPromote() {
    let Some(_guard) = setup() else {
        return;
    };
    shared::shared_lock_promote(&CASE.store(), CLASS);
}

#[test]
fn testSharedLockPromoteAllowed() {
    let Some(_guard) = setup() else {
        return;
    };
    shared::shared_lock_promote_allowed(&CASE.store(), CLASS);
}

#[test]
fn testSharedLockDemote() {
    let Some(_guard) = setup() else {
        return;
    };
    shared::shared_lock_demote(&CASE.store(), CLASS);
}

#[test]
fn testInvalidTtl() {
    let Some(_guard) = setup() else {
        return;
    };
    let e = RedisStore::new(connection(), -1.0).unwrap_err();
    assert!(
        e.is_a("Symfony\\Component\\Lock\\Exception\\InvalidTtlException"),
        "{e:?}"
    );
}

#[test]
fn testExistsOnFreshKeyDoesNotCreateState() {
    let Some(_guard) = setup() else {
        return;
    };
    fresh::exists_on_fresh_key_does_not_create_state(&CASE.store());
}

#[test]
fn testDeleteOnFreshKeyDoesNotCreateState() {
    let Some(_guard) = setup() else {
        return;
    };
    fresh::delete_on_fresh_key_does_not_create_state(&CASE.store());
}

#[test]
fn testPutOffExpirationOnFreshKeyThrows() {
    let Some(_guard) = setup() else {
        return;
    };
    expiring::put_off_expiration_on_fresh_key_throws(&CASE.store(), CLASS);
}

/// `StoreFactory::createStore('redis://'.getenv('REDIS_HOST'))` makes its
/// store on this lazy connection.
#[test]
fn testCloseResetsALazyConnection() {
    let Some(_guard) = setup() else {
        return;
    };
    let mut options = php2rs_compatibility_tools::value::PhpArray::new();
    options.insert("lazy", php2rs_compatibility_tools::value::Value::Bool(true));
    let dsn = format!("redis://{}", std::env::var("REDIS_HOST").unwrap());
    let connection = symfony_cache::redis_trait::create_connection(&dsn, &options).unwrap();
    let RedisConnection::Redis(redis) = connection.clone() else {
        panic!("a lazy \\Redis")
    };
    let store = RedisStore::with_connection(connection).unwrap();
    let key = Key::new(format!("{CLASS}::testCloseResetsALazyConnection"));
    store.save(&key).unwrap();
    assert!(redis.is_lazy_object_initialized());

    store.close();
    assert!(!redis.is_lazy_object_initialized());

    assert!(store.exists(&key).unwrap());
    store.delete(&key).unwrap();
}

#[test]
fn testCloseKeepsAnEagerConnection() {
    let Some(_guard) = setup() else {
        return;
    };
    let redis = Arc::new(redis::phpredis().unwrap());
    let store = RedisStore::with_connection(RedisConnection::Redis(Arc::clone(&redis))).unwrap();

    store.close();

    assert!(redis.is_connected());
}
