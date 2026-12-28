//! Upstream: symfony/rate-limiter Tests/CompoundLimiterTest.php
//!
//! PHPUnit group `time-sensitive`: each test mocks the clock.

use std::sync::Arc;

use php2rs_compatibility_tools::value::clock::sleep;
use php2rs_rustfony_rate_limiter::policy::fixed_window_limiter::FixedWindowLimiter;
use php2rs_rustfony_rate_limiter::storage::in_memory_storage::InMemoryStorage;
use php2rs_rustfony_rate_limiter::{CompoundLimiter, LimiterInterface, RateLimit};

use crate::support::{assert_error, interval, shared, storage, time_sensitive, with_clock_mock};

fn create_limiter(
    storage: &Arc<InMemoryStorage>,
    limit: i64,
    duration: &str,
) -> Arc<dyn LimiterInterface> {
    Arc::new(
        FixedWindowLimiter::new(
            &format!("test{limit}"),
            limit,
            interval(duration),
            shared(storage),
            None,
        )
        .unwrap(),
    )
}

fn compound(limiters: &[&Arc<dyn LimiterInterface>]) -> CompoundLimiter {
    CompoundLimiter::new(limiters.iter().map(|l| Arc::clone(l)).collect()).unwrap()
}

#[test]
fn testConsume() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter1 = create_limiter(&storage, 4, "PT1S");
    let limiter2 = create_limiter(&storage, 8, "PT10S");
    let limiter3 = create_limiter(&storage, 16, "PT30S");
    let limiter = compound(&[&limiter1, &limiter2, &limiter3]);

    let rate_limit = limiter.consume(4).unwrap();
    assert_eq!(
        0,
        rate_limit.get_remaining_tokens(),
        "Limiter 1 reached the limit"
    );
    assert!(
        rate_limit.is_accepted(),
        "All limiters accept (exact limit on limiter 1)"
    );

    let rate_limit = limiter.consume(1).unwrap();
    assert_eq!(
        0,
        rate_limit.get_remaining_tokens(),
        "Limiter 1 reached the limit"
    );
    assert!(!rate_limit.is_accepted(), "Limiter 1 did not accept limit");

    sleep(1); // reset limiter1's window

    let rate_limit = limiter.consume(4).unwrap();
    assert_eq!(
        0,
        rate_limit.get_remaining_tokens(),
        "Limiter 2 consumed exactly the remaining tokens"
    );
    assert!(
        rate_limit.is_accepted(),
        "All accept the request (exact limit on limiter 2)"
    );

    sleep(1); // reset limiter1's window again, limiter2 is now the binding one

    let rate_limit = limiter.consume(1).unwrap();
    assert!(
        !rate_limit.is_accepted(),
        "Limiter 2 did not accept the request"
    );
    assert_eq!(
        3,
        limiter1.consume(0).unwrap().get_remaining_tokens(),
        "Limiter 1 was consumed before limiter 2 rejected the request"
    );
    assert_eq!(
        8,
        limiter3.consume(0).unwrap().get_remaining_tokens(),
        "Limiter 3 was not consumed once limiter 2 rejected the request"
    );

    sleep(30); // reset all windows

    assert!(limiter.consume(1).unwrap().is_accepted());
}

#[test]
fn testConsumeStopsAtTheFirstRejection() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter1 = create_limiter(&storage, 1, "PT10S");
    let limiter2 = create_limiter(&storage, 10, "PT10S");
    let limiter = compound(&[&limiter1, &limiter2]);

    assert!(limiter.consume(1).unwrap().is_accepted());
    assert!(
        !limiter.consume(1).unwrap().is_accepted(),
        "Limiter 1 rejects the second hit"
    );
    assert!(!limiter.consume(1).unwrap().is_accepted());

    assert_eq!(
        9,
        limiter2.consume(0).unwrap().get_remaining_tokens(),
        "Rejected hits must not consume the next limiters"
    );
}

#[test]
fn testConsumeIsRefusedWhenOneLimiterRefuses() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter1 = create_limiter(&storage, 10, "PT1M");
    let limiter2 = create_limiter(&storage, 100, "PT1M");
    limiter1.consume(7).unwrap();
    limiter2.consume(94).unwrap();
    let limiter = compound(&[&limiter1, &limiter2]);

    let rate_limit = limiter.consume(5).unwrap();

    assert!(!rate_limit.is_accepted());
    assert_eq!(3, rate_limit.get_remaining_tokens());
}

#[test]
fn testConsumeOfTheLastTokensTellsTheLatestRetryAfter() {
    let _clock = with_clock_mock(1_729_990_780.75);
    let storage = storage();
    let limiter1 = create_limiter(&storage, 10, "PT1M");
    let limiter2 = create_limiter(&storage, 20, "PT1H");
    limiter1.consume(9).unwrap();
    limiter2.consume(19).unwrap();
    let limiter = compound(&[&limiter1, &limiter2]);

    let rate_limit = limiter.consume(1).unwrap();
    assert!(rate_limit.is_accepted());
    assert_eq!(0, rate_limit.get_remaining_tokens());
    assert_eq!(1_729_994_381, rate_limit.get_retry_after().get_timestamp());

    rate_limit.wait();
    assert!(limiter.consume(1).unwrap().is_accepted());
}

/// `$rateLimit->getResetAt()->getTimestamp()`.
fn reset_at(rate_limit: &RateLimit) -> i64 {
    rate_limit.get_reset_at().unwrap().get_timestamp()
}

#[test]
fn testConsumeTellsWhenAllLimitersAreBackToFullCapacity() {
    let _clock = with_clock_mock(1_729_990_780.75);
    let storage = storage();
    let limiter1 = create_limiter(&storage, 10, "PT1M");
    let limiter2 = create_limiter(&storage, 20, "PT1H");
    limiter2.consume(10).unwrap();

    let rate_limit = compound(&[&limiter1, &limiter2]).consume(1).unwrap();
    assert_eq!(1_729_994_381, reset_at(&rate_limit));
    let rate_limit = compound(&[&limiter2, &limiter1]).consume(1).unwrap();
    assert_eq!(1_729_994_381, reset_at(&rate_limit));

    limiter1.consume(7).unwrap();
    let rate_limit = compound(&[&limiter1, &limiter2]).consume(1).unwrap();

    assert_eq!(0, rate_limit.get_remaining_tokens());
    assert_eq!(1_729_990_841, rate_limit.get_retry_after().get_timestamp());
    assert_eq!(1_729_994_381, reset_at(&rate_limit));
}

#[test]
fn testRefusalTellsWhenTheConsultedLimitersAreBackToFullCapacity() {
    let _clock = with_clock_mock(1_729_990_780.75);
    let storage = storage();
    let limiter1 = create_limiter(&storage, 10, "PT1H");
    let limiter2 = create_limiter(&storage, 1, "PT1M");
    limiter2.consume(1).unwrap();

    let rate_limit = compound(&[&limiter1, &limiter2]).consume(1).unwrap();

    assert!(!rate_limit.is_accepted());
    assert_eq!(0, rate_limit.get_remaining_tokens());
    assert_eq!(1_729_990_841, rate_limit.get_retry_after().get_timestamp());
    assert_eq!(1_729_994_381, reset_at(&rate_limit));
}

#[test]
fn testReserve() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage, 4, "PT1S");

    assert_error(
        compound(&[&limiter]).reserve(1, None),
        "Symfony\\Component\\RateLimiter\\Exception\\ReserveNotSupportedException",
        "",
    );
}
