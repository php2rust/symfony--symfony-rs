//! Port of Symfony\Component\Scheduler\Trigger\CronExpressionTrigger.php:
//! runs at the dates of a cron expression, also "hashed" ones (`#`,
//! `#(0-2)`, `#daily`) whose fields are picked from a context.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scheduler Trigger/CronExpressionTrigger.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use sha2::{Digest, Sha256};

use super::cron_expression::CronExpression;
use super::randomizer::Xoshiro256StarStar;
use super::trigger_interface::TriggerInterface;
use crate::exception::{Error, Result};

/// `HASH_ALIAS_MAP`.
const HASH_ALIAS_MAP: [(&str, &str); 11] = [
    ("#hourly", "# * * * *"),
    ("#daily", "# # * * *"),
    ("#weekly", "# # * * #"),
    ("#weekly@midnight", "# #(0-2) * * #"),
    ("#monthly", "# # # * *"),
    ("#monthly@midnight", "# #(0-2) # * *"),
    ("#annually", "# # # # *"),
    ("#annually@midnight", "# #(0-2) # # *"),
    ("#yearly", "# # # # *"),
    ("#yearly@midnight", "# #(0-2) # # *"),
    ("#midnight", "# #(0-2) * * *"),
];

/// `HASH_RANGES`.
const HASH_RANGES: [(i64, i64); 5] = [(0, 59), (0, 23), (1, 28), (1, 12), (0, 6)];

/// `preg_match('/(?:^|\s)#/', $expression)`: a field starts with `#`.
pub(crate) fn is_hashed(expression: &str) -> bool {
    let bytes = expression.as_bytes();
    bytes.iter().enumerate().any(|(i, &b)| {
        b == b'#'
            && (i == 0
                || matches!(
                    bytes[i - 1],
                    b' ' | b'\t' | b'\n' | b'\r' | b'\x0b' | b'\x0c'
                ))
    })
}

/// A `\DateTimeZone|string|null` time zone argument.
#[derive(Debug, Clone, PartialEq)]
pub enum TimeZone {
    Name(String),
    Zone(php2rs_compatibility_tools::date::DateTimeZone),
}

impl From<&str> for TimeZone {
    fn from(value: &str) -> Self {
        Self::Name(value.to_owned())
    }
}

impl From<php2rs_compatibility_tools::date::DateTimeZone> for TimeZone {
    fn from(value: php2rs_compatibility_tools::date::DateTimeZone) -> Self {
        Self::Zone(value)
    }
}

/// `CronExpressionTrigger`.
#[derive(Debug, Clone)]
pub struct CronExpressionTrigger {
    expression: CronExpression,
    timezone: Option<String>,
}

impl CronExpressionTrigger {
    pub const CLASS: &'static str = "Symfony\\Component\\Scheduler\\Trigger\\CronExpressionTrigger";

    /// `new CronExpressionTrigger($expression, $timezone)`.
    pub fn new(expression: CronExpression, timezone: Option<TimeZone>) -> Self {
        Self {
            expression,
            timezone: timezone.map(|t| match t {
                TimeZone::Name(name) => name,
                TimeZone::Zone(zone) => zone.get_name(),
            }),
        }
    }

    /// `CronExpressionTrigger::fromSpec($expression, $context, $timezone)`.
    ///
    /// # Errors
    ///
    /// A `LogicException` for a hashed expression without a context; an
    /// `InvalidArgumentException` for an invalid expression.
    pub fn from_spec(
        expression: &str,
        context: Option<&str>,
        timezone: Option<TimeZone>,
    ) -> Result<Self> {
        if !is_hashed(expression) {
            return Ok(Self::new(CronExpression::new(expression)?, timezone));
        }
        let Some(context) = context else {
            return Err(Error::logic(
                "A context must be provided to use \"hashed\" cron expressions.",
            ));
        };
        Ok(Self::new(
            CronExpression::new(&Self::parse_hashed(expression, context))?,
            timezone,
        ))
    }

    /// `getTimezone()`.
    pub(crate) fn get_timezone(&self) -> Option<&str> {
        self.timezone.as_deref()
    }

    fn parse_hashed(expression: &str, context: &str) -> String {
        // trim(): " \n\r\t\v\0"
        let expression = expression.trim_matches([' ', '\n', '\r', '\t', '\x0b', '\0']);
        let expression = HASH_ALIAS_MAP
            .iter()
            .find(|(alias, _)| *alias == expression)
            .map_or(expression, |(_, value)| value);
        let mut parts: Vec<String> = expression
            .split(is_space)
            .filter(|part| !part.is_empty())
            .map(str::to_owned)
            .collect();
        if parts.len() != 5 {
            return expression.to_owned();
        }
        let seed: [u8; 32] = Sha256::digest(context.as_bytes()).into();
        let mut randomizer = Xoshiro256StarStar::from_seed(&seed);
        for (part, (low, high)) in parts.iter_mut().zip(HASH_RANGES) {
            if let Some((min, max)) = hashed_range(part, low, high) {
                *part = randomizer.get_int(min, max).to_string();
            }
        }
        parts.join(" ")
    }
}

/// PCRE's `\s`.
const fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c')
}

/// `preg_match('#^\#(\((\d+)-(\d+)\))?$#', $part)`: the range a hashed
/// field picks from.
fn hashed_range(part: &str, low: i64, high: i64) -> Option<(i64, i64)> {
    let rest = part.strip_prefix('#')?;
    if rest.is_empty() {
        return Some((low, high));
    }
    let (min, max) = rest.strip_prefix('(')?.strip_suffix(')')?.split_once('-')?;
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(min) || !digits(max) {
        return None;
    }
    Some((min.parse().ok()?, max.parse().ok()?))
}

impl TriggerInterface for CronExpressionTrigger {
    fn to_php_string(&self) -> String {
        self.expression.get_expression()
    }

    fn class(&self) -> &str {
        Self::CLASS
    }

    fn get_next_run_date(&self, run: &DateTimeImmutable) -> Result<Option<DateTimeImmutable>> {
        self.expression
            .get_next_run_date(run, self.timezone.as_deref())
            .map(Some)
    }
}
