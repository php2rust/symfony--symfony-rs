//! Port of Symfony\Component\Scheduler\Trigger\ExcludeTimeOfDayTrigger.php:
//! skips the runs of another trigger in a window of every day.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scheduler Trigger/ExcludeTimeOfDayTrigger.php

use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};

use super::abstract_decorated_trigger::continue_inner;
use super::periodical_trigger::date_error;
use super::stateful_trigger_interface::StatefulTriggerInterface;
use super::trigger_interface::{Trigger, TriggerInterface};
use crate::exception::{Error, Result};

/// How many times to skip the window before giving up and reporting no
/// next run date, so that a trigger running only inside the window cannot
/// loop forever. The window is skipped once per day, and once more on the
/// days the clocks change.
const MAX_ATTEMPTS: usize = 366;

const DAY: i64 = 86400;

/// A time of day: hours, minutes and seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TimeOfDay(i64, i64, i64);

impl TimeOfDay {
    /// `parseTimeOfDay($time, $argument)`.
    fn parse(time: &str, argument: &str) -> Result<Self> {
        let digits = |text: &str, lengths: &[usize]| {
            (lengths.contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit()))
                .then(|| text.parse::<i64>().ok())
                .flatten()
        };
        let parts: Vec<&str> = time.split(':').collect();
        let parsed = match parts[..] {
            [h, m] => digits(h, &[1, 2])
                .zip(digits(m, &[2]))
                .map(|(h, m)| Self(h, m, 0)),
            [h, m, s] => digits(h, &[1, 2])
                .zip(digits(m, &[2]))
                .zip(digits(s, &[2]))
                .map(|((h, m), s)| Self(h, m, s)),
            _ => None,
        };
        parsed
            .filter(|Self(h, m, s)| *h <= 23 && *m <= 59 && *s <= 59)
            .ok_or_else(|| {
                Error::invalid_argument(format!(
                    "The \"${argument}\" argument of \"{}\" must be a time of day as \"H:i\" or \"H:i:s\", got \"{time}\".",
                    ExcludeTimeOfDayTrigger::CLASS
                ))
            })
    }

    /// `secondsOfDay($time)`.
    const fn seconds(self) -> i64 {
        self.0 * 3600 + self.1 * 60 + self.2
    }
}

impl std::fmt::Display for TimeOfDay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:02}:{:02}:{:02}", self.0, self.1, self.2)
    }
}

/// `ExcludeTimeOfDayTrigger` (final): excludes the runs that fall in a
/// window of time on every day. The window includes both ends, and wraps
/// over midnight when it ends before it starts.
#[derive(Debug)]
pub struct ExcludeTimeOfDayTrigger {
    inner: Trigger,
    from: TimeOfDay,
    until: TimeOfDay,
    timezone: Option<DateTimeZone>,
}

/// The first instant in `begin..=end` at which the UTC offset of
/// `timezone` changes: `$transitions[1]['ts']`.
fn first_transition(timezone: &DateTimeZone, begin: i64, end: i64) -> Result<Option<i64>> {
    if let Ok(transitions) = timezone.get_transitions(begin, end) {
        return Ok(transitions.and_then(|t| t.get(1).map(|t| t.ts)));
    }
    // php-date does not tell the DST flag of a few zones, which is not
    // needed here: look for the change of the offset.
    let offset = |timestamp: i64| {
        DateTimeImmutable::create_from_timestamp(timestamp)
            .map(|date| date.set_timezone(timezone).get_offset())
            .map_err(|e| date_error(&e))
    };
    let (mut low, mut high) = (begin - 1, end);
    let before = offset(low)?;
    if offset(high)? == before {
        return Ok(None);
    }
    while high - low > 1 {
        let middle = low + (high - low) / 2;
        if offset(middle)? == before {
            low = middle;
        } else {
            high = middle;
        }
    }
    Ok(Some(high))
}

impl ExcludeTimeOfDayTrigger {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Scheduler\\Trigger\\ExcludeTimeOfDayTrigger";

    /// `new ExcludeTimeOfDayTrigger($inner, $from, $until, $timezone)`:
    /// the times are `H:i` or `H:i:s`, in the time zone of the next run
    /// date when `timezone` is `None`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for a time that is not one, or for
    /// two equal times.
    pub fn new(
        inner: Trigger,
        from: &str,
        until: &str,
        timezone: Option<DateTimeZone>,
    ) -> Result<Self> {
        let from = TimeOfDay::parse(from, "from")?;
        let until = TimeOfDay::parse(until, "until")?;
        if from == until {
            return Err(Error::invalid_argument(format!(
                "The \"$from\" and \"$until\" arguments of \"{}\" must not be the same time of day, got \"{from}\".",
                Self::CLASS
            )));
        }
        Ok(Self {
            inner,
            from,
            until,
            timezone,
        })
    }

    /// Whether a time of day (seconds and microseconds) is in the window.
    /// Comparing the times of day rather than the dates they fall on keeps
    /// the window where it is configured when a daylight saving transition
    /// skips or repeats an hour.
    fn excludes(&self, time: (i64, i64)) -> bool {
        let from = (self.from.seconds(), 0);
        let until = (self.until.seconds(), 0);
        if from < until {
            time >= from && time <= until
        } else {
            time >= from || time <= until
        }
    }
}

/// The integer `$date->format($format)` gives.
fn number(date: &DateTimeImmutable, format: &str) -> i64 {
    date.format(format).parse().unwrap_or(0)
}

impl TriggerInterface for ExcludeTimeOfDayTrigger {
    fn to_php_string(&self) -> String {
        let timezone = self
            .timezone
            .as_ref()
            .map_or_else(String::new, |zone| format!(" in {}", zone.get_name()));
        format!(
            "{}, excluding every day from {} until {}{timezone}",
            self.inner.to_php_string(),
            self.from,
            self.until,
        )
    }

    fn class(&self) -> &str {
        Self::CLASS
    }

    fn as_stateful(&self) -> Option<&dyn StatefulTriggerInterface> {
        Some(self)
    }

    fn decorated(&self) -> Option<&Trigger> {
        Some(&self.inner)
    }

    fn get_next_run_date(&self, run: &DateTimeImmutable) -> Result<Option<DateTimeImmutable>> {
        let mut next = self.inner.get_next_run_date(run)?;

        for _ in 0..MAX_ATTEMPTS {
            let Some(next_run) = next else {
                return Ok(None);
            };
            let local_run = self
                .timezone
                .as_ref()
                .map_or_else(|| next_run.clone(), |zone| next_run.set_timezone(zone));
            let seconds = number(&local_run, "G") * 3600
                + number(&local_run, "i") * 60
                + number(&local_run, "s");

            if !self.excludes((seconds, number(&local_run, "u"))) {
                return Ok(Some(next_run));
            }

            // the window ends when the local time reaches $until, or just
            // before the clocks change if they change first
            let start = local_run.get_timestamp();
            let end = start + (self.until.seconds() - seconds).rem_euclid(DAY);
            let zone = local_run.get_timezone();
            let end = match first_transition(&zone, start, end + 1)? {
                Some(transition) => DateTimeImmutable::create_from_timestamp(transition)
                    .and_then(|date| date.modify("-1 microsecond")),
                None => DateTimeImmutable::create_from_timestamp(end),
            }
            .map_err(|e| date_error(&e))?;

            next = self
                .inner
                .get_next_run_date(&end.set_timezone(&next_run.get_timezone()))?;
        }

        Ok(None)
    }
}

impl StatefulTriggerInterface for ExcludeTimeOfDayTrigger {
    fn continue_from(&self, started_at: &DateTimeImmutable) {
        continue_inner(&self.inner, started_at);
    }
}
