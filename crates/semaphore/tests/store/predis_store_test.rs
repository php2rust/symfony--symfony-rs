//! Upstream: symfony/semaphore Tests/Store/PredisStoreTest.php

use rstest::{fixture, rstest};
use symfony_cache::redis_trait::RedisConnection;

use crate::store::abstract_redis_store_test_case::{self as redis, Case};
use crate::store::abstract_store_test_case as base;

/// `setUpBeforeClass()` and `getRedisConnection()`: a connected `\\Predis\\Client` of `REDIS_HOST`, or `None`
/// (skipped) without a server.
#[fixture]
fn connection() -> Option<Case> {
    redis::redis_available().then(|| Case::new(|| RedisConnection::Predis(redis::predis(None))))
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

/// All commands of the store get the option `prefix`.
#[test]
fn finds_its_keys_with_a_prefix() {
    if redis::redis_available() {
        let case = Case::new(|| RedisConnection::Predis(redis::predis_with_prefix("prefix_")));
        base::save_exist_and_delete(&case.store());
    }
}
