//! Port of Symfony\Component\Cache\Adapter\ParameterNormalizer.php: a
//! pool's `default_lifetime` (a number of seconds, a `strtotime()`
//! offset such as `13 seconds`, or a `DateInterval` duration such as
//! `PT10S`) as seconds.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Adapter/ParameterNormalizer.php

use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_compatibility_tools::value::dateparse::strtotime;
use php2rs_compatibility_tools::value::numeric::is_numeric;
use php2rs_compatibility_tools::value::{PhpString, Value};

use crate::cache_item::interval_seconds;

/// `ParameterNormalizer::class`.
pub const CLASS: &str = "Symfony\\Component\\Cache\\Adapter\\ParameterNormalizer";

/// `normalizeDuration($duration)`: the seconds, or the message of the
/// `\InvalidArgumentException` PHP throws.
///
/// # Errors
///
/// `Cannot parse date interval "%s".` for a duration that neither
/// `strtotime()` nor `new \DateInterval()` reads (or that this port does
/// not read).
#[expect(
    clippy::cast_possible_truncation,
    reason = "getTimestamp() of the epoch plus the interval: whole seconds"
)]
pub fn normalize_duration(duration: &PhpString) -> Result<i64, String> {
    // `return $duration;` with an `int` return type: a numeric string is
    // converted.
    if is_numeric(duration.as_bytes()) {
        return Ok(php2rs_compatibility_tools::value::ops::to_int(
            &Value::String(duration.clone()),
        ));
    }

    if let Ok(Some(time)) = strtotime(duration.as_bytes(), 0) {
        return Ok(time);
    }

    match DateInterval::new(duration.as_bytes()) {
        Ok(Ok(interval)) => Ok(interval_seconds(&interval).floor() as i64),
        _ => Err(format!(
            "Cannot parse date interval \"{}\".",
            duration.to_string_lossy()
        )),
    }
}
