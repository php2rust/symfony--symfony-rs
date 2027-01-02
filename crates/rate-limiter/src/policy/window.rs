//! Port of Symfony\Component\RateLimiter\Policy\Window.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/rate-limiter Policy/Window.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::deep_clone::{DeepCloner, NotInstantiable};
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Value};

use crate::limiter_interface::{LIMITER_STATE_INTERFACE, LimiterStateInterface};
use crate::php;
use crate::state_classes::{
    MAX_PACKED, as_float, as_int, as_string, key, key_bytes, pack_n, string, unpack_n,
};

/// The state of a `FixedWindowLimiter`: the hits counted since the window
/// started.
#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    id: String,
    hit_count: i64,
    interval_in_seconds: i64,
    max_size: i64,
    timer: f64,
}

impl Window {
    pub const CLASS: &'static str = "Symfony\\Component\\RateLimiter\\Policy\\Window";

    /// `new Window($id, $intervalInSeconds, $windowSize, $timer = null)`;
    /// the timer defaults to now.
    pub fn new(id: &str, interval_in_seconds: i64, window_size: i64, timer: Option<f64>) -> Self {
        Self {
            id: id.to_owned(),
            hit_count: 0,
            interval_in_seconds,
            max_size: window_size,
            timer: timer.unwrap_or_else(php::microtime),
        }
    }

    pub fn configure(&mut self, interval_in_seconds: i64, window_size: i64) {
        self.interval_in_seconds = interval_in_seconds;

        if window_size != self.max_size && self.hit_count > 0 {
            // Full windows stay full and the last one is capped at the new size.
            // So a lower size doesn't turn accepted hits into debt, and a larger one doesn't free reserved windows.
            let full_windows = (self.hit_count - 1) / self.max_size;
            self.hit_count = full_windows * window_size
                + (self.hit_count - full_windows * self.max_size).min(window_size);
        }

        self.max_size = window_size;
    }

    /// `add($hits = 1, $now = null)`.
    pub fn add(&mut self, hits: i64, now: Option<f64>) {
        let now = now.unwrap_or_else(php::microtime);
        if (now - self.timer) > php::float(self.interval_in_seconds) {
            // carry any reservation debt forward instead of zeroing it
            self.hit_count = self.get_carried_hit_count(now);
            self.timer = now;
        }

        self.hit_count = (self.hit_count + hits).max(0);
    }

    pub fn get_hit_count(&self) -> i64 {
        self.hit_count
    }

    pub fn get_available_tokens(&self, now: f64) -> i64 {
        self.max_size - self.get_carried_hit_count(now)
    }

    fn get_carried_hit_count(&self, now: f64) -> i64 {
        let elapsed = now - self.timer;
        if elapsed <= php::float(self.interval_in_seconds) {
            return self.hit_count;
        }

        let windows_elapsed = php::int(elapsed / php::float(self.interval_in_seconds));

        (self.hit_count - windows_elapsed * self.max_size).max(0)
    }

    /// `calculateTimeForTokens($tokens, $now)`: whole seconds until the
    /// tokens are free.
    pub fn calculate_time_for_tokens(&self, tokens: i64, now: f64) -> i64 {
        php::int((self.calculate_availability_time(tokens, now) - now).ceil())
    }

    /// `calculateAvailabilityTime($tokens, $now)`: the instant the tokens
    /// become available, as a Unix timestamp with microseconds.
    ///
    /// Unlike the duration returned by `calculateTimeForTokens()`, it does
    /// not move with the clock, so it can be exposed as the moment the limit
    /// resets.
    pub fn calculate_availability_time(&self, tokens: i64, now: f64) -> f64 {
        if (self.max_size - self.hit_count) >= tokens {
            return now;
        }

        let in_window =
            php::int((php::float(self.hit_count + tokens) / php::float(self.max_size)).ceil()) - 1;

        self.timer + php::float(self.interval_in_seconds * in_window)
    }

    /// `__unserialize($data)`.
    pub fn unserialize(data: &PhpArray) -> Option<Self> {
        // BC layer for old objects serialized via __sleep
        if data.len() == 5 {
            let values: Vec<&Value> = data.values().collect();
            return Some(Self {
                id: as_string(values[0])?,
                hit_count: as_int(values[1])?,
                interval_in_seconds: as_int(values[2])?,
                max_size: as_int(values[3])?,
                timer: as_float(values[4])?,
            });
        }

        let mut entries = data.iter();
        let (id, timer) = entries.next()?;
        let (pack, max_size) = entries.next()?;
        let pack = key_bytes(pack);

        Some(Self {
            id: String::from_utf8_lossy(&key_bytes(id)).into_owned(),
            hit_count: unpack_n(&pack, 0)?,
            interval_in_seconds: unpack_n(&pack, 4)?,
            max_size: as_int(max_size)?,
            timer: as_float(timer)?,
        })
    }
}

impl LimiterStateInterface for Window {
    fn get_id(&self) -> String {
        self.id.clone()
    }

    /// Keeps the entry alive long enough for any reservation debt to be
    /// carried forward, otherwise resets that span an idle interval would
    /// re-issue the borrowed tokens and silently double the rate.
    fn get_expiration_time(&self) -> Option<i64> {
        let windows = php::int((php::float(self.hit_count) / php::float(self.max_size)).ceil());

        Some(self.interval_in_seconds * windows.max(1))
    }
}

/// `__serialize()`: the properties `serialize()` writes.
impl PhpObject for Window {
    fn deep_clone(&self, _cloner: &mut DeepCloner) -> Result<Object, NotInstantiable> {
        Ok(Arc::new(self.clone()))
    }

    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        if MAX_PACKED < self.hit_count {
            // The compact format only has 32 bits for the count. Older readers also accept this layout.
            return PhpArray::list([
                string(&self.id),
                Value::Int(self.hit_count),
                Value::Int(self.interval_in_seconds),
                Value::Int(self.max_size),
                Value::Float(self.timer),
            ]);
        }

        let mut data = PhpArray::new();
        data.insert(key(self.id.as_bytes()), Value::Float(self.timer));
        let mut pack = pack_n(self.hit_count).to_vec();
        pack.extend_from_slice(&pack_n(self.interval_in_seconds));
        data.insert(key(&pack), Value::Int(self.max_size));
        data
    }

    fn instance_of(&self, class: &str) -> bool {
        class == LIMITER_STATE_INTERFACE
    }
}
