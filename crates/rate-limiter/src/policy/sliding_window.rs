//! Port of Symfony\Component\RateLimiter\Policy\SlidingWindow.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/rate-limiter Policy/SlidingWindow.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::deep_clone::{DeepCloner, NotInstantiable};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Value};

use crate::exception::Error;
use crate::limiter_interface::{LIMITER_STATE_INTERFACE, LimiterStateInterface};
use crate::php;
use crate::state_classes::{
    MAX_PACKED, as_float, as_int, as_string, key, key_bytes, pack_n, unpack_n,
};

/// The state of a `SlidingWindowLimiter`: the hits of the current window
/// and of the one before.
#[derive(Debug, Clone, PartialEq)]
pub struct SlidingWindow {
    id: String,
    hit_count: i64,
    hit_count_for_last_window: i64,
    interval_in_seconds: i64,
    window_end_at: f64,
    max_size: Option<i64>,
}

impl SlidingWindow {
    pub const CLASS: &'static str = "Symfony\\Component\\RateLimiter\\Policy\\SlidingWindow";

    pub fn new(id: &str, interval_in_seconds: i64) -> Result<Self, Error> {
        if interval_in_seconds < 1 {
            return Err(Error::InvalidInterval(format!(
                "The interval must be positive integer, \"{interval_in_seconds}\" given."
            )));
        }
        Ok(Self {
            id: id.to_owned(),
            hit_count: 0,
            hit_count_for_last_window: 0,
            interval_in_seconds,
            window_end_at: php::microtime() + php::float(interval_in_seconds),
            max_size: None,
        })
    }

    /// `SlidingWindow::createFromPreviousWindow($window, $intervalInSeconds)`.
    pub fn create_from_previous_window(
        window: &Self,
        interval_in_seconds: i64,
    ) -> Result<Self, Error> {
        let mut new = Self::new(&window.id, interval_in_seconds)?;
        new.max_size = window.max_size;
        // without a size, no hits are carried to the next windows
        let max_size = window.max_size.unwrap_or_else(|| window.hit_count.max(1));
        let windows = (1 + php::int(
            (php::microtime() - window.window_end_at) / php::float(interval_in_seconds),
        ))
        .max(1);
        // the reserved hits beyond the size of a window act in the next ones
        let hit_count_for_last_window =
            max_size.min((window.hit_count - (windows - 1) * max_size).max(0));

        if 1 == windows || hit_count_for_last_window != 0 {
            new.hit_count_for_last_window = hit_count_for_last_window;
            new.hit_count = (window.hit_count - windows * max_size).max(0);
            new.window_end_at = window.window_end_at + php::float(windows * interval_in_seconds);
        }

        Ok(new)
    }

    pub fn configure(&mut self, max_size: i64) {
        if let Some(current) = self.max_size
            && max_size != current
            && self.hit_count > 0
        {
            // full windows stay full and the last one is capped at the new size, like for fixed windows
            let full_windows = (self.hit_count - 1) / current;
            self.hit_count =
                full_windows * max_size + (self.hit_count - full_windows * current).min(max_size);
        }

        self.max_size = Some(max_size);
    }

    pub fn is_expired(&self) -> bool {
        php::microtime() > self.window_end_at
    }

    pub fn add(&mut self, hits: i64) {
        self.hit_count = (self.hit_count + hits).max(0);
    }

    /// `getHitCount()`: the hits of this window plus the share of the last
    /// window's hits that has not faded out yet.
    pub fn get_hit_count(&self) -> i64 {
        let interval = php::float(self.interval_in_seconds);
        let start_of_window = self.window_end_at - interval;
        let percent_of_current_time_frame =
            ((php::microtime() - start_of_window) / interval).min(1.0);

        php::int(
            (php::float(self.hit_count_for_last_window) * (1.0 - percent_of_current_time_frame))
                .floor(),
        ) + self.hit_count
    }

    /// `getFullCapacityTime()`: when the window holds no hits at all.
    pub fn get_full_capacity_time(&self) -> f64 {
        let interval = php::float(self.interval_in_seconds);

        // hits only start decaying once carried into the next window
        if self.hit_count != 0 {
            let max_size = self.max_size.unwrap_or(0);
            let windows = if max_size == 0 {
                0
            } else {
                (self.hit_count - 1) / max_size
            };
            let hit_count = self.hit_count - windows * max_size;

            return self.window_end_at
                + interval * (php::float(windows + 1) - 1.0 / php::float(hit_count));
        }

        if self.hit_count_for_last_window != 0 {
            return self.window_end_at - interval / php::float(self.hit_count_for_last_window);
        }

        php::microtime()
    }

    /// `calculateTimeForTokens($maxSize, $tokens)`: seconds until the
    /// tokens are free.
    pub fn calculate_time_for_tokens(&self, max_size: i64, tokens: i64) -> f64 {
        let remaining = max_size - self.get_hit_count();
        if remaining >= tokens {
            return 0.0;
        }

        let interval = php::float(self.interval_in_seconds);
        let time = php::microtime();
        let window_passed = ((time - (self.window_end_at - interval)) / interval).min(1.0);
        // Hits of the previous window fade out during the current one,
        // while hits of the current window count in full until it ends and only fade out during the next one
        let releasable_in_window =
            php::float(self.hit_count_for_last_window) * (1.0 - window_passed);
        // getHitCount() floors the weighted count: the tokens are available once it goes below this threshold
        let to_release =
            releasable_in_window + php::float(self.hit_count - (max_size - tokens + 1));

        if to_release < releasable_in_window {
            return to_release * interval / php::float(self.hit_count_for_last_window);
        }

        // the reserved hits beyond the size of a window act in the next ones: the tokens fit in the first window with room left
        let in_window =
            php::int((php::float(self.hit_count + tokens) / php::float(max_size)).ceil()) - 1;
        let hit_count_for_previous_window =
            max_size.min(self.hit_count - (in_window - 1) * max_size);
        let hit_count_for_window = (self.hit_count - in_window * max_size).max(0);
        let to_release_in_window =
            hit_count_for_previous_window + hit_count_for_window - (max_size - tokens + 1);

        (self.window_end_at - time)
            + php::float(in_window - 1) * interval
            + php::float(to_release_in_window) * interval
                / php::float(hit_count_for_previous_window.max(1))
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
                hit_count_for_last_window: as_int(values[3])?,
                window_end_at: as_float(values[4])?,
                max_size: None,
            });
        }

        let (pack, window_end_at) = data.first()?;
        let pack = key_bytes(pack);
        let max_size = match data.get(&Key::from("")) {
            None | Some(Value::Null) => None,
            Some(max_size) => Some(as_int(max_size)?),
        };

        // `isset($data['counts'])`
        let (hit_count, hit_count_for_last_window) = match data.get(&Key::from("counts")) {
            None | Some(Value::Null) => (unpack_n(&pack, 0)?, unpack_n(&pack, 4)?),
            Some(Value::Array(counts)) => (
                as_int(counts.get(&Key::Int(0))?)?,
                as_int(counts.get(&Key::Int(1))?)?,
            ),
            Some(_) => return None,
        };

        Some(Self {
            window_end_at: as_float(window_end_at)?,
            max_size,
            hit_count,
            hit_count_for_last_window,
            interval_in_seconds: unpack_n(&pack, 8)?,
            id: String::from_utf8_lossy(pack.get(12..).unwrap_or_default()).into_owned(),
        })
    }
}

impl LimiterStateInterface for SlidingWindow {
    fn get_id(&self) -> String {
        self.id.clone()
    }

    fn get_expiration_time(&self) -> Option<i64> {
        let windows = match self.max_size {
            Some(max_size) => {
                php::int((php::float(self.hit_count) / php::float(max_size)).ceil()).max(1)
            }
            None => 1,
        };

        Some(php::int(
            (self.window_end_at + php::float(windows * self.interval_in_seconds)
                - php::microtime())
            .ceil(),
        ))
    }
}

/// `__serialize()`: the properties `serialize()` writes.
impl PhpObject for SlidingWindow {
    fn deep_clone(&self, _cloner: &mut DeepCloner) -> Result<Object, NotInstantiable> {
        Ok(Arc::new(self.clone()))
    }

    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut pack = pack_n(self.hit_count).to_vec();
        pack.extend_from_slice(&pack_n(self.hit_count_for_last_window));
        pack.extend_from_slice(&pack_n(self.interval_in_seconds));
        pack.extend_from_slice(self.id.as_bytes());
        let mut data = PhpArray::new();
        data.insert(key(&pack), Value::Float(self.window_end_at));

        // older versions read the first entry only
        if let Some(max_size) = self.max_size {
            data.insert("", Value::Int(max_size));
        }

        if MAX_PACKED < self.hit_count || MAX_PACKED < self.hit_count_for_last_window {
            let counts = [self.hit_count, self.hit_count_for_last_window];
            data.insert(
                "counts",
                Value::Array(PhpArray::list(counts.map(Value::Int))),
            );
        }

        data
    }

    fn instance_of(&self, class: &str) -> bool {
        class == LIMITER_STATE_INTERFACE
    }
}
