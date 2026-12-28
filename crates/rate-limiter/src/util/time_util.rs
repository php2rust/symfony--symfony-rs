//! Port of Symfony\Component\RateLimiter\Util\TimeUtil.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/rate-limiter Util/TimeUtil.php

use php2rs_compatibility_tools::value::date_interval::DateInterval;

use crate::exception::Error;
use crate::php;

/// `TimeUtil::dateIntervalToSeconds($interval)`: the seconds the interval
/// adds to now (counted from now in UTC, so months have their real
/// lengths).
pub fn date_interval_to_seconds(interval: &DateInterval) -> Result<i64, Error> {
    let now = php::date_from_seconds(php::float(php::time()));
    Ok(now.add(interval)?.get_timestamp() - now.get_timestamp())
}
