//! Port of Symfony\Component\Validator\Constraints\Range.php and
//! RangeValidator.php: a number or a date between `min` and `max`, given
//! as values or as property paths into the validated object.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Range.php Constraints/RangeValidator.php

use php2rs_compatibility_tools::date::object::{DateTime, date_of, thrown};
use php2rs_compatibility_tools::date::{DateError, DateTimeImmutable};
use php2rs_compatibility_tools::value::numeric::{Number, is_numeric, numeric_value};
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value, ops};
use symfony_clock::{DatePoint, SharedClock};

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::bc_math_number::{self, is_bc_math_number, to_bc_math_number};
use crate::constraints::{ClassName, Common, expect_constraint, property_path_value};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};
use crate::violation::constraint_violation_builder::ConstraintViolationBuilder;

/// The named arguments of `new Range(...)`.
#[derive(Debug, Clone, Default)]
pub struct RangeOptions {
    pub not_in_range_message: Option<String>,
    pub min_message: Option<String>,
    pub max_message: Option<String>,
    pub invalid_message: Option<String>,
    pub invalid_date_time_message: Option<String>,
    pub min: Value,
    pub min_property_path: Option<String>,
    pub max: Value,
    pub max_property_path: Option<String>,
    pub common: Common,
}

/// `Range`.
#[derive(Debug, Clone, PartialEq)]
pub struct Range {
    pub base: ConstraintBase,
    pub not_in_range_message: String,
    pub min_message: String,
    pub max_message: String,
    pub invalid_message: String,
    pub invalid_date_time_message: String,
    pub min: Value,
    pub min_property_path: Option<String>,
    pub max: Value,
    pub max_property_path: Option<String>,
}

/// `$message` is truthy: given, not `""` and not `"0"`.
fn truthy(message: Option<&String>) -> bool {
    message.is_some_and(|message| !message.is_empty() && message != "0")
}

impl Range {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Range";
    pub const INVALID_CHARACTERS_ERROR: &'static str = "ad9a9798-7a99-4df7-8ce9-46e416a1e60b";
    pub const NOT_IN_RANGE_ERROR: &'static str = "04b91c99-a946-4221-afc5-e65ebac401eb";
    pub const TOO_HIGH_ERROR: &'static str = "2d28afcb-e32e-45fb-a815-01c431a86a69";
    pub const TOO_LOW_ERROR: &'static str = "76454e69-502c-46c5-9643-f447d837c4d5";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] = &[
        (Self::INVALID_CHARACTERS_ERROR, "INVALID_CHARACTERS_ERROR"),
        (Self::NOT_IN_RANGE_ERROR, "NOT_IN_RANGE_ERROR"),
        (Self::TOO_HIGH_ERROR, "TOO_HIGH_ERROR"),
        (Self::TOO_LOW_ERROR, "TOO_LOW_ERROR"),
    ];

    /// `new Range(...)`.
    pub fn new(options: RangeOptions) -> Result<Self, Error> {
        let messages_given =
            truthy(options.min_message.as_ref()) || truthy(options.max_message.as_ref());
        let constraint = Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            not_in_range_message: options.not_in_range_message.unwrap_or_else(|| {
                "This value should be between {{ min }} and {{ max }}.".to_owned()
            }),
            min_message: options
                .min_message
                .unwrap_or_else(|| "This value should be {{ limit }} or more.".to_owned()),
            max_message: options
                .max_message
                .unwrap_or_else(|| "This value should be {{ limit }} or less.".to_owned()),
            invalid_message: options
                .invalid_message
                .unwrap_or_else(|| "This value should be a valid number.".to_owned()),
            invalid_date_time_message: options
                .invalid_date_time_message
                .unwrap_or_else(|| "This value is not a valid datetime.".to_owned()),
            min: options.min,
            min_property_path: options.min_property_path,
            max: options.max,
            max_property_path: options.max_property_path,
        };

        if constraint.min.is_null()
            && constraint.min_property_path.is_none()
            && constraint.max.is_null()
            && constraint.max_property_path.is_none()
        {
            return Err(Error::new(
                Class::MissingOptions(
                    ["min", "minPropertyPath", "max", "maxPropertyPath"]
                        .map(str::to_owned)
                        .to_vec(),
                ),
                format!(
                    "Either option \"min\", \"minPropertyPath\", \"max\" or \"maxPropertyPath\" must be given for constraint \"{}\".",
                    Self::CLASS
                ),
            ));
        }

        if !constraint.min.is_null() && constraint.min_property_path.is_some() {
            return Err(Error::new(
                Class::ConstraintDefinition,
                format!(
                    "The \"{}\" constraint requires only one of the \"min\" or \"minPropertyPath\" options to be set, not both.",
                    Self::CLASS
                ),
            ));
        }

        if !constraint.max.is_null() && constraint.max_property_path.is_some() {
            return Err(Error::new(
                Class::ConstraintDefinition,
                format!(
                    "The \"{}\" constraint requires only one of the \"max\" or \"maxPropertyPath\" options to be set, not both.",
                    Self::CLASS
                ),
            ));
        }

        if !constraint.min.is_null() && !constraint.max.is_null() && messages_given {
            return Err(Error::new(
                Class::ConstraintDefinition,
                format!(
                    "The \"{}\" constraint can not use \"minMessage\" and \"maxMessage\" when the \"min\" and \"max\" options are both set. Use \"notInRangeMessage\" instead.",
                    Self::CLASS
                ),
            ));
        }
        Ok(constraint)
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let path = |path: &Option<String>| path.as_deref().map_or(Value::Null, Value::from);
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert(
            "notInRangeMessage",
            Value::from(self.not_in_range_message.as_str()),
        );
        properties.insert("minMessage", Value::from(self.min_message.as_str()));
        properties.insert("maxMessage", Value::from(self.max_message.as_str()));
        properties.insert("invalidMessage", Value::from(self.invalid_message.as_str()));
        properties.insert(
            "invalidDateTimeMessage",
            Value::from(self.invalid_date_time_message.as_str()),
        );
        properties.insert("min", self.min.clone());
        properties.insert("minPropertyPath", path(&self.min_property_path));
        properties.insert("max", self.max.clone());
        properties.insert("maxPropertyPath", path(&self.max_property_path));
        properties
    }
}

impl ClassName for Range {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Range {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// `RangeValidator`: `new RangeValidator(null, $clock)`. The property
/// accessor is always `PropertyAccess::createPropertyAccessor()`.
#[derive(Debug, Clone, Default)]
pub struct RangeValidator {
    clock: Option<SharedClock>,
}

/// `is_numeric($value)`.
pub(crate) fn value_is_numeric(value: &Value) -> bool {
    match value {
        Value::Int(_) | Value::Float(_) => true,
        Value::String(s) => is_numeric(s.as_bytes()),
        _ => false,
    }
}

/// `$value instanceof \DateTimeInterface`.
pub(crate) fn is_date_time(value: &Value) -> bool {
    matches!(value, Value::Object(object) if object.instance_of("DateTimeInterface"))
}

/// A date text php-date does not read: an error, never an answer.
pub(crate) fn unsupported(error: &DateError) -> Option<Error> {
    matches!(error, DateError::Unsupported(_)).then(|| Error::php(thrown(error)))
}

/// `isParsableDatetimeString($boundary)`.
fn is_parsable_datetime_string(boundary: &Value) -> Result<bool, Error> {
    match boundary {
        Value::Null => Ok(true),
        Value::String(s) => match DateTimeImmutable::new(&s.to_string_lossy(), None) {
            Ok(_) => Ok(true),
            Err(error) => unsupported(&error).map_or(Ok(false), Err),
        },
        _ => Ok(false),
    }
}

/// `isFloatString($value)`: a numeric string PHP compares as a float.
fn is_float_string(value: &Value) -> bool {
    matches!(value, Value::String(s) if matches!(numeric_value(s.as_bytes()), Some(Number::Float(_))))
}

/// The sign (`true` for a negative number) and the digits, without leading
/// zeros, of an int or of a string that is an integer.
fn integer_digits(value: &Value) -> Option<(bool, String)> {
    let text = match value {
        Value::Int(int) => int.to_string(),
        Value::String(s) => str::from_utf8(s.as_bytes()).ok()?.to_owned(),
        _ => return None,
    };
    let text = text.trim_matches([' ', '\t', '\n', '\r', '\x0B', '\x0C']);
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let digits = digits.trim_start_matches('0');
    Some((
        !digits.is_empty() && text.starts_with('-'),
        digits.to_owned(),
    ))
}

/// `isGreaterThan($value, $limit)`: also `true` for what PHP cannot compare
/// meaningfully, and exact for integers beyond the int range.
fn is_greater_than(value: &Value, limit: &Value) -> bool {
    let is_incomparable = |value: &Value| match value {
        Value::Float(f) => f.is_nan(),
        Value::String(s) => !is_numeric(s.as_bytes()),
        _ => false,
    };
    if is_incomparable(value)
        || is_incomparable(limit)
        || is_date_time(value) != is_date_time(limit)
    {
        return true;
    }

    // PHP compares numeric strings beyond the int range as floats, so only
    // those can lose precision
    if (is_float_string(value) || is_float_string(limit))
        && let Some((value_negative, value_digits)) = integer_digits(value)
        && let Some((limit_negative, limit_digits)) = integer_digits(limit)
    {
        if value_negative != limit_negative {
            return limit_negative;
        }
        let comparison =
            (value_digits.len(), &value_digits).cmp(&(limit_digits.len(), &limit_digits));
        return if value_negative {
            comparison.is_lt()
        } else {
            comparison.is_gt()
        };
    }

    bc_math_number::less(limit, value).unwrap_or_else(|| ops::less(limit, value))
}

/// The parameter a violation gets for `{{ min_limit_path }}` and
/// `{{ max_limit_path }}`.
fn add_limit_paths<'a>(
    mut builder: ConstraintViolationBuilder<'a>,
    constraint: &Range,
) -> ConstraintViolationBuilder<'a> {
    if let Some(path) = &constraint.max_property_path {
        builder = builder.set_parameter("{{ max_limit_path }}", path.as_str());
    }
    if let Some(path) = &constraint.min_property_path {
        builder = builder.set_parameter("{{ min_limit_path }}", path.as_str());
    }
    builder
}

impl RangeValidator {
    /// `new RangeValidator(null, $clock)`.
    pub fn with_clock(clock: SharedClock) -> Self {
        Self { clock: Some(clock) }
    }

    /// `getLimit($propertyPath, $default, $constraint)`.
    fn get_limit(
        property_path: Option<&str>,
        default: &Value,
        context: &ExecutionContext,
    ) -> Result<Value, Error> {
        let Some(property_path) = property_path else {
            return Ok(default.clone());
        };
        Ok(property_path_value(context, property_path, Range::CLASS)?
            .unwrap_or_else(|| default.clone()))
    }

    /// `$min`/`$max` given as a string, converted to the class of the
    /// date `value`. A limit read from a property that is no date stays the
    /// string it is.
    fn to_date(
        &self,
        limit: Value,
        value: &Value,
        which: &str,
        property_path: Option<&str>,
    ) -> Result<Value, Error> {
        let Value::String(text) = &limit else {
            return Ok(limit);
        };
        let text = text.to_string_lossy();
        match convert_date(&text, value, self.clock.as_ref()) {
            Ok(date) => Ok(date),
            Err(error) => match unsupported(&error) {
                Some(error) => Err(error),
                None if property_path.is_some() => Ok(limit),
                None => Err(Error::new(
                    Class::ConstraintDefinition,
                    format!(
                        "The {which} value \"{text}\" could not be converted to a \"{}\" instance in the \"{}\" constraint.",
                        value.debug_type(),
                        Range::CLASS
                    ),
                )),
            },
        }
    }
}

/// `$value::createFromInterface(new DatePoint($text, null, $clock->now()))`
/// with a clock, else `new $value($text)`: `text` read as a date of the
/// class of the date `value`.
pub(crate) fn convert_date(
    text: &str,
    value: &Value,
    clock: Option<&SharedClock>,
) -> Result<Value, DateError> {
    let date = match clock {
        Some(clock) => DatePoint::new(text, None, Some(&clock.now())).map(DatePoint::into_inner)?,
        None => DateTimeImmutable::new(text, None)?,
    };
    let is_mutable =
        matches!(value, Value::Object(object) if object.downcast_ref::<DateTime>().is_some());
    Ok(if is_mutable {
        DateTime::object(date)
    } else {
        Value::new_object(date)
    })
}

/// The error for a date object that is not php-date's.
pub(crate) fn foreign_date(constraint: &str) -> Error {
    Error::php(Thrown::new(
        "Unsupported",
        format!("{constraint}: a date object that is not php-date's is not supported by this port"),
        0,
    ))
}

impl ConstraintValidatorInterface for RangeValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Range>(constraint)?;

        if value.is_null() {
            return Ok(());
        }

        let mut min = Self::get_limit(
            constraint.min_property_path.as_deref(),
            &constraint.min,
            context,
        )?;
        let mut max = Self::get_limit(
            constraint.max_property_path.as_deref(),
            &constraint.max,
            context,
        )?;

        let is_nan = matches!(value, Value::Float(f) if f.is_nan());
        if (!value_is_numeric(value) || is_nan) && !is_date_time(value) && !is_bc_math_number(value)
        {
            let message =
                if is_parsable_datetime_string(&min)? && is_parsable_datetime_string(&max)? {
                    &constraint.invalid_date_time_message
                } else {
                    &constraint.invalid_message
                };
            context
                .build_violation(message.as_str())?
                .set_parameter("{{ value }}", format_value(value, Format::PRETTY_DATE))
                .set_code(Range::INVALID_CHARACTERS_ERROR)
                .add_violation()?;
            return Ok(());
        }

        // Convert strings to DateTimes if comparing another DateTime
        // This allows to compare with any date/time value supported by
        // the DateTime constructor:
        // https://php.net/datetime.formats
        if is_date_time(value) {
            if date_of(value).is_none() {
                return Err(foreign_date("Range"));
            }
            min = self.to_date(min, value, "min", constraint.min_property_path.as_deref())?;
            max = self.to_date(max, value, "max", constraint.max_property_path.as_deref())?;
        }

        // Scalar limits are converted so that the comparison keeps its
        // arbitrary precision
        if is_bc_math_number(value) {
            min = to_bc_math_number(min);
            max = to_bc_math_number(max);
        }

        let format = Format::PRETTY_DATE | Format::OBJECT_TO_STRING;
        let has_lower_limit = !min.is_null();
        let has_upper_limit = !max.is_null();
        let too_low = has_lower_limit && is_greater_than(&min, value);
        let too_high = has_upper_limit && is_greater_than(value, &max);

        if has_lower_limit && has_upper_limit && (too_low || too_high) {
            let builder = context
                .build_violation(constraint.not_in_range_message.as_str())?
                .set_parameter("{{ value }}", format_value(value, format))
                .set_parameter("{{ min }}", format_value(&min, format))
                .set_parameter("{{ max }}", format_value(&max, format))
                .set_code(Range::NOT_IN_RANGE_ERROR);
            add_limit_paths(builder, constraint).add_violation()?;
            return Ok(());
        }

        if too_high {
            let builder = context
                .build_violation(constraint.max_message.as_str())?
                .set_parameter("{{ value }}", format_value(value, format))
                .set_parameter("{{ limit }}", format_value(&max, format))
                .set_code(Range::TOO_HIGH_ERROR);
            add_limit_paths(builder, constraint).add_violation()?;
            return Ok(());
        }

        if too_low {
            let builder = context
                .build_violation(constraint.min_message.as_str())?
                .set_parameter("{{ value }}", format_value(value, format))
                .set_parameter("{{ limit }}", format_value(&min, format))
                .set_code(Range::TOO_LOW_ERROR);
            add_limit_paths(builder, constraint).add_violation()?;
        }
        Ok(())
    }
}
