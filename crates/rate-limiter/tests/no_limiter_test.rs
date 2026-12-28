//! Upstream: symfony/rate-limiter Tests/Policy/NoLimiterTest.php

use php2rs_compatibility_tools::date::{date_default_timezone_get, date_default_timezone_set};
use php2rs_rustfony_rate_limiter::LimiterInterface;
use php2rs_rustfony_rate_limiter::policy::no_limiter::NoLimiter;

use crate::support::{default_timezone_lock, with_clock_mock};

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

#[test]
fn testRetryAfterIsNowInTheDefaultTimezone() {
    let _zone = default_timezone_lock();
    let _clock = with_clock_mock(1_234_567_890.5);
    let original_timezone = date_default_timezone_get();

    date_default_timezone_set("Europe/Paris");
    let limiter = NoLimiter;
    let rate_limit = limiter.consume(1);
    let reservation = limiter.reserve(1, None);
    date_default_timezone_set(&original_timezone.get_name());

    let expected = "2009-02-14 00:31:30.500000 Europe/Paris";
    assert_eq!(
        expected,
        rate_limit
            .unwrap()
            .get_retry_after()
            .format("Y-m-d H:i:s.u e")
    );
    let reservation = reservation.unwrap();
    assert_eq!(1_234_567_890.5, reservation.get_time_to_act());
    assert_eq!(
        expected,
        reservation
            .get_rate_limit()
            .get_retry_after()
            .format("Y-m-d H:i:s.u e")
    );
}
