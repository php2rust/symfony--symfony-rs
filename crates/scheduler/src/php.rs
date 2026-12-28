//! PHP helpers the scheduler shares: a date's timestamp with its
//! microseconds, and the default time zone.
//!
//! Upstream: none

use php2rs_compatibility_tools::date::DateTimeImmutable;

/// `toTimestamp($date)`: the seconds since the epoch, with the
/// microseconds.
pub fn timestamp(date: &DateTimeImmutable) -> f64 {
    #[expect(clippy::cast_precision_loss, reason = "PHP's int to float conversion")]
    let seconds = date.get_timestamp() as f64;
    seconds + date.format("u").parse().unwrap_or(0.0) / 1e6
}

/// `new \DateTimeZone(date_default_timezone_get())`.
pub use symfony_clock::php::date_default_timezone_get as default_timezone;
