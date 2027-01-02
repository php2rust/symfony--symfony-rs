//! Port of Symfony\Component\RateLimiter\Reservation.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/rate-limiter Reservation.php

use crate::php;
use crate::rate_limit::RateLimit;

/// Tokens reserved for a time to come.
#[derive(Debug, Clone, PartialEq)]
pub struct Reservation {
    time_to_act: f64,
    rate_limit: RateLimit,
}

impl Reservation {
    /// `$timeToAct` is the Unix timestamp (with a fraction) at which the
    /// tokens are available.
    pub fn new(time_to_act: f64, rate_limit: RateLimit) -> Self {
        Self {
            time_to_act,
            rate_limit,
        }
    }

    pub fn get_time_to_act(&self) -> f64 {
        self.time_to_act
    }

    /// `getWaitDuration()`: the seconds to wait, at least 0.
    pub fn get_wait_duration(&self) -> f64 {
        (-php::microtime() + self.time_to_act).max(0.0)
    }

    pub fn get_rate_limit(&self) -> &RateLimit {
        &self.rate_limit
    }

    /// `wait()`: sleeps for the wait duration.
    pub fn wait(&self) {
        let mut delay = self.get_wait_duration();
        let seconds = php::int(delay);
        if 1 <= seconds {
            php::sleep(seconds);
            delay -= php::float(seconds);
        }

        php::usleep(php::int((delay * 1e6).ceil()));
    }
}
