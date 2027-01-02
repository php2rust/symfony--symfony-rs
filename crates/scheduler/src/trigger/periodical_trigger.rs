//! Port of Symfony\Component\Scheduler\Trigger\PeriodicalTrigger.php: a
//! run every interval, from a start date until an end date.
//!
//! An interval that converts to seconds (a number, `PT…` without days,
//! months or years, `N sec|min|hour` texts) is computed from the start
//! date with the floating-point arithmetic PHP uses; any other interval
//! walks a `DatePeriod` from the wall clock time of the start date
//! (php-date's `period_step()`/`period_step_iso()`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scheduler Trigger/PeriodicalTrigger.php

use std::sync::{Mutex, PoisonError};

use php2rs_compatibility_tools::date::{
    DateError, DateTimeImmutable, DateTimeZone, RelativeInterval,
};
use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_compatibility_tools::value::numeric::float_to_string;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_clock::DatePoint;

use super::stateful_trigger_interface::StatefulTriggerInterface;
use super::trigger_interface::TriggerInterface;
use crate::exception::{Error, Result};
use crate::php::{default_timezone, timestamp};

/// The `string|int|float|\DateInterval $interval` argument.
#[derive(Debug, Clone)]
pub enum Frequency {
    Int(i64),
    Float(f64),
    String(String),
    /// `new \DateInterval($duration)`.
    Interval(DateInterval),
    /// `\DateInterval::createFromDateString($text)`.
    RelativeInterval(RelativeInterval),
}

impl From<i64> for Frequency {
    fn from(value: i64) -> Self {
        Self::Int(value)
    }
}

impl From<f64> for Frequency {
    fn from(value: f64) -> Self {
        Self::Float(value)
    }
}

impl From<&str> for Frequency {
    fn from(value: &str) -> Self {
        Self::String(value.to_owned())
    }
}

impl From<DateInterval> for Frequency {
    fn from(value: DateInterval) -> Self {
        Self::Interval(value)
    }
}

impl From<RelativeInterval> for Frequency {
    fn from(value: RelativeInterval) -> Self {
        Self::RelativeInterval(value)
    }
}

/// A `string|\DateTimeImmutable` date argument.
#[derive(Debug, Clone)]
pub enum DateInput {
    String(String),
    Date(DateTimeImmutable),
}

impl From<&str> for DateInput {
    fn from(value: &str) -> Self {
        Self::String(value.to_owned())
    }
}

impl From<DateTimeImmutable> for DateInput {
    fn from(value: DateTimeImmutable) -> Self {
        Self::Date(value)
    }
}

impl From<&DateTimeImmutable> for DateInput {
    fn from(value: &DateTimeImmutable) -> Self {
        Self::Date(value.clone())
    }
}

impl DateInput {
    /// `\is_string($date) ? new DatePoint($date, $timezone) : $date`: a
    /// relative date is read with the clock, in the default time zone.
    pub(crate) fn resolve(self) -> Result<DateTimeImmutable> {
        match self {
            Self::String(text) => DatePoint::new(&text, Some(&default_timezone()), None)
                .map(DatePoint::into_inner)
                .map_err(|e| date_error(&e)),
            Self::Date(date) => Ok(date),
        }
    }
}

/// `serialize([$from, $until])` as they were configured (a date as
/// `format('U.u e')`), or an empty string without either; an `$until` of
/// `3000-01-01` is none.
fn schedule_bounds(
    from: Option<&DateInput>,
    until: Option<&DateInput>,
    until_date: &DateTimeImmutable,
) -> Result<String> {
    let bound = |date: &DateInput| match date {
        DateInput::String(text) => Value::from(text.as_str()),
        DateInput::Date(date) => Value::from(date.format("U.u e")),
    };
    let far_future = DateInput::from(FAR_FUTURE).resolve()?;
    let until = until.filter(|_| *until_date != far_future);
    if from.is_none() && until.is_none() {
        return Ok(String::new());
    }
    let bounds = PhpArray::list([from.map_or_default(bound), until.map_or_default(bound)]);
    let serialized = php2rs_compatibility_tools::value::serialize::serialize(&Value::Array(bounds));
    Ok(String::from_utf8_lossy(serialized.as_bytes()).into_owned())
}

/// The default `$until`.
const FAR_FUTURE: &str = "3000-01-01";

/// A date exception as the scheduler lets it through.
pub(crate) fn date_error(error: &DateError) -> Error {
    Error::other(error.class(), error.message())
}

/// An interval that does not convert to seconds.
#[derive(Debug, Clone)]
enum CalendarInterval {
    Iso(DateInterval),
    Relative(RelativeInterval),
}

impl CalendarInterval {
    fn step(&self, date: &DateTimeImmutable) -> Result<DateTimeImmutable> {
        match self {
            Self::Iso(i) => date.period_step_iso(i),
            Self::Relative(i) => date.period_step(i),
        }
        .map_err(|e| date_error(&e))
    }
}

const GREATER_THAN_ZERO: &str = "The \"$interval\" argument must be greater than zero.";

/// `PeriodicalTrigger`.
#[derive(Debug)]
pub struct PeriodicalTrigger {
    from: Mutex<Option<DateTimeImmutable>>,
    until: DateTimeImmutable,
    /// `$intervalInSeconds` (0 when the interval does not convert).
    interval_in_seconds: f64,
    interval: Option<CalendarInterval>,
    description: String,
    schedule_bounds: String,
}

/// `preg_match('#^\s*(?:\d+\s*(?:sec|second|min|minute|hour)s?\s*)+$#', $s)`.
fn is_seconds_text(text: &str) -> bool {
    let is_space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c');
    let mut rest = text.trim_start_matches(is_space);
    loop {
        let unit = rest.trim_start_matches(|c: char| c.is_ascii_digit());
        if unit.len() == rest.len() {
            return false;
        }
        let unit = unit.trim_start_matches(is_space);
        let after = unit.trim_start_matches(|c: char| c.is_ascii_lowercase());
        let unit = &unit[..unit.len() - after.len()];
        if !["sec", "second", "min", "minute", "hour"]
            .contains(&unit.strip_suffix('s').unwrap_or(unit))
        {
            return false;
        }
        rest = after.trim_start_matches(is_space);
        if rest.is_empty() {
            return true;
        }
    }
}

/// `calcInterval()`: the seconds `(new \DateTimeImmutable('@0'))->add()`
/// moves.
fn seconds_of(moved: std::result::Result<DateTimeImmutable, DateError>) -> Result<f64> {
    let seconds = timestamp(&moved.map_err(|e| date_error(&e))?);
    if 0.0 >= seconds {
        return Err(Error::invalid_argument(GREATER_THAN_ZERO));
    }
    Ok(seconds)
}

fn epoch() -> Result<DateTimeImmutable> {
    DateTimeImmutable::create_from_timestamp(0).map_err(|e| date_error(&e))
}

/// The name of a private property in PHP's property table.
fn private_name(name: &str) -> PhpString {
    PhpString::from(format!("\0{}\0{name}", PeriodicalTrigger::CLASS))
}

impl PeriodicalTrigger {
    pub const CLASS: &'static str = "Symfony\\Component\\Scheduler\\Trigger\\PeriodicalTrigger";

    /// `new PeriodicalTrigger($interval, $from, $until)`; `until` is
    /// `new \DateTimeImmutable('3000-01-01')` when `None`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for an interval that is not greater
    /// than zero or cannot be read.
    pub fn new(
        interval: impl Into<Frequency>,
        from: Option<DateInput>,
        until: Option<DateInput>,
    ) -> Result<Self> {
        let configured_until = until.clone();
        let until = until
            .unwrap_or_else(|| DateInput::from(FAR_FUTURE))
            .resolve()?;
        let schedule_bounds = schedule_bounds(from.as_ref(), configured_until.as_ref(), &until)?;
        let from = from.map(DateInput::resolve).transpose()?;
        let interval = interval.into();
        let mut trigger = Self {
            from: Mutex::new(from),
            until,
            interval_in_seconds: 0.0,
            interval: None,
            description: String::new(),
            schedule_bounds,
        };
        let seconds = match &interval {
            Frequency::Int(n) => {
                #[expect(clippy::cast_precision_loss, reason = "PHP's int to float")]
                let seconds = *n as f64;
                Some(seconds)
            }
            Frequency::Float(f) => Some(*f),
            Frequency::String(s) if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) => {
                Some(s.parse::<f64>().unwrap_or(f64::INFINITY))
            }
            _ => None,
        };
        if let Some(seconds) = seconds {
            if !seconds.is_finite() || 0.0 >= seconds {
                return Err(Error::invalid_argument(GREATER_THAN_ZERO));
            }
            trigger.interval_in_seconds = seconds;
            trigger.description = format!("every {} seconds", float_to_string(seconds));
            return Ok(trigger);
        }
        let shown = match &interval {
            Frequency::String(s) => s.clone(),
            _ => "instance of \\DateInterval".to_owned(),
        };
        let invalid = |message: &str| {
            Error::invalid_argument(format!("Invalid interval \"{shown}\": {message}"))
        };
        match interval {
            Frequency::String(text) if text.starts_with('P') => {
                let i = match DateInterval::new(text.as_bytes()) {
                    Ok(Ok(i)) => i,
                    Ok(Err(message)) => {
                        return Err(invalid(&String::from_utf8_lossy(message.as_bytes())));
                    }
                    Err(unsupported) => {
                        return Err(Error::other("Unsupported", format!("{unsupported:?}")));
                    }
                };
                if i.y != 0 || i.m != 0 || i.d != 0 {
                    trigger.interval = Some(CalendarInterval::Iso(i));
                    trigger.description = format!("every {text}");
                    return Ok(trigger);
                }
                trigger.interval_in_seconds = seconds_of(epoch()?.add(&i))?;
                // sprintf('%d'): the seconds as an integer.
                #[expect(clippy::cast_possible_truncation, reason = "sprintf('%d')")]
                let whole = trigger.interval_in_seconds.trunc() as i64;
                trigger.description = format!("every {whole} seconds ({text})");
            }
            Frequency::String(text) => {
                trigger.description = format!("every {text}");
                let i = RelativeInterval::create_from_date_string(&text).map_err(|e| match e {
                    DateError::Unsupported(_) => date_error(&e),
                    _ => invalid(e.message()),
                })?;
                trigger.set_relative(i)?;
            }
            Frequency::RelativeInterval(i) => {
                i.date_string().clone_into(&mut trigger.description);
                trigger.set_relative(i)?;
            }
            Frequency::Interval(i) => {
                if i.y != 0 || i.m != 0 || i.d != 0 {
                    "DateInterval".clone_into(&mut trigger.description);
                    trigger.interval = Some(CalendarInterval::Iso(i));
                } else {
                    trigger.interval_in_seconds = seconds_of(epoch()?.add(&i))?;
                    trigger.description = format!(
                        "every {} seconds",
                        float_to_string(trigger.interval_in_seconds)
                    );
                }
            }
            // Numbers were read as seconds above.
            Frequency::Int(_) | Frequency::Float(_) => {}
        }
        Ok(trigger)
    }

    fn set_relative(&mut self, i: RelativeInterval) -> Result<()> {
        if is_seconds_text(i.date_string()) {
            self.interval_in_seconds = seconds_of(epoch()?.add_relative(&i))?;
        } else {
            self.interval = Some(CalendarInterval::Relative(i));
        }
        Ok(())
    }

    /// The trigger `unserialize()` rebuilds from its properties: `None`
    /// when one is missing, or when its interval does not convert to
    /// seconds (such an interval is not among the properties).
    pub fn from_properties(properties: &PhpArray) -> Option<Self> {
        let get = |name: &str| properties.get(&Key::from(private_name(name)));
        let text = |name: &str| match get(name)? {
            Value::String(text) => Some(text.to_string_lossy().into_owned()),
            _ => None,
        };
        let interval_in_seconds = match get("intervalInSeconds")? {
            Value::Float(seconds) if *seconds > 0.0 => *seconds,
            _ => return None,
        };
        let from = match get("from")? {
            Value::Null => None,
            from => Some(php2rs_compatibility_tools::date::object::date_of(from)?),
        };
        Some(Self {
            from: Mutex::new(from),
            until: php2rs_compatibility_tools::date::object::date_of(get("until")?)?,
            interval_in_seconds,
            interval: None,
            description: text("description")?,
            schedule_bounds: text("scheduleBounds")?,
        })
    }

    /// The `$intervalInSeconds` property (0 when the interval walks the
    /// calendar), for the tests' `ReflectionProperty`.
    pub const fn interval_in_seconds(&self) -> f64 {
        self.interval_in_seconds
    }

    /// `getScheduleBounds()`.
    pub(crate) fn get_schedule_bounds(&self) -> &str {
        &self.schedule_bounds
    }

    fn start_or(&self, run: &DateTimeImmutable) -> DateTimeImmutable {
        self.from
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_or_insert_with(|| run.clone())
            .clone()
    }

    fn at(timestamp: f64, from: &DateTimeImmutable) -> Result<DateTimeImmutable> {
        DateTimeImmutable::create_from_timestamp(timestamp)
            .map(|d| d.set_timezone(&from.get_timezone()))
            .map_err(|e| date_error(&e))
    }

    /// The next run of an interval that walks the calendar: a
    /// `\DatePeriod` on the wall clock time of the "from" date, so that a
    /// run moved by a clock change does not shift the following ones. Its
    /// end date is loose (one more day); the result is compared with
    /// `until` in real time.
    fn next_calendar_run(
        &self,
        interval: &CalendarInterval,
        run: &DateTimeImmutable,
        from: &DateTimeImmutable,
    ) -> Result<Option<DateTimeImmutable>> {
        let timezone = from.get_timezone();
        let start = wall_clock(from)?;
        let end = wall_clock(&self.until.set_timezone(&timezone))?
            .modify("+1 day")
            .map_err(|e| date_error(&e))?;
        // Whatever the UTC offsets, a wall clock time two days before
        // `run` is before `run`: such runs are skipped without converting
        // them.
        let skip_until = wall_clock(&run.set_timezone(&timezone))?
            .modify("-2 days")
            .map_err(|e| date_error(&e))?;
        let mut current = start.clone();
        let mut previous: Option<DateTimeImmutable> = None;
        while current < end {
            if previous.as_ref().is_some_and(|p| current <= *p) {
                return Err(Error::invalid_argument(format!(
                    "The interval of the \"{}\" trigger does not move the run date forward. Consider using a cron expression instead.",
                    self.description
                )));
            }
            // A day skipped by the timezone (Pacific/Apia on 2011-12-30)
            // maps two elements to the same instant: such a run is
            // skipped.
            if current > skip_until {
                // The exact start date can be the second occurrence of a
                // repeated time.
                let next = if current == start {
                    from.clone()
                } else {
                    at_wall_clock(&current, &timezone)?
                };
                if *run < next {
                    // A run moved out of a nonexistent time can end up
                    // after the end date.
                    return Ok((self.until > next).then_some(next));
                }
            }
            let next = interval.step(&current)?;
            previous = Some(std::mem::replace(&mut current, next));
        }
        Ok(None)
    }
}

const WALL_CLOCK: &str = "Y-m-d H:i:s.u";

/// The wall clock time of `date`, as a UTC date.
fn wall_clock(date: &DateTimeImmutable) -> Result<DateTimeImmutable> {
    DateTimeImmutable::new(&date.format(WALL_CLOCK), Some(&DateTimeZone::utc()))
        .map_err(|e| date_error(&e))
}

/// `toTimezone()`: the instant at which `timezone` shows a wall clock time.
fn at_wall_clock(
    wall_clock: &DateTimeImmutable,
    timezone: &DateTimeZone,
) -> Result<DateTimeImmutable> {
    let formatted = wall_clock.format(WALL_CLOCK);
    let date = DateTimeImmutable::new(&formatted, Some(timezone)).map_err(|e| date_error(&e))?;

    // PHP can resolve a repeated time to its second occurrence, use the
    // first one.
    let offset = date.get_offset();
    let previous_offset = date
        .modify("-1 day")
        .map_err(|e| date_error(&e))?
        .get_offset();
    if previous_offset > offset {
        let first = date
            .set_timezone(&DateTimeZone::utc())
            .modify(&format!("-{} seconds", previous_offset - offset))
            .map_err(|e| date_error(&e))?
            .set_timezone(timezone);
        if first.format(WALL_CLOCK) == formatted && first.get_offset() == previous_offset {
            return Ok(first);
        }
    }

    Ok(date)
}

impl TriggerInterface for PeriodicalTrigger {
    fn to_php_string(&self) -> String {
        self.description.clone()
    }

    fn class(&self) -> &str {
        Self::CLASS
    }

    fn as_stateful(&self) -> Option<&dyn StatefulTriggerInterface> {
        Some(self)
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        let from = self
            .from
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let values = [
            ("intervalInSeconds", Value::Float(self.interval_in_seconds)),
            ("from", from.map_or(Value::Null, Value::new_object)),
            ("until", Value::new_object(self.until.clone())),
            ("description", Value::from(self.description.as_str())),
            ("scheduleBounds", Value::from(self.schedule_bounds.as_str())),
        ];
        for (name, value) in values {
            properties.insert(private_name(name), value);
        }
        properties
    }

    fn get_next_run_date(&self, run: &DateTimeImmutable) -> Result<Option<DateTimeImmutable>> {
        let from = self.start_or(run);
        let Some(interval) = &self.interval else {
            if self.until <= *run {
                return Ok(None);
            }
            let start = timestamp(&from);
            let delta = timestamp(run) - start;
            let passed = (delta / self.interval_in_seconds).floor();
            let mut next = Self::at((passed + 1.0) * self.interval_in_seconds + start, &from)?;
            if next <= *run {
                // floor() can be one too low because of rounding errors.
                next = Self::at((passed + 2.0) * self.interval_in_seconds + start, &from)?;
            }
            if from > next {
                next = from;
            }
            return Ok((self.until > next).then_some(next));
        };
        self.next_calendar_run(interval, run, &from)
    }
}

impl StatefulTriggerInterface for PeriodicalTrigger {
    fn continue_from(&self, started_at: &DateTimeImmutable) {
        self.start_or(started_at);
    }
}
