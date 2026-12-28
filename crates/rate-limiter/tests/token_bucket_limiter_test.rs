//! Upstream: symfony/rate-limiter Tests/Policy/TokenBucketLimiterTest.php
//!
//! PHPUnit group `time-sensitive`: each test mocks the clock.

use std::sync::Arc;

use php2rs_compatibility_tools::value::clock::{sleep, usleep};
use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_rustfony_rate_limiter::policy::rate::Rate;
use php2rs_rustfony_rate_limiter::policy::token_bucket::TokenBucket;
use php2rs_rustfony_rate_limiter::policy::token_bucket_limiter::TokenBucketLimiter;
use php2rs_rustfony_rate_limiter::storage::in_memory_storage::InMemoryStorage;
use php2rs_rustfony_rate_limiter::storage::storage_interface::StorageInterface;
use php2rs_rustfony_rate_limiter::{LimiterInterface, RateLimit, php};

use crate::support::{
    DummyWindow, assert_delta, assert_error, interval, shared, storage, time_sensitive,
    with_clock_mock,
};

fn create_limiter(
    storage: &Arc<InMemoryStorage>,
    initial_tokens: i64,
    rate: Option<Rate>,
) -> TokenBucketLimiter {
    TokenBucketLimiter::new(
        "test",
        initial_tokens,
        rate.unwrap_or_else(|| Rate::per_second(10).unwrap()),
        shared(storage),
    )
}

/// `\DateInterval::createFromDateString('N minutes')`.
fn minutes(i: i64) -> DateInterval {
    DateInterval {
        i,
        ..DateInterval::default()
    }
}

/// `\DateInterval::createFromDateString('N seconds')`.
fn seconds(s: i64) -> DateInterval {
    DateInterval {
        s,
        ..DateInterval::default()
    }
}

#[test]
fn testReserve() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage, 10, None);

    assert_eq!(0.0, limiter.reserve(5, None).unwrap().get_wait_duration());
    assert_eq!(0.0, limiter.reserve(5, None).unwrap().get_wait_duration());
    assert_delta(
        1.0,
        limiter.reserve(5, None).unwrap().get_wait_duration(),
        1e-6,
    );
}

#[test]
fn testReserveMoreTokensThanBucketSize() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage, 10, None);

    assert_error(
        limiter.reserve(15, None),
        "LogicException",
        "Cannot reserve more tokens (15) than the burst size of the rate limiter (10).",
    );
}

#[test]
fn testReduceBucketSizeWhenAlreadyExistInStorageWithBiggerBucketSize() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage, 100, None);

    limiter.consume(1).unwrap();

    let limiter2 = create_limiter(&storage, 1, None);
    limiter2.consume(1).unwrap();

    assert!(!limiter2.consume(1).unwrap().is_accepted());
}

#[test]
fn testChangedRateIsAppliedToStoredBucket() {
    let _clock = time_sensitive();
    let storage = storage();
    create_limiter(&storage, 100, Some(Rate::per_minute(20).unwrap()))
        .consume(100)
        .unwrap();
    sleep(60);

    assert_eq!(
        1,
        create_limiter(&storage, 100, Some(Rate::per_minute(1).unwrap()))
            .consume(0)
            .unwrap()
            .get_remaining_tokens()
    );
}

#[test]
fn testIncreasedBurstSizeIsAppliedToStoredBucket() {
    let _clock = time_sensitive();
    let storage = storage();
    create_limiter(&storage, 10, Some(Rate::per_second(1).unwrap()))
        .consume(1)
        .unwrap();
    sleep(5);

    assert_eq!(
        14,
        create_limiter(&storage, 20, Some(Rate::per_second(1).unwrap()))
            .consume(0)
            .unwrap()
            .get_remaining_tokens()
    );
}

#[test]
fn testChangedConfigurationPreservesReservationDebt() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage, 10, Some(Rate::per_minute(10).unwrap()));
    limiter.consume(10).unwrap();
    limiter.reserve(10, None).unwrap();

    let limiter = create_limiter(&storage, 10, Some(Rate::per_minute(1).unwrap()));

    assert_delta(
        660.0,
        limiter.reserve(1, None).unwrap().get_wait_duration(),
        1e-6,
    );
}

#[test]
fn testRaisingBurstSizeBackDoesNotRefillStoredBucket() {
    let _clock = time_sensitive();
    let storage = storage();
    create_limiter(&storage, 100, Some(Rate::per_minute(10).unwrap()))
        .consume(100)
        .unwrap();
    sleep(60);
    create_limiter(&storage, 10, Some(Rate::per_minute(10).unwrap()))
        .consume(10)
        .unwrap();
    sleep(61);

    assert_eq!(
        10,
        create_limiter(&storage, 100, Some(Rate::per_minute(10).unwrap()))
            .consume(0)
            .unwrap()
            .get_remaining_tokens()
    );
}

#[test]
fn testReserveMaxWaitingTime() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage, 10, Some(Rate::per_minute(1).unwrap()));

    // enough free tokens
    assert_eq!(
        0.0,
        limiter
            .reserve(10, Some(300.0))
            .unwrap()
            .get_wait_duration()
    );
    // waiting time within set maximum
    assert_delta(
        300.0,
        limiter.reserve(5, Some(300.0)).unwrap().get_wait_duration(),
        1e-6,
    );

    // waiting time exceeded maximum time (as 5 tokens are already reserved)
    assert_error(
        limiter.reserve(5, Some(300.0)),
        "Symfony\\Component\\RateLimiter\\Exception\\MaxWaitDurationExceededException",
        "",
    );
}

#[test]
fn testConsume() {
    let _clock = time_sensitive();
    let storage = storage();
    let rate = Rate::per_second(10).unwrap();
    let limiter = create_limiter(&storage, 10, Some(rate));

    // enough free tokens
    let rate_limit = limiter.consume(5).unwrap();
    assert!(rate_limit.is_accepted());
    assert_eq!(5, rate_limit.get_remaining_tokens());
    assert_delta(
        php::float(php::time()),
        php::float(rate_limit.get_retry_after().get_timestamp()),
        1.0,
    );
    assert_eq!(10, rate_limit.get_limit());
    // there are only 5 available free tokens left now
    let rate_limit = limiter.consume(10).unwrap();
    assert_eq!(5, rate_limit.get_remaining_tokens());

    let rate_limit = limiter.consume(5).unwrap();
    assert_eq!(0, rate_limit.get_remaining_tokens());
    let retry_after = php::float(rate_limit.get_retry_after().get_timestamp());
    assert!(retry_after >= php::microtime() + 1.0);
    assert!(retry_after < php::microtime() + 2.0);
    assert_eq!(10, rate_limit.get_limit());
}

/// `$rateLimit->getResetAt()->getTimestamp()`.
fn reset_at(rate_limit: &RateLimit) -> i64 {
    rate_limit.get_reset_at().unwrap().get_timestamp()
}

#[test]
fn testResetTimeDiffersFromRetryAfterWhileTokensRemain() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage, 10, Some(Rate::per_second(1).unwrap()));

    let rate_limit = limiter.consume(5).unwrap();
    assert!(rate_limit.is_accepted());
    assert!((php::time() - rate_limit.get_retry_after().get_timestamp()).abs() <= 1);
    // 5 of 10 tokens used at 1/s, so the bucket is full again in 5s
    assert!((php::time() + 5 - reset_at(&rate_limit)).abs() <= 1);
}

#[test]
fn testResetTimeOnRejectionCountsOnlyTheMissingTokens() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage, 10, Some(Rate::per_second(1).unwrap()));
    limiter.consume(10).unwrap();

    sleep(3); // 3 tokens back

    let rate_limit = limiter.consume(5).unwrap();
    assert!(!rate_limit.is_accepted());
    assert_eq!(3, rate_limit.get_remaining_tokens());
    // 7 of 10 tokens are missing, so the bucket is full again in 7s -- not 10
    assert!((php::time() + 7 - reset_at(&rate_limit)).abs() <= 1);
}

#[test]
fn testResetTimeIsNotBeforeTheBucketIsFull() {
    let storage = storage();
    let limiter = create_limiter(&storage, 10, Some(Rate::per_second(1).unwrap()));
    let reset_at = {
        let _clock = with_clock_mock(1_729_990_780.75);
        limiter.consume(5).unwrap();
        reset_at(&limiter.consume(0).unwrap())
    };

    let _clock = with_clock_mock(php::float(reset_at));
    assert_eq!(10, limiter.consume(0).unwrap().get_remaining_tokens());
}

#[test]
fn testResetTimeIsCountedFromTheLastRefill() {
    let _clock = with_clock_mock(1_729_990_800.0);
    let storage = storage();
    let limiter = create_limiter(&storage, 10, Some(Rate::per_minute(10).unwrap()));
    limiter.consume(5).unwrap();

    sleep(50);

    assert_eq!(1_729_990_860, reset_at(&limiter.consume(5).unwrap()));
    assert_eq!(1_729_990_860, reset_at(&limiter.consume(1).unwrap()));
    assert_eq!(
        1_729_990_920,
        reset_at(limiter.reserve(10, None).unwrap().get_rate_limit())
    );
}

#[test]
fn testConsumeLastToken() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage, 10, Some(Rate::per_second(1).unwrap()));

    let rate_limit = limiter.consume(10).unwrap();
    assert_eq!(0, rate_limit.get_remaining_tokens());
    assert!(rate_limit.is_accepted());
    assert_delta(
        php::float(php::time()),
        php::float(rate_limit.get_retry_after().get_timestamp()),
        10.0,
    );
}

#[test]
fn testConsumeZeroTokens() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage, 10, Some(Rate::per_second(1).unwrap()));

    let rate_limit = limiter.consume(0).unwrap();
    assert!(rate_limit.is_accepted());
    assert_eq!(php::time(), rate_limit.get_retry_after().get_timestamp());

    limiter.reset().unwrap();
    limiter.consume(10).unwrap();

    let rate_limit = limiter.consume(0).unwrap();
    assert!(rate_limit.is_accepted());
    // no tokens available, retryAfter should point to when the next token regenerates
    assert_delta(
        php::float(php::time() + 1),
        php::float(rate_limit.get_retry_after().get_timestamp()),
        1.0,
    );
}

#[test]
fn testWaitIntervalOnConsumeOverLimit() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage, 10, None);

    // initial consume
    limiter.consume(8).unwrap();
    // consumer over the limit
    let rate_limit = limiter.consume(4).unwrap();

    let start = php::microtime();
    rate_limit.wait(); // wait 1 second
    assert_delta(start + 1.0, php::microtime(), 1.0);
}

#[test]
fn testWrongWindowFromCache() {
    let _clock = time_sensitive();
    let storage = storage();
    storage.save(&DummyWindow::state()).unwrap();
    let limiter = create_limiter(&storage, 10, None);
    let rate_limit = limiter.consume(1).unwrap();
    assert!(rate_limit.is_accepted());
    assert_eq!(9, rate_limit.get_remaining_tokens());
}

#[test]
fn testBucketResilientToTimeShifting() {
    let _clock = time_sensitive();
    let server_one_clock = php::microtime() - 1.0;
    let server_two_clock = php::microtime() + 1.0;

    let mut bucket = TokenBucket::new(
        "id",
        100,
        Rate::new(minutes(5), 10).unwrap(),
        Some(server_two_clock),
    )
    .unwrap();
    assert_eq!(100, bucket.get_available_tokens(server_two_clock).unwrap());
    assert_eq!(100, bucket.get_available_tokens(server_one_clock).unwrap());

    let mut bucket = TokenBucket::new(
        "id",
        100,
        Rate::new(minutes(5), 10).unwrap(),
        Some(server_one_clock),
    )
    .unwrap();
    assert_eq!(100, bucket.get_available_tokens(server_two_clock).unwrap());
    assert_eq!(100, bucket.get_available_tokens(server_one_clock).unwrap());
}

#[test]
fn testPeekConsume() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage, 10, None);

    limiter.consume(9).unwrap();

    // peek by consuming 0 tokens twice (making sure peeking doesn't claim a token)
    for _ in 0..2 {
        let rate_limit = limiter.consume(0).unwrap();
        assert!(rate_limit.is_accepted());
        assert_eq!(10, rate_limit.get_limit());
        assert_eq!(
            &php::date_from_seconds(php::microtime().floor()),
            rate_limit.get_retry_after()
        );
    }

    limiter.consume(1).unwrap();

    let rate_limit = limiter.consume(0).unwrap();
    assert_eq!(0, rate_limit.get_remaining_tokens());
    assert!(rate_limit.is_accepted());
    let retry_after = php::float(rate_limit.get_retry_after().get_timestamp());
    assert!(retry_after >= php::microtime() + 1.0);
    assert!(retry_after < php::microtime() + 2.0);
}

#[test]
fn testNegativeConsume() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage, 10, None);

    // negative consume without previous hits should have no effect
    let rate_limit = limiter.consume(-1).unwrap();
    assert_eq!(10, rate_limit.get_remaining_tokens());

    limiter.consume(10).unwrap();

    for i in 1..=3 {
        let rate_limit = limiter.consume(-1).unwrap();
        assert_eq!(i, rate_limit.get_remaining_tokens());
        assert!(rate_limit.is_accepted());
    }
}

#[test]
fn testBucketRefilledWithStrictFrequency() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage, 1000, Some(Rate::new(seconds(15), 100).unwrap()));
    let rate_limit = limiter.consume(300).unwrap();

    assert!(rate_limit.is_accepted());
    assert_eq!(700, rate_limit.get_remaining_tokens());

    let mut expected = 699;

    for i in 1..=20 {
        let rate_limit = limiter.consume(1).unwrap();
        assert!(rate_limit.is_accepted());
        assert_eq!(expected, rate_limit.get_remaining_tokens());

        sleep(4);
        expected -= 1;

        if [4, 8, 12].contains(&i) {
            expected += 100;
        } else if [15, 19].contains(&i) {
            expected = 999;
        }
    }
}

#[test]
fn testReservationDebtSurvivesCacheExpiration() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage, 10, Some(Rate::new(seconds(10), 10).unwrap()));

    limiter.consume(10).unwrap();

    assert_delta(
        10.0,
        limiter.reserve(1, None).unwrap().get_wait_duration(),
        1e-6,
    );

    sleep(11);

    assert_eq!(0.0, limiter.reserve(9, None).unwrap().get_wait_duration());
    assert_delta(
        9.0,
        limiter.reserve(1, None).unwrap().get_wait_duration(),
        1e-6,
    );
}

#[test]
fn testEffectivelyInfiniteBurstSizeIsCapped() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(
        &storage,
        i64::MAX,
        Some(Rate::new(interval("PT10S"), 10).unwrap()),
    );

    let rate_limit = limiter.consume(1).unwrap();

    assert!(rate_limit.is_accepted());
    assert_eq!(TokenBucket::MAX_BURST_SIZE, rate_limit.get_limit());
    assert_eq!(
        TokenBucket::MAX_BURST_SIZE - 1,
        rate_limit.get_remaining_tokens()
    );
}

#[test]
fn testCappedBurstSizeSurvivesTheStorageRoundTrip() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(
        &storage,
        i64::MAX,
        Some(Rate::new(interval("PT10S"), 10).unwrap()),
    );

    limiter.consume(1).unwrap();
    let rate_limit = limiter.consume(1).unwrap();

    assert_eq!(
        TokenBucket::MAX_BURST_SIZE - 2,
        rate_limit.get_remaining_tokens()
    );
}

#[test]
fn testRetryAfterIsNotBeforeTheNextTokenIsAvailable() {
    let _clock = with_clock_mock(1_729_990_780.75);
    let storage = storage();
    let limiter = create_limiter(&storage, 10, Some(Rate::per_second(1).unwrap()));
    limiter.consume(10).unwrap();

    let rate_limit = limiter.consume(1).unwrap();
    assert!(!rate_limit.is_accepted());

    rate_limit.wait();
    assert!(limiter.consume(1).unwrap().is_accepted());
}

#[test]
fn testPeekConsumeWhenReservationsExceedTheLimit() {
    let _clock = with_clock_mock(1_729_990_780.75);
    let storage = storage();
    let limiter = create_limiter(&storage, 10, Some(Rate::per_minute(1).unwrap()));
    limiter.consume(10).unwrap();
    limiter.reserve(2, None).unwrap();

    let rate_limit = limiter.consume(0).unwrap();
    assert_eq!(-2, rate_limit.get_remaining_tokens());

    rate_limit.wait();
    assert!(limiter.consume(1).unwrap().is_accepted());
}

#[test]
fn testWaitEndsAtTheNextRefill() {
    let _clock = with_clock_mock(1_729_990_800.0);
    let storage = storage();
    let limiter = create_limiter(&storage, 10, Some(Rate::per_minute(10).unwrap()));
    limiter.consume(9).unwrap();

    sleep(50);

    let rate_limit = limiter.consume(1).unwrap();
    assert!(rate_limit.is_accepted());
    assert_eq!(1_729_990_860, rate_limit.get_retry_after().get_timestamp());

    let rate_limit = limiter.consume(1).unwrap();
    assert!(!rate_limit.is_accepted());
    assert_eq!(1_729_990_860, rate_limit.get_retry_after().get_timestamp());

    assert_delta(
        10.0,
        limiter.reserve(1, None).unwrap().get_wait_duration(),
        1e-6,
    );
    assert_delta(
        70.0,
        limiter.reserve(10, None).unwrap().get_wait_duration(),
        1e-6,
    );
}

#[test]
fn testConsumeIsAcceptedAfterWaitingForTheRetryAfter() {
    let _clock = with_clock_mock(1_729_990_800.0);
    let storage = storage();
    let limiter = create_limiter(&storage, 1, Some(Rate::per_second(1).unwrap()));
    limiter.consume(1).unwrap();
    usleep(250);

    limiter.consume(1).unwrap().wait();

    assert!(limiter.consume(1).unwrap().is_accepted());
}
