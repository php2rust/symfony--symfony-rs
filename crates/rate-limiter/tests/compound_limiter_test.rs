//! Upstream: symfony/rate-limiter Tests/CompoundLimiterTest.php
//!
//! PHPUnit group `time-sensitive`: each test mocks the clock.

use std::sync::Arc;

use php_value::clock::sleep;
use symfony_rate_limiter::policy::fixed_window_limiter::FixedWindowLimiter;
use symfony_rate_limiter::storage::in_memory_storage::InMemoryStorage;
use symfony_rate_limiter::{CompoundLimiter, LimiterInterface};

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

    let rate_limit = limiter.consume(3).unwrap();
    assert_eq!(
        0,
        rate_limit.get_remaining_tokens(),
        "Limiter 2 consumed exactly the remaining tokens"
    );
    assert!(
        rate_limit.is_accepted(),
        "All accept the request (exact limit on limiter 2)"
    );

    let rate_limit = limiter.consume(1).unwrap();
    assert_eq!(
        0,
        rate_limit.get_remaining_tokens(),
        "Limiter 2 had remaining tokens left"
    );
    assert!(
        !rate_limit.is_accepted(),
        "Limiter 2 did not accept the request"
    );

    sleep(1); // reset limiter1's window again,  to make sure that the limiter2 overrides limiter1

    // make sure to consume all allowed by limiter1, limiter2 already had 0 remaining
    let rate_limit = limiter.consume(4).unwrap();
    assert_eq!(
        0,
        rate_limit.get_remaining_tokens(),
        "Limiter 1 consumed the remaining tokens (accept), Limiter 2 did not have any remaining (not accept)"
    );
    assert!(
        !rate_limit.is_accepted(),
        "Limiter 2 reached the limit already"
    );

    sleep(10); // reset limiter2's window (also limiter1)

    let rate_limit = limiter.consume(3).unwrap();
    assert_eq!(
        0,
        rate_limit.get_remaining_tokens(),
        "Limiter 3 had exactly 3 tokens   (accept)"
    );
    assert!(rate_limit.is_accepted());

    let rate_limit = limiter.consume(1).unwrap();
    assert!(
        !rate_limit.is_accepted(),
        "Limiter 3 reached the limit previously"
    );

    sleep(30); // reset limiter3's window (also limiter1 and limiter2)

    assert!(limiter.consume(1).unwrap().is_accepted());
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
fn testConsumeIsRefusedUntilTheLatestRetryAfter() {
    let _clock = with_clock_mock(1_729_990_780.75);
    let storage = storage();
    let limiter1 = create_limiter(&storage, 10, "PT1M");
    let limiter2 = create_limiter(&storage, 20, "PT1H");
    limiter1.consume(10).unwrap();
    limiter2.consume(20).unwrap();
    let limiter = compound(&[&limiter1, &limiter2]);

    let rate_limit = limiter.consume(1).unwrap();
    assert!(!rate_limit.is_accepted());
    assert_eq!(1_729_994_381, rate_limit.get_retry_after().get_timestamp());
    assert_eq!(
        1_729_994_381,
        compound(&[&limiter2, &limiter1])
            .consume(1)
            .unwrap()
            .get_retry_after()
            .get_timestamp()
    );

    rate_limit.wait();
    assert!(limiter.consume(1).unwrap().is_accepted());
}

#[test]
fn testConsumeOfSeveralTokensIsRefusedUntilTheLatestRetryAfter() {
    let _clock = with_clock_mock(1_729_990_780.75);
    let storage = storage();
    let limiter1 = create_limiter(&storage, 10, "PT1M");
    let limiter2 = create_limiter(&storage, 100, "PT1H");
    limiter1.consume(7).unwrap();
    limiter2.consume(96).unwrap();
    let limiter = compound(&[&limiter1, &limiter2]);

    let rate_limit = limiter.consume(5).unwrap();
    assert!(!rate_limit.is_accepted());
    assert_eq!(1_729_994_381, rate_limit.get_retry_after().get_timestamp());

    rate_limit.wait();
    assert!(limiter.consume(5).unwrap().is_accepted());
}

#[test]
fn testRefusalsWithTheSameRetryAfterKeepTheFewestRemainingTokens() {
    let _clock = with_clock_mock(1_729_990_780.75);
    let storage = storage();
    let limiter1 = create_limiter(&storage, 10, "PT1M");
    let limiter2 = create_limiter(&storage, 20, "PT1M");
    limiter1.consume(7).unwrap();
    limiter2.consume(19).unwrap();

    let rate_limit = compound(&[&limiter1, &limiter2]).consume(5).unwrap();
    assert!(!rate_limit.is_accepted());
    assert_eq!(1, rate_limit.get_remaining_tokens());
    assert_eq!(1_729_990_841, rate_limit.get_retry_after().get_timestamp());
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
