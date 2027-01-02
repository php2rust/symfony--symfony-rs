//! Upstream: symfony/lock Tests/Store/RedisClusterStoreTest.php
//!
//! The tests skip when `REDIS_CLUSTER_HOSTS` is not set, as upstream's
//! `setUpBeforeClass()` does.

use std::sync::{Arc, MutexGuard};

use symfony_cache::php_redis_cluster::RedisCluster;
use symfony_cache::redis_trait::RedisConnection;

use crate::abstract_redis_store_test_case::{self as redis, CLOCK_DELAY, Case};
use crate::{abstract_store_test_case as base, expiring_store_test_trait as expiring};

const CLASS: &str = "Symfony\\Component\\Lock\\Tests\\Store\\RedisClusterStoreTest";

const CASE: Case = Case {
    class: CLASS,
    connection,
};

/// `getenv('REDIS_CLUSTER_HOSTS')`.
fn hosts() -> Option<Vec<String>> {
    let hosts = std::env::var("REDIS_CLUSTER_HOSTS")
        .ok()
        .filter(|h| !h.is_empty());
    if hosts.is_none() {
        eprintln!("skipped: REDIS_CLUSTER_HOSTS env var is not defined.");
    }
    Some(hosts?.split(' ').map(str::to_owned).collect())
}

/// `getRedisConnection()`: `new \\RedisCluster(null, explode(' ',
/// getenv('REDIS_CLUSTER_HOSTS')))`.
fn connection() -> RedisConnection {
    let hosts = hosts().unwrap();
    RedisConnection::Cluster(Arc::new(
        RedisCluster::connect(&hosts, 0.0, 0.0, None).unwrap(),
    ))
}

/// `setUpBeforeClass()`, then the tests one at a time.
fn setup() -> Option<MutexGuard<'static, ()>> {
    hosts().is_some().then(redis::guard)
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
fn testAnotherKeyCannotRefreshTheLock() {
    let Some(_guard) = setup() else {
        return;
    };
    base::another_key_cannot_refresh_the_lock(&CASE.store(), CLASS);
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
fn testPutOffExpirationOnFreshKeyThrows() {
    let Some(_guard) = setup() else {
        return;
    };
    expiring::put_off_expiration_on_fresh_key_throws(&CASE.store(), CLASS);
}
