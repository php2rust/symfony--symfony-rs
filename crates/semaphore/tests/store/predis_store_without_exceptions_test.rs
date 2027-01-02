//! Upstream: symfony/semaphore Tests/Store/PredisStoreWithoutExceptionsTest.php
//!
//! `testSaveReportsErrorRepliesReturnedAsServerExceptions` is not ported:
//! it gives Predis a connection class whose `executeCommand()` returns a
//! `ServerException` object (Relay's connection), and the Predis port's
//! connections return error replies as `Response::Error` only.

use php2rs_rustfony_semaphore::{Key, PersistingStoreInterface as _};
use rstest::{fixture, rstest};
use symfony_cache::redis_trait::RedisConnection;

use crate::store::abstract_redis_store_test_case::{self as redis, Case};
use crate::store::abstract_store_test_case::{self as base, uniqid};

const METHOD: &str =
    "Symfony\\Component\\Semaphore\\Tests\\Store\\PredisStoreWithoutExceptionsTest::";

/// `setUpBeforeClass()` and `getRedisConnection()`: a connected `\\Predis\\Client` of `REDIS_HOST` with `['exceptions' => false]`, or `None`
/// (skipped) without a server.
#[fixture]
fn connection() -> Option<Case> {
    redis::redis_available()
        .then(|| Case::new(|| RedisConnection::Predis(redis::predis(Some(false)))))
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

/// `testSaveReportsErrorReplies` and `testExistsReportsErrorReplies`:
/// the `WRONGTYPE` error reply of a hash in one of the semaphore's keys
/// becomes a `SemaphoreStorageException`.
fn reports_error_replies(case: &Case, test: &str, suffix: &str, exists: bool) {
    let resource = uniqid(&format!("{METHOD}{test}"));
    let redis = (case.connection)();
    let name = format!("{{{resource}}}:{suffix}").into_bytes();
    redis::call(
        &redis,
        "HSET",
        vec![name.clone(), b"field".to_vec(), b"value".to_vec()],
    );

    let store = case.store();
    let key = Key::with_limit(&resource, 1).unwrap();
    let result = if exists {
        store.exists(&key).map(|_| ())
    } else {
        store.save(&key, 10.0)
    };
    redis::call(&redis, "DEL", vec![name]);
    let e = result.expect_err("SemaphoreStorageException");
    assert!(
        e.is_a("Symfony\\Component\\Semaphore\\Exception\\SemaphoreStorageException"),
        "{e:?}"
    );
    assert!(e.message().contains("WRONGTYPE"), "{e:?}");
}

#[rstest]
fn testSaveReportsErrorReplies(#[from(connection)] case: Option<Case>) {
    let Some(case) = case else {
        return;
    };
    reports_error_replies(&case, "testSaveReportsErrorReplies", "time", false);
}

#[rstest]
fn testExistsReportsErrorReplies(#[from(connection)] case: Option<Case>) {
    let Some(case) = case else {
        return;
    };
    reports_error_replies(&case, "testExistsReportsErrorReplies", "time", true);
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
