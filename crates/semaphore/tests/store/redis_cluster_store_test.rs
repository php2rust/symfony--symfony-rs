//! Upstream: symfony/semaphore Tests/Store/RedisClusterStoreTest.php

use std::sync::Arc;

use rstest::{fixture, rstest};
use symfony_cache::php_redis_cluster::RedisCluster;
use symfony_cache::redis_trait::RedisConnection;

use crate::store::abstract_redis_store_test_case::{self as redis, Case};
use crate::store::abstract_store_test_case as base;

/// `setUpBeforeClass()` and `getRedisConnection()`: `new \\RedisCluster(null, explode(' ', getenv('REDIS_CLUSTER_HOSTS')))`; skipped when `REDIS_CLUSTER_HOSTS` is not set, or `None`
/// (skipped) without a server.
#[fixture]
fn connection() -> Option<Case> {
    redis::cluster_hosts().map(|_| {
        Case::new(|| {
            let hosts = redis::cluster_hosts().unwrap();
            RedisConnection::Cluster(Arc::new(
                RedisCluster::connect(&hosts, 0.0, 0.0, None).unwrap(),
            ))
        })
    })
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

#[rstest]
fn testExpiredPermitDoesNotExistBeforeCleanup(#[from(connection)] case: Option<Case>) {
    let Some(case) = case else {
        return;
    };
    redis::expired_permit_does_not_exist_before_cleanup(&case);
}
