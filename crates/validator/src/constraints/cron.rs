//! Port of Symfony\Component\Validator\Constraints\Cron.php and
//! CronValidator.php: a cron expression, with the `@daily` aliases or the
//! Scheduler's hashed fields when the mode accepts them.
//!
//! Upstream asks `dragonmantank/cron-expression` if the expression is
//! valid. The Scheduler's port matches dates with croner, which accepts
//! another language (six fields, `/5`), so this module has the package's
//! own rules (3.6.1): the `validate()` of its five fields.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//! cron-expression copyright (c) Michael Dowling, Chris Tankersley and
//! contributors; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Cron.php Constraints/CronValidator.php

use php2rs_compatibility_tools::value::filter::{FILTER_VALIDATE_INT, filter_var};
use php2rs_compatibility_tools::value::numeric::{int_cast, is_numeric};
use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::{ClassName, Common, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};

/// The named arguments of `new Cron(...)`.
#[derive(Debug, Clone, Default)]
pub struct CronOptions {
    pub message: Option<String>,
    pub common: Common,
    /// The accepted cron expression flavor: one of the `Cron::MODE_*`
    /// (defaults to [`Cron::MODE_ALIASES`]).
    pub mode: Option<String>,
}

/// `Cron`.
#[derive(Debug, Clone, PartialEq)]
pub struct Cron {
    pub base: ConstraintBase,
    pub message: String,
    pub mode: String,
}

impl Cron {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Cron";
    pub const INVALID_FORMAT_ERROR: &'static str = "4ef85758-9c41-4f9b-9b27-9c0b6f1f6f0e";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] =
        &[(Self::INVALID_FORMAT_ERROR, "INVALID_FORMAT_ERROR")];

    pub const MODE_STANDARD: &'static str = "standard";
    pub const MODE_ALIASES: &'static str = "aliases";
    pub const MODE_HASHED: &'static str = "hashed";
    const MODES: [&'static str; 3] = [Self::MODE_STANDARD, Self::MODE_ALIASES, Self::MODE_HASHED];

    /// `new Cron(...)`.
    ///
    /// # Errors
    ///
    /// A `ConstraintDefinitionException` for a mode that does not exist.
    pub fn new(options: CronOptions) -> Result<Self, Error> {
        let mode = options
            .mode
            .unwrap_or_else(|| Self::MODE_ALIASES.to_owned());
        if !Self::MODES.contains(&mode.as_str()) {
            return Err(Error::new(
                Class::ConstraintDefinition,
                format!(
                    "The \"{mode}\" validation mode is not supported. Use one of \"{}\".",
                    Self::MODES.join("\", \"")
                ),
            ));
        }
        Ok(Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            message: options
                .message
                .unwrap_or_else(|| "This value is not a valid cron expression.".to_owned()),
            mode,
        })
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("message", Value::from(self.message.as_str()));
        properties.insert("mode", Value::from(self.mode.as_str()));
        properties
    }
}

impl ClassName for Cron {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Cron {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// `CronValidator::HASH_ALIAS_MAP`.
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

/// `CronExpression::MAPPINGS` (each is a valid expression). It has
/// `@midnight`, so upstream's `ALIAS_MAP` for older versions of the package
/// changes nothing.
const ALIASES: [&str; 7] = [
    "@yearly",
    "@annually",
    "@monthly",
    "@weekly",
    "@daily",
    "@midnight",
    "@hourly",
];

/// `CronValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CronValidator;

impl ConstraintValidatorInterface for CronValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Cron>(constraint)?;

        let expression = match value {
            Value::Null => return Ok(()),
            Value::String(expression) => expression.clone(),
            Value::Object(object) if object.is_stringable() => {
                object.to_php_string().unwrap_or_default()
            }
            _ => return Err(Error::unexpected_value(value, "string")),
        };
        if expression.is_empty() {
            return Ok(());
        }

        if !is_valid(trim(expression.as_bytes()), &constraint.mode) {
            context
                .build_violation(constraint.message.as_str())?
                .set_parameter(
                    "{{ value }}",
                    format_value(&Value::String(expression), Format::NONE),
                )
                .set_code(Cron::INVALID_FORMAT_ERROR)
                .add_violation()?;
        }
        Ok(())
    }
}

/// `trim($text)`.
fn trim(text: &[u8]) -> &[u8] {
    let is_blank = |b: &u8| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'\0' | b'\x0B');
    let start = text.iter().position(|b| !is_blank(b)).unwrap_or(text.len());
    let end = text
        .iter()
        .rposition(|b| !is_blank(b))
        .map_or(start, |i| i + 1);
    &text[start..end]
}

/// PCRE's `\s`.
const fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | b'\x0B' | b'\x0C')
}

/// `isValid($expression, $mode)`.
fn is_valid(expression: &[u8], mode: &str) -> bool {
    if expression.is_empty() || expression[0] == b'@' && mode == Cron::MODE_STANDARD {
        return false;
    }

    // a hashed part starts a field ("#", "#(0-2)", "#daily"...); "1#2" is
    // the standard "nth weekday" syntax
    let is_hashed = expression
        .iter()
        .enumerate()
        .any(|(i, b)| *b == b'#' && (i == 0 || is_space(expression[i - 1])));
    if is_hashed {
        return mode == Cron::MODE_HASHED && is_valid_expression(&resolve_hashed(expression));
    }

    is_valid_expression(expression)
}

/// `resolveHashed($expression)`: replaces Scheduler-style hash placeholders
/// (`#`, `#(min-max)`) and hash aliases (`#daily`, ...) with concrete
/// values, so the resulting expression can be validated as a cron
/// expression.
fn resolve_hashed(expression: &[u8]) -> Vec<u8> {
    // Field minimums, as the hash ranges of `CronExpressionTrigger`; a safe
    // default for a "#" without an explicit range.
    const FIELD_MIN: [&[u8]; 5] = [b"0", b"0", b"1", b"1", b"0"];

    let expression = HASH_ALIAS_MAP
        .iter()
        .find(|(alias, _)| alias.as_bytes() == expression)
        .map_or(expression, |(_, fields)| fields.as_bytes());
    // The expression is trimmed, but trim() leaves a form feed.
    let mut parts: Vec<&[u8]> = Vec::new();
    let mut was_space = false;
    let mut start = 0;
    for (i, byte) in expression.iter().enumerate() {
        if is_space(*byte) {
            if !was_space {
                parts.push(&expression[start..i]);
            }
            was_space = true;
            start = i + 1;
        } else {
            was_space = false;
        }
    }
    parts.push(&expression[start..]);

    if parts.len() != FIELD_MIN.len() {
        return expression.to_vec();
    }

    for (part, min) in parts.iter_mut().zip(FIELD_MIN) {
        if *part == b"#" {
            *part = min;
        } else if let Some(range_start) = hash_range_start(part) {
            *part = range_start;
        }
    }
    parts.join(b" ".as_slice())
}

/// The first number of `#(min-max)`.
fn hash_range_start(part: &[u8]) -> Option<&[u8]> {
    let range = part.strip_prefix(b"#(")?.strip_suffix(b")")?;
    let dash = range.iter().position(|b| *b == b'-')?;
    let (min, max) = (&range[..dash], &range[dash + 1..]);
    [min, max]
        .iter()
        .all(|number| !number.is_empty() && number.iter().all(u8::is_ascii_digit))
        .then_some(min)
}

/// `CronExpression::isValidExpression($expression)`.
fn is_valid_expression(expression: &[u8]) -> bool {
    if ALIASES
        .iter()
        .any(|alias| alias.as_bytes().eq_ignore_ascii_case(expression))
    {
        return true;
    }

    let parts: Vec<&[u8]> = expression
        .split(|b| is_space(*b))
        .filter(|part| !part.is_empty())
        .collect();
    let [minute, hour, day, month, weekday] = parts.as_slice() else {
        return false;
    };
    // "?" is only for one of the two days
    if *day == b"?" && *weekday == b"?" {
        return false;
    }
    Field::Minutes.validate(minute)
        && Field::Hours.validate(hour)
        && Field::DayOfMonth.validate(day)
        && Field::Month.validate(month)
        && Field::DayOfWeek.validate(weekday)
}

/// The fields of the package: `MinutesField`, `HoursField`...
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    Minutes,
    Hours,
    DayOfMonth,
    Month,
    DayOfWeek,
}

impl Field {
    /// `$fullRange`.
    const fn range(self) -> std::ops::RangeInclusive<i64> {
        match self {
            Self::Minutes => 0..=59,
            Self::Hours => 0..=23,
            Self::DayOfMonth => 1..=31,
            Self::Month => 1..=12,
            Self::DayOfWeek => 0..=7,
        }
    }

    /// `convertLiterals($value)`: a name (each stands for a number of the
    /// field's range) as a number.
    fn convert_literals(self, value: &[u8]) -> &[u8] {
        let names: &[&[u8]] = match self {
            Self::Month => &[
                b"JAN", b"FEB", b"MAR", b"APR", b"MAY", b"JUN", b"JUL", b"AUG", b"SEP", b"OCT",
                b"NOV", b"DEC",
            ],
            Self::DayOfWeek => &[b"MON", b"TUE", b"WED", b"THU", b"FRI", b"SAT", b"SUN"],
            _ => &[],
        };
        if names.iter().any(|name| name.eq_ignore_ascii_case(value)) {
            b"1"
        } else {
            value
        }
    }

    /// `validate($value)`.
    fn validate(self, mut value: &[u8]) -> bool {
        // Each suffix is removed in a loop where the package calls
        // `validate()` again with the shorter value.
        loop {
            let basic_checks = self.validate_basic(value);
            let suffix = match self {
                Self::DayOfMonth => {
                    // Validate that a list don't have W or L
                    if value.contains(&b',') && value.iter().any(|b| matches!(b, b'W' | b'L')) {
                        return false;
                    }
                    if basic_checks || matches!(value, b"?" | b"L") {
                        return true;
                    }
                    b'W'
                }
                Self::DayOfWeek => {
                    if basic_checks || value == b"?" || self.is_nth_weekday(value) {
                        return true;
                    }
                    b'L'
                }
                _ => return basic_checks,
            };
            match value.strip_suffix(&[suffix]) {
                Some(shorter) => value = shorter,
                None => return false,
            }
        }
    }

    /// `MON#2`: a weekday and its number in the month, 1 to 5.
    fn is_nth_weekday(self, value: &[u8]) -> bool {
        let mut chunks = value.split(|b| *b == b'#');
        let (Some(weekday), Some(nth)) = (chunks.next(), chunks.next()) else {
            return false;
        };
        self.validate_basic(self.convert_literals(weekday))
            && is_numeric(nth)
            && (1..=5).contains(&int_cast(&Value::String(nth.into())))
    }

    /// `AbstractField::validate($value)`.
    fn validate_basic(self, value: &[u8]) -> bool {
        let value = self.convert_literals(value);

        // All fields allow * as a valid value
        if value == b"*" {
            return true;
        }

        // Validate each chunk of a list individually
        if value.contains(&b',') {
            return value.split(|b| *b == b',').all(|item| self.validate(item));
        }

        if value.contains(&b'/') {
            let mut chunks = value.split(|b| *b == b'/');
            let range = chunks.next().unwrap_or_default();
            let step = chunks.next().unwrap_or_default();
            // Don't allow numeric ranges
            return !is_numeric(range)
                && self.validate(range)
                && filter_var(
                    &Value::String(step.into()),
                    FILTER_VALIDATE_INT,
                    &Value::Null,
                )
                .is_ok_and(|step| step.is_truthy());
        }

        if value.contains(&b'-') {
            let chunks: Vec<&[u8]> = value.split(|b| *b == b'-').collect();
            let [start, end] = chunks.as_slice() else {
                return false;
            };
            return [start, end].iter().all(|chunk| {
                let chunk = self.convert_literals(chunk);
                chunk != b"*" && self.validate(chunk)
            });
        }

        is_numeric(value)
            && !value.contains(&b'.')
            && self
                .range()
                .contains(&int_cast(&Value::String(value.into())))
    }
}
