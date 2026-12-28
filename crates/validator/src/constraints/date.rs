//! Port of Symfony\Component\Validator\Constraints\Date.php and
//! DateValidator.php: a `Y-m-d` date that exists.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Date.php Constraints/DateValidator.php

use php2rs_compatibility_tools::value::{PhpString, Value};

use crate::constraint::Constraint;
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::{expect_constraint, message_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;

message_constraint!(
    /// `Date`.
    Date,
    "Date",
    "This value is not a valid date.",
    [
        (INVALID_FORMAT_ERROR, "69819696-02ac-4a99-9ff0-14e127c4d1bc"),
        (INVALID_DATE_ERROR, "3c184ce5-b31d-4de7-8b76-326da7b2be93"),
    ]
);

/// `DateValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct DateValidator;

/// The value of a run of ASCII digits.
fn digits(bytes: &[u8]) -> i64 {
    bytes.iter().fold(0, |n, d| n * 10 + i64::from(d - b'0'))
}

impl DateValidator {
    /// `PATTERN`.
    pub const PATTERN: &'static str = r"/^(?<year>\d{4})-(?<month>\d{2})-(?<day>\d{2})$/D";

    /// `checkDate()`: PHP's `checkdate($month, $day, $year)`.
    pub fn check_date(year: i64, month: i64, day: i64) -> bool {
        let days_in_month = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
            2 => 28,
            _ => return false,
        };
        (1..=32767).contains(&year) && (1..=days_in_month).contains(&day)
    }

    /// `preg_match(static::PATTERN, $value, $matches)`: year, month and
    /// day. The pattern is plain enough to read without a regex engine.
    fn parse(value: &[u8]) -> Option<(i64, i64, i64)> {
        let [y1, y2, y3, y4, b'-', m1, m2, b'-', d1, d2] = *value else {
            return None;
        };
        let year = [y1, y2, y3, y4];
        let month = [m1, m2];
        let day = [d1, d2];
        if !year
            .iter()
            .chain(&month)
            .chain(&day)
            .all(u8::is_ascii_digit)
        {
            return None;
        }
        Some((digits(&year), digits(&month), digits(&day)))
    }
}

impl ConstraintValidatorInterface for DateValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Date>(constraint)?;

        if value.is_null() || matches!(value, Value::String(s) if s.is_empty()) {
            return Ok(());
        }

        if !value.is_scalar_or_stringable() {
            return Err(Error::unexpected_value(value, "string"));
        }

        let value = value
            .to_php_string_or_stringable()
            .unwrap_or_else(|| PhpString::from(""));

        let code = match Self::parse(value.as_bytes()) {
            None => Date::INVALID_FORMAT_ERROR,
            Some((year, month, day)) if !Self::check_date(year, month, day) => {
                Date::INVALID_DATE_ERROR
            }
            Some(_) => return Ok(()),
        };

        context
            .build_violation(constraint.message.as_str())?
            .set_parameter(
                "{{ value }}",
                format_value(&Value::String(value), Format::NONE),
            )
            .set_code(code)
            .add_violation()?;
        Ok(())
    }
}
