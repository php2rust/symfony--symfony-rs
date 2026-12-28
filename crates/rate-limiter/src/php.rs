//! The PHP built-ins symfony/rate-limiter calls: `microtime(true)`,
//! `time()`, `sleep()`, `usleep()`, `sha1()`,
//! `DateTimeImmutable::createFromTimestamp($seconds)` and
//! `(float) $date->format('U.u')`.
//!
//! The clock is php-value's: a test mocks it as symfony/phpunit-bridge's
//! `ClockMock` does for a `time-sensitive` test class, and then `sleep()`
//! and `usleep()` move the mocked clock instead of waiting.
//!
//! Upstream: none

use std::fmt::Write;
use std::thread;
use std::time::Duration;

use php2rs_compatibility_tools::date::{DateTimeImmutable, date_default_timezone_get};
use php2rs_compatibility_tools::value::clock;
use sha1::{Digest, Sha1};

/// `microtime(true)`.
pub fn microtime() -> f64 {
    clock::microtime()
}

/// `time()`.
pub fn time() -> i64 {
    clock::time()
}

/// `sleep($seconds)`.
pub fn sleep(seconds: i64) {
    if clock::is_mocked() {
        clock::sleep(seconds);
    } else if let Ok(seconds) = u64::try_from(seconds) {
        thread::sleep(Duration::from_secs(seconds));
    }
}

/// `usleep($microseconds)`.
pub fn usleep(microseconds: i64) {
    if clock::is_mocked() {
        clock::usleep(microseconds);
    } else if let Ok(microseconds) = u64::try_from(microseconds) {
        thread::sleep(Duration::from_micros(microseconds));
    }
}

/// `(int) $float`: truncated toward zero (saturating where PHP's result is
/// undefined).
#[expect(clippy::cast_possible_truncation, reason = "PHP's (int) cast")]
pub fn int(value: f64) -> i64 {
    value as i64
}

/// `$int` used as a float.
#[expect(clippy::cast_precision_loss, reason = "PHP's int-to-float conversion")]
pub fn float(value: i64) -> f64 {
    value as f64
}

/// `\DateTimeImmutable::createFromTimestamp((int) $seconds)` (upstream
/// passes a whole number of seconds: an int, or a float from `floor()` or
/// `ceil()`): that instant in the zone `+00:00`.
pub fn date_from_seconds(seconds: f64) -> DateTimeImmutable {
    DateTimeImmutable::create_from_timestamp(int(seconds))
        .unwrap_or_else(|_| DateTimeImmutable::now())
}

/// `\DateTimeImmutable::createFromTimestamp($seconds)->setTimezone(new
/// \DateTimeZone(date_default_timezone_get()))`: that instant, with its
/// microseconds, in PHP's default time zone.
pub fn date_in_default_timezone(seconds: f64) -> DateTimeImmutable {
    DateTimeImmutable::create_from_timestamp(seconds).map_or_else(
        |_| DateTimeImmutable::now(),
        |date| date.set_timezone(&date_default_timezone_get()),
    )
}

/// `(float) $date->format('U.u')`.
pub fn seconds_of(date: &DateTimeImmutable) -> f64 {
    date.format("U.u").parse().unwrap_or(0.0)
}

/// `sha1($string)`: the lowercase hex digest.
pub fn sha1(data: &str) -> String {
    Sha1::digest(data.as_bytes())
        .iter()
        .fold(String::with_capacity(40), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}
