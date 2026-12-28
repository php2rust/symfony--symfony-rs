//! The part of dragonmantank/cron-expression's `CronExpression` that
//! `CronExpressionTrigger` uses: the expression (with the `@daily`...
//! aliases), its text, and the next run date after a date, in a zone.
//!
//! Matching is croner's (PLAN.md row "Scheduler cron expressions", the
//! owner's choice of December 14): five fields with `*`, lists, ranges,
//! steps, month and day names, `L`, `W` and `#`; the day of the month and
//! the day of the week match when either matches, as in Vixie cron and
//! dragonmantank/cron-expression. The search runs on the wall-clock
//! fields of the date in the zone, from the start of its minute.
//!
//! Upstream: none

use croner::Cron;
use croner::parser::{CronParser, Seconds, Year};
use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};

use crate::exception::{Error, Result};
use crate::trigger::periodical_trigger::date_error;

/// `CronExpression::MAPPINGS`.
const MAPPINGS: [(&str, &str); 7] = [
    ("@yearly", "0 0 1 1 *"),
    ("@annually", "0 0 1 1 *"),
    ("@monthly", "0 0 1 * *"),
    ("@weekly", "0 0 * * 0"),
    ("@daily", "0 0 * * *"),
    ("@midnight", "0 0 * * *"),
    ("@hourly", "0 * * * *"),
];

/// `new CronExpression($expression)`.
#[derive(Debug, Clone)]
pub struct CronExpression {
    parts: Vec<String>,
    cron: Cron,
}

impl CronExpression {
    /// `new CronExpression($expression)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` with upstream's messages: fewer than
    /// five fields, a field croner cannot read, a sixth field.
    pub fn new(expression: &str) -> Result<Self> {
        let lower = expression.to_ascii_lowercase();
        let expression = MAPPINGS
            .iter()
            .find(|(alias, _)| *alias == lower)
            .map_or(expression, |(_, value)| value);
        let parts: Vec<String> = expression
            .split(|c: char| c.is_ascii_whitespace())
            .filter(|p| !p.is_empty())
            .map(str::to_owned)
            .collect();
        if parts.len() < 5 {
            return Err(Error::invalid_argument(format!(
                "{expression} is not a valid CRON expression"
            )));
        }
        let parser = CronParser::builder()
            .seconds(Seconds::Disallowed)
            .year(Year::Disallowed)
            .build();
        // `setPart()` for each field, in order: the field alone must be
        // valid, then the whole expression.
        for (position, part) in parts.iter().enumerate() {
            if position >= 5 {
                return Err(Error::invalid_argument(format!(
                    "{} is not a valid position",
                    position + 1
                )));
            }
            let mut alone = ["*"; 5];
            alone[position] = part;
            if parser.parse(&alone.join(" ")).is_err() {
                return Err(Error::invalid_argument(format!(
                    "Invalid CRON field value {part} at position {position}"
                )));
            }
        }
        let cron = parser.parse(&parts.join(" ")).map_err(|_| {
            Error::invalid_argument(format!("{expression} is not a valid CRON expression"))
        })?;
        Ok(Self { parts, cron })
    }

    /// `getExpression()`: the five fields, joined by spaces.
    pub fn get_expression(&self) -> String {
        self.parts.join(" ")
    }

    /// `getNextRunDate($currentTime, 0, false, $timeZone)`: the first run
    /// after the minute of `current`, in `zone` (the zone of `current`
    /// when `None`).
    ///
    /// # Errors
    ///
    /// A zone that does not exist, or no run date within croner's search
    /// limit.
    pub fn get_next_run_date(
        &self,
        current: &DateTimeImmutable,
        zone: Option<&str>,
    ) -> Result<DateTimeImmutable> {
        let zone = match zone {
            Some(name) => DateTimeZone::new(name).map_err(|e| date_error(&e))?,
            None => current.get_timezone(),
        };
        let local = current.set_timezone(&zone);
        let field = |format: &str| local.format(format).parse::<i64>().unwrap_or(0);
        let narrow =
            |v: i64| i8::try_from(v).map_err(|_| Error::runtime("Impossible CRON expression"));
        let year =
            i16::try_from(field("Y")).map_err(|_| Error::runtime("Impossible CRON expression"))?;
        let start = jiff::civil::DateTime::new(
            year,
            narrow(field("n"))?,
            narrow(field("j"))?,
            narrow(field("G"))?,
            narrow(field("i"))?,
            0,
            0,
        )
        .map_err(|e| Error::runtime(e.to_string()))?;
        let next = self
            .cron
            .find_next_occurrence(&start, false)
            .map_err(|_| Error::runtime("Impossible CRON expression"))?;
        let set = local
            .set_date(
                i64::from(next.year()),
                i64::from(next.month()),
                i64::from(next.day()),
            )
            .and_then(|d| d.set_time(i64::from(next.hour()), i64::from(next.minute()), 0, 0));
        match set {
            Ok(date) => Ok(date),
            // A wall time in a spring-forward gap (the setters refuse it): PHP gives the instant the
            // same wall time has with the offset before the gap (02:30 in
            // Paris becomes 03:30+02:00), as the constructor reads it.
            Err(_) => {
                DateTimeImmutable::new(&next.strftime("%Y-%m-%d %H:%M:00").to_string(), Some(&zone))
                    .map_err(|e| date_error(&e))
            }
        }
    }
}
