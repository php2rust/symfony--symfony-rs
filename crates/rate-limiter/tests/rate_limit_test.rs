//! Upstream: symfony/rate-limiter Tests/RateLimitTest.php
//!
//! PHPUnit group `time-sensitive`: each test mocks the clock.

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_rustfony_rate_limiter::{RateLimit, php};

use crate::support::{assert_delta, time_sensitive};

#[test]
fn testEnsureAcceptedDoesNotThrowExceptionIfAccepted() {
    let _clock = time_sensitive();
    let rate_limit = RateLimit::new(10, DateTimeImmutable::now(), true, 10);

    assert_eq!(&rate_limit, rate_limit.ensure_accepted().unwrap());
}

#[test]
fn testEnsureAcceptedThrowsRateLimitExceptionIfNotAccepted() {
    let _clock = time_sensitive();
    let retry_after = DateTimeImmutable::now();
    let rate_limit = RateLimit::new(10, retry_after.clone(), false, 10);

    let exception = rate_limit
        .ensure_accepted()
        .expect_err("RateLimitExceededException not thrown.");
    assert!(
        exception.is_a("Symfony\\Component\\RateLimiter\\Exception\\RateLimitExceededException")
    );
    assert_eq!(Some(&rate_limit), exception.get_rate_limit());
    assert_eq!(Some(10), exception.get_remaining_tokens());
    assert_eq!(Some(&retry_after), exception.get_retry_after());
}

fn retry_after(seconds: f64) -> DateTimeImmutable {
    DateTimeImmutable::create_from_timestamp(seconds).unwrap()
}

#[test]
fn testWaitUsesMicrotime() {
    let _clock = time_sensitive();
    let retry_after_seconds = php::float(php::time()) + 2.5; // get timestamp in the middle of a second (xxx.5)
    let rate_limit = RateLimit::new(10, retry_after(retry_after_seconds), true, 10);

    rate_limit.wait(); // wait until $retryAfter (~2.5 seconds)
    assert_delta(retry_after_seconds, php::microtime(), 0.49);
}

#[test]
fn testWaitForMoreThanUsleepCanTakeOn32BitPlatforms() {
    let _clock = time_sensitive();
    let retry_after_seconds = php::float(php::time()) + 3600.5;
    let rate_limit = RateLimit::new(10, retry_after(retry_after_seconds), true, 10);

    rate_limit.wait();
    assert_delta(retry_after_seconds, php::microtime(), 0.49);
}
