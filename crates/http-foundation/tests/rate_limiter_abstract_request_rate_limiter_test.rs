//! Port of Symfony\Component\HttpFoundation\Tests\RateLimiter\AbstractRequestRateLimiterTest.php
//! and MockAbstractRequestRateLimiter.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation Tests/RateLimiter/AbstractRequestRateLimiterTest.php Tests/RateLimiter/MockAbstractRequestRateLimiter.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_rustfony_http_foundation::rate_limiter::{
    AbstractRequestRateLimiter, Error, RequestRateLimiterInterface,
};
use php2rs_rustfony_http_foundation::request::Request;
use rstest::rstest;
use symfony_rate_limiter::exception::Error as LimiterError;
use symfony_rate_limiter::reservation::Reservation;
use symfony_rate_limiter::{LimiterInterface, RateLimit};

/// `MockAbstractRequestRateLimiter`: returns the limiters it was given.
struct MockAbstractRequestRateLimiter {
    limiters: Vec<Arc<dyn LimiterInterface>>,
}

impl AbstractRequestRateLimiter for MockAbstractRequestRateLimiter {
    fn get_limiters(
        &self,
        _request: &mut Request,
    ) -> Result<Vec<Arc<dyn LimiterInterface>>, Error> {
        Ok(self.limiters.clone())
    }
}

/// `$this->createStub(LimiterInterface::class)` / `createMock`: `consume`
/// returns the configured rate limit, `reset` calls are counted.
#[derive(Default)]
struct MockLimiter {
    rate_limit: Option<RateLimit>,
    resets: AtomicUsize,
}

impl LimiterInterface for MockLimiter {
    fn reserve(&self, _tokens: i64, _max_time: Option<f64>) -> Result<Reservation, LimiterError> {
        unreachable!("reserve() is not expected")
    }

    fn consume(&self, _tokens: i64) -> Result<RateLimit, LimiterError> {
        Ok(self
            .rate_limit
            .clone()
            .unwrap_or_else(|| unreachable!("consume() is not configured")))
    }

    fn reset(&self) -> Result<(), LimiterError> {
        self.resets.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

fn limiter_returning(rate_limit: &RateLimit) -> Arc<dyn LimiterInterface> {
    Arc::new(MockLimiter {
        rate_limit: Some(rate_limit.clone()),
        ..MockLimiter::default()
    })
}

/// `provideRateLimits()`: the rate limits and the index of the expected one.
#[rstest]
#[case::both_accepted_with_different_count_of_remaining_tokens(
    |now: &DateTimeImmutable| vec![RateLimit::new(0, now.clone(), true, 1), RateLimit::new(1, now.clone(), true, 1)],
    0
)]
#[case::both_accepted_with_same_count_of_remaining_tokens(
    |now: &DateTimeImmutable| vec![
        RateLimit::new(0, now.modify("+1 day").unwrap(), true, 1),
        RateLimit::new(0, now.clone(), true, 1),
    ],
    0
)]
#[case::accepted_and_denied(
    |now: &DateTimeImmutable| vec![RateLimit::new(0, now.clone(), true, 1), RateLimit::new(0, now.clone(), false, 1)],
    1
)]
fn testConsume(
    #[case] rate_limits: fn(&DateTimeImmutable) -> Vec<RateLimit>,
    #[case] expected: usize,
) {
    let rate_limits = rate_limits(&DateTimeImmutable::now());
    let rate_limiter = MockAbstractRequestRateLimiter {
        limiters: rate_limits.iter().map(limiter_returning).collect(),
    };

    assert_eq!(
        rate_limiter.consume(&mut Request::default()).unwrap(),
        rate_limits[expected]
    );
}

const NOW: &str = "2026-11-12 10:00:00";
const IN_ONE_MINUTE: &str = "2026-11-12 10:01:00";
const IN_ONE_HOUR: &str = "2026-11-12 11:00:00";

/// `new RateLimit($availableTokens, $retryAfter, $accepted, $limit,
/// $resetAt)`.
#[expect(clippy::unwrap_used, reason = "the tests give valid dates")]
fn rate_limit(
    available_tokens: i64,
    retry_after: &str,
    accepted: bool,
    limit: i64,
    reset_at: Option<&str>,
) -> RateLimit {
    let date = |text: &str| DateTimeImmutable::new(text, None).unwrap();
    RateLimit::new(available_tokens, date(retry_after), accepted, limit)
        .with_reset_at(reset_at.map(date))
}

/// `provideRateLimitsWithResetTimes()`.
#[rstest]
#[case::same_remaining_tokens_earliest_reset_first(
    vec![rate_limit(9, NOW, true, 10, Some(IN_ONE_MINUTE)), rate_limit(9, NOW, true, 10, Some(IN_ONE_HOUR))],
    rate_limit(9, NOW, true, 10, Some(IN_ONE_HOUR))
)]
#[case::same_remaining_tokens_latest_reset_first(
    vec![rate_limit(9, NOW, true, 10, Some(IN_ONE_HOUR)), rate_limit(9, NOW, true, 10, Some(IN_ONE_MINUTE))],
    rate_limit(9, NOW, true, 10, Some(IN_ONE_HOUR))
)]
#[case::fewest_remaining_tokens_with_the_earliest_reset(
    vec![rate_limit(1, NOW, true, 10, Some(IN_ONE_MINUTE)), rate_limit(9, NOW, true, 20, Some(IN_ONE_HOUR))],
    rate_limit(1, NOW, true, 10, Some(IN_ONE_HOUR))
)]
#[case::denied_with_the_earliest_reset(
    vec![rate_limit(9, NOW, true, 20, Some(IN_ONE_HOUR)), rate_limit(0, IN_ONE_MINUTE, false, 1, Some(IN_ONE_MINUTE))],
    rate_limit(0, IN_ONE_MINUTE, false, 1, Some(IN_ONE_HOUR))
)]
#[case::reset_time_unknown_for_one_limiter(
    vec![rate_limit(1, NOW, true, 10, None), rate_limit(9, NOW, true, 20, Some(IN_ONE_HOUR))],
    rate_limit(1, NOW, true, 10, Some(IN_ONE_HOUR))
)]
fn testConsumeTellsWhenAllLimitersAreBackToFullCapacity(
    #[case] rate_limits: Vec<RateLimit>,
    #[case] expected: RateLimit,
) {
    let rate_limiter = MockAbstractRequestRateLimiter {
        limiters: rate_limits.iter().map(limiter_returning).collect(),
    };

    assert_eq!(
        rate_limiter.consume(&mut Request::default()).unwrap(),
        expected
    );
}

#[test]
fn testConsumeWithoutLimiterAddsSpecialNoLimiter() {
    let rate_limiter = MockAbstractRequestRateLimiter { limiters: vec![] };

    assert_eq!(
        rate_limiter
            .consume(&mut Request::default())
            .unwrap()
            .get_limit(),
        i64::MAX
    );
}

#[test]
fn testResetLimiters() {
    let limiter1 = Arc::new(MockLimiter::default());
    let limiter2 = Arc::new(MockLimiter::default());
    let rate_limiter = MockAbstractRequestRateLimiter {
        limiters: vec![limiter1.clone(), limiter2.clone()],
    };

    rate_limiter.reset(&mut Request::default()).unwrap();

    assert_eq!(
        (
            limiter1.resets.load(Ordering::SeqCst),
            limiter2.resets.load(Ordering::SeqCst)
        ),
        (1, 1)
    );
}
