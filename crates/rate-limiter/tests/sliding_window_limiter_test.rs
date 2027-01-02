//! Upstream: symfony/rate-limiter Tests/Policy/SlidingWindowLimiterTest.php
//!
//! PHPUnit group `time-sensitive`: each test mocks the clock.

use std::sync::Arc;

use php2rs_compatibility_tools::value::clock::{sleep, usleep};
use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_rustfony_rate_limiter::policy::sliding_window_limiter::SlidingWindowLimiter;
use php2rs_rustfony_rate_limiter::storage::in_memory_storage::InMemoryStorage;
use php2rs_rustfony_rate_limiter::{LimiterInterface, RateLimit, php};

use crate::support::{
    assert_delta, assert_error, interval, shared, storage, time_sensitive, with_clock_mock,
};

fn limiter(storage: &Arc<InMemoryStorage>, limit: i64) -> SlidingWindowLimiter {
    SlidingWindowLimiter::new("test", limit, &interval("PT12S"), shared(storage)).unwrap()
}

fn create_limiter(storage: &Arc<InMemoryStorage>) -> SlidingWindowLimiter {
    limiter(storage, 10)
}

/// `$rateLimit->getRetryAfter()->getTimestamp()` is in `[now + from, now + to)`.
#[track_caller]
fn assert_retry_after_between(retry_after: i64, from: f64, to: f64) {
    let retry_after = php::float(retry_after);
    assert!(retry_after >= php::microtime() + from);
    assert!(retry_after < php::microtime() + to);
}

#[test]
fn testConsume() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage);

    limiter.consume(8).unwrap();
    sleep(15);

    let rate_limit = limiter.consume(1).unwrap();
    assert!(rate_limit.is_accepted());
    assert_eq!(10, rate_limit.get_limit());

    // We are 25% into the new window
    let rate_limit = limiter.consume(5).unwrap();
    assert!(!rate_limit.is_accepted());
    assert_eq!(3, rate_limit.get_remaining_tokens());

    sleep(13);
    let rate_limit = limiter.consume(10).unwrap();
    assert!(rate_limit.is_accepted());
    assert_eq!(10, rate_limit.get_limit());
    assert_eq!(0, rate_limit.get_remaining_tokens());
}

#[test]
fn testWaitIntervalOnConsumeOverLimit() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage);

    // initial consume
    limiter.consume(8).unwrap();
    // consumer over the limit
    let rate_limit = limiter.consume(4).unwrap();

    let start = php::microtime();
    // the 8 hits count in full until the window ends (12 seconds), then fade out at 8 hits per 12 seconds
    rate_limit.wait();
    assert_delta(start + 12.0 + (12.0 / 8.0), php::microtime(), 1.0);
    assert!(limiter.consume(1).unwrap().is_accepted());
}

#[test]
fn testRetryAfterWhenRefusedByTheHitsOfTheCurrentWindow() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage);
    limiter.consume(10).unwrap();

    let rate_limit = limiter.consume(1).unwrap();
    assert!(!rate_limit.is_accepted());
    assert_retry_after_between(rate_limit.get_retry_after().get_timestamp(), 12.0, 13.0);

    sleep(11);
    assert!(!limiter.consume(1).unwrap().is_accepted());

    sleep(2);
    assert!(limiter.consume(1).unwrap().is_accepted());
}

/// `$rateLimit->getResetAt()->getTimestamp()`.
fn reset_at(rate_limit: &RateLimit) -> i64 {
    rate_limit.get_reset_at().unwrap().get_timestamp()
}

#[test]
fn testResetTimeIsWhenCarriedHitsHaveFullyDecayed() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter =
        SlidingWindowLimiter::new("decay", 10, &interval("PT4S"), shared(&storage)).unwrap();

    let reset_at = reset_at(&limiter.consume(1).unwrap());

    sleep(reset_at - php::time() - 1);
    assert_eq!(9, limiter.consume(0).unwrap().get_remaining_tokens());

    sleep(1);
    assert_eq!(10, limiter.consume(0).unwrap().get_remaining_tokens());
}

#[test]
fn testResetTimeAfterRolloverTracksTheCarriedHits() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage);

    limiter.consume(3).unwrap();
    sleep(13); // the window rolls over, so the 3 hits are now the carried count

    let reset_at = reset_at(&limiter.consume(0).unwrap());

    sleep(reset_at - php::time() - 1);
    assert_eq!(9, limiter.consume(0).unwrap().get_remaining_tokens());

    sleep(1);
    assert_eq!(10, limiter.consume(0).unwrap().get_remaining_tokens());
}

#[test]
fn testResetTimeWaitsForTheReservationsOfTheNextWindows() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage);
    limiter.consume(10).unwrap();
    limiter.reserve(10, None).unwrap();

    let reset_at = reset_at(limiter.reserve(1, None).unwrap().get_rate_limit());

    sleep(reset_at - php::time() - 1);
    assert_eq!(9, limiter.consume(0).unwrap().get_remaining_tokens());

    sleep(1);
    assert_eq!(10, limiter.consume(0).unwrap().get_remaining_tokens());
}

#[test]
fn testConsumeLastToken() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage);
    limiter.consume(9).unwrap();

    let rate_limit = limiter.consume(1).unwrap();
    assert_eq!(0, rate_limit.get_remaining_tokens());
    assert!(rate_limit.is_accepted());
    assert_retry_after_between(rate_limit.get_retry_after().get_timestamp(), 12.0, 13.0);
}

#[test]
fn testReserve() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage);
    limiter.consume(8).unwrap();

    // 1 hit must be released: it happens once the window has ended (12s), at 8 hits per 12 seconds
    assert_delta(
        12.0 + (12.0 / 8.0),
        limiter.reserve(4, None).unwrap().get_wait_duration(),
        1.0,
    );

    limiter.reset().unwrap();
    assert_eq!(0.0, limiter.reserve(10, None).unwrap().get_wait_duration());
}

#[test]
fn testPeekConsume() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage);

    limiter.consume(9).unwrap();

    // peek by consuming 0 tokens twice (making sure peeking doesn't claim a token)
    for _ in 0..2 {
        let rate_limit = limiter.consume(0).unwrap();
        assert!(rate_limit.is_accepted());
        assert_eq!(10, rate_limit.get_limit());
        // assertEquals(createFromFormat('U', floor(microtime(true))), ...)
        assert_eq!(
            php::microtime().floor(),
            php::seconds_of(rate_limit.get_retry_after())
        );
    }

    limiter.consume(1).unwrap();

    let rate_limit = limiter.consume(0).unwrap();
    assert_eq!(0, rate_limit.get_remaining_tokens());
    assert!(rate_limit.is_accepted());
    assert_retry_after_between(rate_limit.get_retry_after().get_timestamp(), 12.0, 13.0);
}

#[test]
fn testNegativeConsume() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage);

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
fn testConsumeRefusedAtTheEndOfTheWindowDoesNotRecordTheHits() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage);
    limiter.consume(10).unwrap();
    sleep(12);

    let rate_limit = limiter.consume(1).unwrap();
    assert!(!rate_limit.is_accepted());
    assert_eq!(0, rate_limit.get_remaining_tokens());

    sleep(1);
    assert!(limiter.consume(1).unwrap().is_accepted());
}

#[test]
fn testPeekConsumeWhenReservationsExceedTheLimit() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage);
    limiter.consume(10).unwrap();
    limiter.reserve(5, None).unwrap();

    let rate_limit = limiter.consume(0).unwrap();
    assert_eq!(-5, rate_limit.get_remaining_tokens());
    assert!(php::float(rate_limit.get_retry_after().get_timestamp()) > php::microtime());
}

#[test]
fn testRetryAfterIsNotBeforeTheNextTokenIsAvailable() {
    let _clock = with_clock_mock(1_729_990_780.75);
    let storage = storage();
    let limiter = create_limiter(&storage);

    limiter.consume(10).unwrap().wait();
    assert!(limiter.consume(1).unwrap().is_accepted());
}

#[test]
fn testStorageKeepsTheStateUntilTheHitsOfThePreviousWindowHaveFadedOut() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter =
        SlidingWindowLimiter::new("test", 100, &interval("PT10S"), shared(&storage)).unwrap();
    limiter.consume(1).unwrap();
    usleep(500_000);
    limiter.consume(99).unwrap();

    usleep(19_250_000);
    let rate_limit = limiter.consume(100).unwrap();
    assert!(!rate_limit.is_accepted());
    assert_eq!(98, rate_limit.get_remaining_tokens());
}

#[test]
fn testReservationsWaitForTheWindowWhereTheyFit() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage);
    limiter.consume(10).unwrap();

    // the hits of the first window fade out during the second one
    assert_delta(
        22.8,
        limiter.reserve(10, None).unwrap().get_wait_duration(),
        0.01,
    );
    // the second window is full, so the next tokens are only available in the third one
    assert_delta(
        34.8,
        limiter.reserve(10, None).unwrap().get_wait_duration(),
        0.01,
    );
}

#[test]
fn testConsumeIsRefusedWhileReservationsFillTheWindow() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage);
    limiter.consume(10).unwrap();
    limiter.reserve(10, None).unwrap();
    limiter.reserve(10, None).unwrap();

    sleep(23);

    assert!(!limiter.consume(1).unwrap().is_accepted());
}

#[test]
fn testStorageKeepsTheStateUntilTheReservationsHaveActed() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage);
    limiter.consume(10).unwrap();
    limiter.reserve(10, None).unwrap();
    limiter.reserve(10, None).unwrap();
    limiter.reserve(10, None).unwrap();

    sleep(25);

    assert!(!limiter.consume(1).unwrap().is_accepted());
}

#[test]
fn testLoweringTheLimitDoesNotTurnAcceptedHitsIntoReservations() {
    let _clock = time_sensitive();
    let storage = storage();
    limiter(&storage, 100).consume(50).unwrap();

    assert_delta(
        12.0,
        create_limiter(&storage)
            .reserve(1, None)
            .unwrap()
            .get_wait_duration(),
        0.01,
    );
}

#[test]
fn testStorageKeepsTheStateOfTheNextWindowUntilItsReservationsHaveActed() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage);
    limiter.consume(10).unwrap();
    limiter.reserve(10, None).unwrap();
    limiter.reserve(10, None).unwrap();

    sleep(13);
    limiter.reserve(1, None).unwrap();
    sleep(24);

    assert!(!limiter.consume(1).unwrap().is_accepted());
}

#[test]
fn testLoweringTheLimitKeepsTheReservations() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = limiter(&storage, 20);
    limiter.consume(20).unwrap();
    limiter.reserve(20, None).unwrap();

    assert_delta(
        24.0,
        create_limiter(&storage)
            .reserve(1, None)
            .unwrap()
            .get_wait_duration(),
        0.01,
    );
}

#[test]
fn testRaisingTheLimitKeepsTheReservations() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter_of_10 = create_limiter(&storage);
    limiter_of_10.consume(10).unwrap();
    limiter_of_10.reserve(10, None).unwrap();

    let limiter_of_20 = limiter(&storage, 20);
    assert_delta(
        18.0,
        limiter_of_20.reserve(1, None).unwrap().get_wait_duration(),
        0.01,
    );
}

#[test]
fn testRejectLimitBelowOne() {
    let storage = storage();
    assert_error(
        SlidingWindowLimiter::new("test", 0, &interval("PT12S"), shared(&storage)),
        "InvalidArgumentException",
        "Cannot set the limit of \"Symfony\\Component\\RateLimiter\\Policy\\SlidingWindowLimiter\" to 0, as that would never accept any hit.",
    );
}

#[test]
fn testRejectNegativeLimit() {
    let storage = storage();
    assert_error(
        SlidingWindowLimiter::new("test", -1, &interval("PT12S"), shared(&storage)),
        "InvalidArgumentException",
        "Cannot set the limit of \"Symfony\\Component\\RateLimiter\\Policy\\SlidingWindowLimiter\" to 0, as that would never accept any hit.",
    );
}

#[test]
fn testRejectIntervalBelowOneSecond() {
    let storage = storage();
    assert_error(
        SlidingWindowLimiter::new("test", 10, &interval("PT0S"), shared(&storage)),
        "Symfony\\Component\\RateLimiter\\Exception\\InvalidIntervalException",
        "The interval must be positive integer, \"0\" given.",
    );
}

#[test]
fn testRejectNegativeInterval() {
    let storage = storage();
    let interval = DateInterval {
        invert: true,
        ..interval("PT1S")
    };
    assert_error(
        SlidingWindowLimiter::new("test", 10, &interval, shared(&storage)),
        "Symfony\\Component\\RateLimiter\\Exception\\InvalidIntervalException",
        "The interval must be positive integer, \"-1\" given.",
    );
}

/// `DateInterval::createFromDateString('200 milliseconds')`.
#[test]
fn testRejectSubsecondInterval() {
    let storage = storage();
    let interval = DateInterval {
        microsecond: 200_000,
        ..interval("PT0S")
    };
    assert_error(
        SlidingWindowLimiter::new("test", 10, &interval, shared(&storage)),
        "Symfony\\Component\\RateLimiter\\Exception\\InvalidIntervalException",
        "The interval must be positive integer, \"0\" given.",
    );
}

#[test]
fn testByteQuotaDoesNotRefillAfterFourGiB() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter =
        SlidingWindowLimiter::new("bytes", 4_294_967_296, &interval("PT1H"), shared(&storage))
            .unwrap();

    assert!(limiter.consume(4_294_967_296).unwrap().is_accepted());
    assert!(!limiter.consume(1).unwrap().is_accepted());
}

#[test]
fn testConsumeDoesNotReturnNegativeRemainingTokensOnFloatBoundary() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter =
        SlidingWindowLimiter::new("test", 10, &interval("PT10S"), shared(&storage)).unwrap();
    limiter.consume(10).unwrap();

    sleep(19);

    let rate_limit = limiter.consume(10).unwrap();
    assert!(rate_limit.is_accepted());
    assert_eq!(0, rate_limit.get_remaining_tokens());
}
