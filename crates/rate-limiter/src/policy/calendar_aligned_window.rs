//! Port of Symfony\Component\RateLimiter\Policy\CalendarAlignedWindow.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/rate-limiter Policy/CalendarAlignedWindow.php

use std::sync::Arc;

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_compatibility_tools::value::deep_clone::{DeepCloner, NotInstantiable};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Value};

use crate::exception::Error;
use crate::limiter_interface::{LIMITER_STATE_INTERFACE, LimiterStateInterface};
use crate::php;
use crate::state_classes::{as_int, as_string, string};

const DATE_FORMAT: &str = "Y-m-d\\TH:i:s.uP";

/// The state of a `FixedWindowLimiter` with an `anchor_at`: windows
/// aligned on the calendar (months, years) from the anchor.
#[derive(Debug, Clone, PartialEq)]
pub struct CalendarAlignedWindow {
    id: String,
    max_size: i64,
    hit_count: i64,
    period_start: DateTimeImmutable,
    period_end: DateTimeImmutable,
    interval: DateInterval,
    anchor: Option<DateTimeImmutable>,
}

impl CalendarAlignedWindow {
    pub const CLASS: &'static str =
        "Symfony\\Component\\RateLimiter\\Policy\\CalendarAlignedWindow";

    pub fn new(
        id: &str,
        max_size: i64,
        period_start: DateTimeImmutable,
        period_end: DateTimeImmutable,
        interval: DateInterval,
    ) -> Self {
        Self {
            id: id.to_owned(),
            max_size,
            hit_count: 0,
            period_start,
            period_end,
            interval,
            anchor: None,
        }
    }

    pub fn get_period_start(&self) -> &DateTimeImmutable {
        &self.period_start
    }

    pub fn get_period_end(&self) -> &DateTimeImmutable {
        &self.period_end
    }

    /// `configure($interval, $maxSize, $anchor, $now)`: moves the period
    /// forward to now.
    pub fn configure(
        &mut self,
        interval: DateInterval,
        max_size: i64,
        anchor: &DateTimeImmutable,
        now: f64,
    ) -> Result<(), Error> {
        self.interval = interval;
        self.anchor = Some(anchor.clone());
        self.period_start = self.period_start.set_timezone(&anchor.get_timezone());
        self.period_end = self.period_end.set_timezone(&anchor.get_timezone());

        if max_size != self.max_size && self.hit_count > 0 {
            // Like for Window, full periods stay full and the last one is capped at the new size.
            let full_periods = (self.hit_count - 1) / self.max_size;
            self.hit_count = full_periods * max_size
                + (self.hit_count - full_periods * self.max_size).min(max_size);
        }

        self.max_size = max_size;

        // `$this->periodEnd->getTimestamp() <= $now`: an int to a float.
        while self.period_end.get_timestamp() <= php::int(now.floor()) {
            self.period_start = self.period_end.clone();
            self.period_end = self.get_period_boundary(2)?;
            self.hit_count = (self.hit_count - self.max_size).max(0);
        }

        Ok(())
    }

    pub fn add(&mut self, hits: i64) {
        self.hit_count = (self.hit_count + hits).max(0);
    }

    pub fn get_hit_count(&self) -> i64 {
        self.hit_count
    }

    pub fn get_available_tokens(&self, _now: f64) -> i64 {
        self.max_size - self.hit_count
    }

    /// `calculateTimeForTokens($tokens, $now)`: whole seconds until the
    /// tokens are free.
    pub fn calculate_time_for_tokens(&self, tokens: i64, now: f64) -> Result<i64, Error> {
        Ok(php::int((self.calculate_availability_time(tokens, now)? - now).ceil()).max(0))
    }

    /// `calculateAvailabilityTime($tokens, $now)`: the instant the tokens
    /// become available, as a Unix timestamp with microseconds.
    pub fn calculate_availability_time(&self, tokens: i64, now: f64) -> Result<f64, Error> {
        if (self.max_size - self.hit_count) >= tokens {
            return Ok(now);
        }

        let periods =
            php::int((php::float(self.hit_count + tokens) / php::float(self.max_size)).ceil()) - 1;

        Ok(php::float(
            self.get_period_boundary(periods)?.get_timestamp(),
        ))
    }

    fn get_period_boundary(&self, periods: i64) -> Result<DateTimeImmutable, Error> {
        let mut boundary = self.period_end.clone();
        for _ in 1..periods {
            match &self.anchor {
                Some(anchor) if boundary < *anchor => {
                    // Adding a calendar interval does not necessarily undo subtracting it from a future anchor.
                    let mut next = anchor.clone();
                    loop {
                        let previous = next.sub(&self.interval)?;
                        if previous > boundary {
                            next = previous;
                        } else {
                            break;
                        }
                    }
                    boundary = next;
                }
                _ => boundary = boundary.add(&self.interval)?,
            }
        }

        Ok(boundary)
    }

    /// `__unserialize($data)`.
    pub fn unserialize(data: &PhpArray) -> Option<Self> {
        let get = |name: &str| data.get(&Key::from(name));
        let date_at = |name: &str| match get(name) {
            Some(Value::String(text)) => {
                DateTimeImmutable::new(&String::from_utf8_lossy(text.as_bytes()), None).ok()
            }
            _ => None,
        };
        let period_start = date_at("s")?;
        let period_end = date_at("e")?;
        let interval = match get("d") {
            Some(Value::Object(o)) => *o.downcast_ref::<DateInterval>()?,
            None | Some(Value::Null) => period_start.diff(&period_end).ok()?.interval,
            Some(_) => return None,
        };
        let anchor = match get("a") {
            None | Some(Value::Null) => None,
            Some(_) => Some(date_at("a")?),
        };

        Some(Self {
            id: as_string(get("i")?)?,
            max_size: as_int(get("m")?)?,
            hit_count: as_int(get("h")?)?,
            period_start,
            period_end,
            interval,
            anchor,
        })
    }
}

impl LimiterStateInterface for CalendarAlignedWindow {
    fn get_id(&self) -> String {
        self.id.clone()
    }

    fn get_expiration_time(&self) -> Option<i64> {
        let periods =
            php::int((php::float(self.hit_count) / php::float(self.max_size)).ceil()).max(1);
        let boundary = self.get_period_boundary(periods).ok()?;

        Some((boundary.get_timestamp() - php::time()).max(0))
    }
}

/// `__serialize()`: the properties `serialize()` writes.
impl PhpObject for CalendarAlignedWindow {
    fn deep_clone(&self, _cloner: &mut DeepCloner) -> Result<Object, NotInstantiable> {
        Ok(Arc::new(self.clone()))
    }

    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut data = PhpArray::new();
        data.insert("i", string(&self.id));
        data.insert("m", Value::Int(self.max_size));
        data.insert("h", Value::Int(self.hit_count));
        data.insert("s", string(&self.period_start.format(DATE_FORMAT)));
        data.insert("e", string(&self.period_end.format(DATE_FORMAT)));
        data.insert("d", Value::new_object(self.interval));
        data.insert(
            "a",
            self.anchor
                .as_ref()
                .map_or(Value::Null, |anchor| string(&anchor.format(DATE_FORMAT))),
        );
        data
    }

    fn instance_of(&self, class: &str) -> bool {
        class == LIMITER_STATE_INTERFACE
    }
}
