//! Port of Symfony\Component\Validator\Constraints\Time.php and
//! TimeValidator.php: an `H:i:s` (or `H:i`) time that exists.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Time.php Constraints/TimeValidator.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::{ClassName, Common, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;

/// The named arguments of `new Time(...)`.
#[derive(Debug, Clone, Default)]
pub struct TimeOptions {
    pub message: Option<String>,
    pub with_seconds: Option<bool>,
    pub common: Common,
}

/// `Time`.
#[derive(Debug, Clone, PartialEq)]
pub struct Time {
    pub base: ConstraintBase,
    pub with_seconds: bool,
    pub message: String,
}

impl Time {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Time";

    pub const INVALID_FORMAT_ERROR: &'static str = "9d27b2bb-f755-4fbf-b725-39b1edbdebdf";
    pub const INVALID_TIME_ERROR: &'static str = "8532f9e1-84b2-4d67-8989-0818bc38533b";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] = &[
        (Self::INVALID_FORMAT_ERROR, "INVALID_FORMAT_ERROR"),
        (Self::INVALID_TIME_ERROR, "INVALID_TIME_ERROR"),
    ];

    /// `new Time(...)`.
    pub fn new(options: TimeOptions) -> Self {
        Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            with_seconds: options.with_seconds.unwrap_or(true),
            message: options
                .message
                .unwrap_or_else(|| "This value is not a valid time.".to_owned()),
        }
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("withSeconds", Value::Bool(self.with_seconds));
        properties.insert("message", Value::from(self.message.as_str()));
        properties
    }
}

impl ClassName for Time {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Time {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// `TimeValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct TimeValidator;

impl TimeValidator {
    /// `PATTERN`.
    pub const PATTERN: &'static str = r"/^(\d{2}):(\d{2}):(\d{2})$/D";
    /// `PATTERN_WITHOUT_SECONDS`.
    pub const PATTERN_WITHOUT_SECONDS: &'static str = r"/^(\d{2}):(\d{2})$/D";

    /// `checkTime()`.
    pub fn check_time(hour: i64, minute: i64, second: i64) -> bool {
        (0..24).contains(&hour) && (0..60).contains(&minute) && (0..60).contains(&second)
    }

    /// `preg_match($pattern, $value, $matches)`: two-digit fields split by
    /// `:`, three of them or two. The patterns are plain enough to read
    /// without a regex engine.
    fn parse(value: &[u8], with_seconds: bool) -> Option<Vec<i64>> {
        let fields = if with_seconds { 3 } else { 2 };
        if value.len() != fields * 3 - 1 {
            return None;
        }
        value
            .chunks(3)
            .map(|field| match *field {
                [a, b] | [a, b, b':'] if a.is_ascii_digit() && b.is_ascii_digit() => {
                    Some(i64::from(a - b'0') * 10 + i64::from(b - b'0'))
                }
                _ => None,
            })
            .collect()
    }
}

impl ConstraintValidatorInterface for TimeValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Time>(constraint)?;

        if value.is_null() || matches!(value, Value::String(s) if s.is_empty()) {
            return Ok(());
        }

        if !value.is_scalar_or_stringable() {
            return Err(Error::unexpected_value(value, "string"));
        }

        let value = value
            .to_php_string_or_stringable()
            .unwrap_or_else(|| PhpString::from(""));

        let code = match Self::parse(value.as_bytes(), constraint.with_seconds).as_deref() {
            Some([hour, minute, rest @ ..]) => {
                if Self::check_time(*hour, *minute, rest.first().copied().unwrap_or(0)) {
                    return Ok(());
                }
                Time::INVALID_TIME_ERROR
            }
            // `parse()` gives two or three fields.
            None | Some(_) => Time::INVALID_FORMAT_ERROR,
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
