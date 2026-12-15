//! Port of Symfony\Component\HttpFoundation\Tests\RateLimiter\AbstractRequestRateLimiterTest.php
//! and MockAbstractRequestRateLimiter.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation Tests/RateLimiter/AbstractRequestRateLimiterTest.php Tests/RateLimiter/MockAbstractRequestRateLimiter.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php_date::DateTimeImmutable;
use rstest::rstest;
use symfony_http_foundation::rate_limiter::{
    AbstractRequestRateLimiter, Error, RequestRateLimiterInterface,
};
use symfony_http_foundation::request::Request;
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
