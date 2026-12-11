//! Upstream: symfony/rate-limiter Tests/Policy/NoLimiterTest.php

use symfony_rate_limiter::LimiterInterface;
use symfony_rate_limiter::policy::no_limiter::NoLimiter;

#[test]
fn testConsume() {
    let limiter = NoLimiter;
    let rate_limit = limiter.consume(1).unwrap();
    assert!(rate_limit.is_accepted());
}

#[test]
fn testReserve() {
    let limiter = NoLimiter;
    let reservation = limiter.reserve(1, None).unwrap();
    assert!(reservation.get_rate_limit().is_accepted());
}
