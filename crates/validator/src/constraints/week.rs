//! Port of Symfony\Component\Validator\Constraints\Week.php and
//! WeekValidator.php: an ISO 8601 week (`2024-W05`) that exists, optionally
//! between two weeks.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Week.php Constraints/WeekValidator.php

use php_value::{PhpArray, Value};

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::ConstraintValidatorInterface;
use crate::constraints::regex::preg_match;
use crate::constraints::{ClassName, Common, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};

/// The pattern the constructor checks `min` and `max` with (no `D`: a
/// final newline passes, as upstream).
const OPTION_PATTERN: &str = r"/^\d{4}-W(0[1-9]|[1-4][0-9]|5[0-3])$/";
/// The pattern the validator checks a value with.
const VALUE_PATTERN: &str = r"/^\d{4}-W(0[1-9]|[1-4][0-9]|5[0-3])$/D";

/// The named arguments of `new Week(...)`.
#[derive(Debug, Clone, Default)]
pub struct WeekOptions {
    pub min: Option<String>,
    pub max: Option<String>,
    pub invalid_format_message: Option<String>,
    pub invalid_week_number_message: Option<String>,
    pub too_low_message: Option<String>,
    pub too_high_message: Option<String>,
    pub common: Common,
}

/// `Week`.
#[derive(Debug, Clone, PartialEq)]
pub struct Week {
    pub base: ConstraintBase,
    pub min: Option<String>,
    pub max: Option<String>,
    pub invalid_format_message: String,
    pub invalid_week_number_message: String,
    pub too_low_message: String,
    pub too_high_message: String,
}

/// `explode('-W', $week, 2)` of a week that matched the pattern: the year
/// and the week number as PHP compares those numeric strings.
fn split(week: &str) -> (i64, i64) {
    let (year, week_number) = week.split_once("-W").unwrap_or((week, ""));
    let number = |s: &str| {
        s.trim_end_matches([' ', '\t', '\n', '\r', '\x0B', '\x0C'])
            .parse()
            .unwrap_or(0)
    };
    (number(year), number(week_number))
}

impl Week {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Week";

    pub const INVALID_FORMAT_ERROR: &'static str = "19012dd1-01c8-4ce8-959f-72ad22684f5f";
    pub const INVALID_WEEK_NUMBER_ERROR: &'static str = "d67ebfc9-45fe-4e4c-a038-5eaa56895ea3";
    pub const TOO_LOW_ERROR: &'static str = "9b506423-77a3-4749-aa34-c822a08be978";
    pub const TOO_HIGH_ERROR: &'static str = "85156377-d1e6-42cd-8f6e-dc43c2ecb72b";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] = &[
        (Self::INVALID_FORMAT_ERROR, "INVALID_FORMAT_ERROR"),
        (Self::INVALID_WEEK_NUMBER_ERROR, "INVALID_WEEK_NUMBER_ERROR"),
        (Self::TOO_LOW_ERROR, "TOO_LOW_ERROR"),
        (Self::TOO_HIGH_ERROR, "TOO_HIGH_ERROR"),
    ];

    /// `new Week(...)`.
    pub fn new(options: WeekOptions) -> Result<Self, Error> {
        let definition = |message: &str| {
            Error::new(
                Class::ConstraintDefinition,
                format!("The \"{}\" constraint requires {message}.", Self::CLASS),
            )
        };

        if let Some(min) = &options.min
            && preg_match(OPTION_PATTERN, min.as_bytes())? != Some(true)
        {
            return Err(definition(
                "the min week to be in the ISO 8601 format if set",
            ));
        }

        if let Some(max) = &options.max
            && preg_match(OPTION_PATTERN, max.as_bytes())? != Some(true)
        {
            return Err(definition(
                "the max week to be in the ISO 8601 format if set",
            ));
        }

        if let (Some(min), Some(max)) = (&options.min, &options.max)
            && split(min) > split(max)
        {
            return Err(definition(
                "the min week to be less than or equal to the max week",
            ));
        }

        Ok(Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            min: options.min,
            max: options.max,
            invalid_format_message: options.invalid_format_message.unwrap_or_else(|| {
                "This value does not represent a valid week in the ISO 8601 format.".to_owned()
            }),
            invalid_week_number_message: options
                .invalid_week_number_message
                .unwrap_or_else(|| "This value is not a valid week.".to_owned()),
            too_low_message: options.too_low_message.unwrap_or_else(|| {
                "This value should not be before week \"{{ min }}\".".to_owned()
            }),
            too_high_message: options
                .too_high_message
                .unwrap_or_else(|| "This value should not be after week \"{{ max }}\".".to_owned()),
        })
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let option = |value: &Option<String>| value.as_deref().map_or(Value::Null, Value::from);
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("min", option(&self.min));
        properties.insert("max", option(&self.max));
        properties.insert(
            "invalidFormatMessage",
            Value::from(self.invalid_format_message.as_str()),
        );
        properties.insert(
            "invalidWeekNumberMessage",
            Value::from(self.invalid_week_number_message.as_str()),
        );
        properties.insert("tooLowMessage", Value::from(self.too_low_message.as_str()));
        properties.insert(
            "tooHighMessage",
            Value::from(self.too_high_message.as_str()),
        );
        properties
    }
}

impl ClassName for Week {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Week {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// `WeekValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct WeekValidator;

impl WeekValidator {
    /// `(int) date('W', mktime(0, 0, 0, 12, 28, $year))`: 53 when the ISO
    /// year has 53 weeks, else 52. `mktime()` reads years 0-69 as 2000-2069
    /// and 70-100 as 1970-2000.
    fn weeks_in_year(year: i64) -> i64 {
        let year = match year {
            0..=69 => year + 2000,
            70..=100 => year + 1900,
            _ => year,
        };
        // The weekday of December 31 (0 = Sunday ... 6 = Saturday).
        let dec31 =
            |y: i64| (y + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400)).rem_euclid(7);
        if dec31(year) == 4 || dec31(year - 1) == 3 {
            53
        } else {
            52
        }
    }
}

impl ConstraintValidatorInterface for WeekValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Week>(constraint)?;

        if value.is_null() || matches!(value, Value::String(s) if s.is_empty()) {
            return Ok(());
        }

        let string = match value {
            Value::String(string) => string.clone(),
            Value::Object(object) if object.is_stringable() => {
                value.to_php_string_or_stringable().unwrap_or_default()
            }
            _ => return Err(Error::unexpected_value(value, "string")),
        };

        if preg_match(VALUE_PATTERN, string.as_bytes())? != Some(true) {
            context
                .build_violation(constraint.invalid_format_message.as_str())?
                .set_code(Week::INVALID_FORMAT_ERROR)
                .add_violation()?;
            return Ok(());
        }

        // The pattern allows ASCII only.
        let week = String::from_utf8_lossy(string.as_bytes());
        let (year, week_number) = split(&week);

        if week_number > Self::weeks_in_year(year) {
            context
                .build_violation(constraint.invalid_week_number_message.as_str())?
                .set_code(Week::INVALID_WEEK_NUMBER_ERROR)
                .set_parameter("{{ value }}", value.clone())
                .add_violation()?;
            return Ok(());
        }

        if let Some(min) = &constraint.min
            && (year, week_number) < split(min)
        {
            context
                .build_violation(constraint.too_low_message.as_str())?
                .set_code(Week::TOO_LOW_ERROR)
                .set_invalid_value(value.clone())
                .set_parameter("{{ min }}", min.as_str())
                .add_violation()?;
            return Ok(());
        }

        if let Some(max) = &constraint.max
            && (year, week_number) > split(max)
        {
            context
                .build_violation(constraint.too_high_message.as_str())?
                .set_code(Week::TOO_HIGH_ERROR)
                .set_invalid_value(value.clone())
                .set_parameter("{{ max }}", max.as_str())
                .add_violation()?;
        }
        Ok(())
    }
}
