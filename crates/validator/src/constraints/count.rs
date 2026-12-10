//! Port of Symfony\Component\Validator\Constraints\Count.php and
//! CountValidator.php: the number of elements of an array or a
//! `\Countable` is in range, or a multiple of `divisibleBy`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Count.php Constraints/CountValidator.php

use std::sync::Arc;

use php_value::compare::loose_equals;
use php_value::{PhpArray, Thrown, Value, ops};

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::ConstraintValidatorInterface;
use crate::constraints::abstract_comparison::ComparisonOptions;
use crate::constraints::divisible_by::DivisibleBy;
use crate::constraints::{ClassName, Common, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};
use crate::groups::Groups;
use crate::validator::Constraints;

/// The named arguments of `new Count(...)`.
#[derive(Debug, Clone, Default)]
pub struct CountOptions {
    pub exactly: Option<i64>,
    pub min: Option<i64>,
    pub max: Option<i64>,
    pub divisible_by: Option<i64>,
    pub exact_message: Option<String>,
    pub min_message: Option<String>,
    pub max_message: Option<String>,
    pub divisible_by_message: Option<String>,
    pub common: Common,
}

/// `Count`.
#[derive(Debug, Clone, PartialEq)]
pub struct Count {
    pub base: ConstraintBase,
    pub min_message: String,
    pub max_message: String,
    pub exact_message: String,
    pub divisible_by_message: String,
    pub min: Option<i64>,
    pub max: Option<i64>,
    pub divisible_by: Option<i64>,
}

impl Count {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Count";
    pub const TOO_FEW_ERROR: &'static str = "bef8e338-6ae5-4caf-b8e2-50e7b0579e69";
    pub const TOO_MANY_ERROR: &'static str = "756b1212-697c-468d-a9ad-50dd783bb169";
    pub const NOT_EQUAL_COUNT_ERROR: &'static str = "9fe5d43f-3784-4ece-a0e1-473fc02dadbc";
    pub const NOT_DIVISIBLE_BY_ERROR: &'static str = DivisibleBy::NOT_DIVISIBLE_BY;
    const ERROR_NAMES: &'static [(&'static str, &'static str)] = &[
        (Self::TOO_FEW_ERROR, "TOO_FEW_ERROR"),
        (Self::TOO_MANY_ERROR, "TOO_MANY_ERROR"),
        (Self::NOT_EQUAL_COUNT_ERROR, "NOT_EQUAL_COUNT_ERROR"),
        (Self::NOT_DIVISIBLE_BY_ERROR, "NOT_DIVISIBLE_BY_ERROR"),
    ];

    /// `new Count(...)`.
    pub fn new(options: CountOptions) -> Result<Self, Error> {
        let (mut min, mut max) = (options.min, options.max);
        if options.exactly.is_some() && min.is_none() && max.is_none() {
            (min, max) = (options.exactly, options.exactly);
        }
        let constraint = Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            min_message: options.min_message.unwrap_or_else(|| {
                "This collection should contain {{ limit }} element or more.|This collection should contain {{ limit }} elements or more.".to_owned()
            }),
            max_message: options.max_message.unwrap_or_else(|| {
                "This collection should contain {{ limit }} element or less.|This collection should contain {{ limit }} elements or less.".to_owned()
            }),
            exact_message: options.exact_message.unwrap_or_else(|| {
                "This collection should contain exactly {{ limit }} element.|This collection should contain exactly {{ limit }} elements.".to_owned()
            }),
            divisible_by_message: options.divisible_by_message.unwrap_or_else(|| {
                "The number of elements in this collection should be a multiple of {{ compared_value }}.".to_owned()
            }),
            min,
            max,
            divisible_by: options.divisible_by,
        };

        if constraint.min.is_none() && constraint.max.is_none() && constraint.divisible_by.is_none()
        {
            return Err(Error::new(
                Class::MissingOptions(["min", "max", "divisibleBy"].map(str::to_owned).to_vec()),
                format!(
                    "Either option \"min\", \"max\" or \"divisibleBy\" must be given for constraint \"{}\".",
                    Self::CLASS
                ),
            ));
        }
        Ok(constraint)
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let int = |value: Option<i64>| value.map_or(Value::Null, Value::Int);
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("minMessage", Value::from(self.min_message.as_str()));
        properties.insert("maxMessage", Value::from(self.max_message.as_str()));
        properties.insert("exactMessage", Value::from(self.exact_message.as_str()));
        properties.insert(
            "divisibleByMessage",
            Value::from(self.divisible_by_message.as_str()),
        );
        properties.insert("min", int(self.min));
        properties.insert("max", int(self.max));
        properties.insert("divisibleBy", int(self.divisible_by));
        properties
    }
}

impl ClassName for Count {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Count {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// `count($value)` of an array or a `\Countable`; `None` for another
/// value.
pub fn php_count(value: &Value) -> Result<Option<i64>, Error> {
    match value {
        Value::Array(array) => Ok(Some(i64::try_from(array.len()).unwrap_or(i64::MAX))),
        Value::Object(object) if object.instance_of("Countable") => {
            if let Some(count) = object.php_count() {
                return count.map(Some).map_err(Error::php);
            }
            match object.call_method("count", &[]) {
                Some(count) => Ok(Some(ops::to_int(&count.map_err(Error::php)?))),
                None => Err(Error::php(Thrown::new(
                    "Unsupported",
                    format!("count(): {} has no count() method", object.class()),
                    0,
                ))),
            }
        }
        _ => Ok(None),
    }
}

/// `CountValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CountValidator;

impl ConstraintValidatorInterface for CountValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Count>(constraint)?;

        if value.is_null() {
            return Ok(());
        }

        let Some(count) = php_count(value)? else {
            return Err(Error::unexpected_value(value, "array|\\Countable"));
        };

        // `$constraint->min == $constraint->max`: PHP's `==`, so null
        // equals 0 too.
        let int = |value: Option<i64>| value.map_or(Value::Null, Value::Int);
        let exactly_option_enabled = loose_equals(&int(constraint.min), &int(constraint.max));

        if let Some(max) = constraint.max
            && count > max
        {
            context
                .build_violation(if exactly_option_enabled {
                    constraint.exact_message.as_str()
                } else {
                    constraint.max_message.as_str()
                })?
                .set_parameter("{{ count }}", Value::Int(count))
                .set_parameter("{{ limit }}", Value::Int(max))
                .set_invalid_value(value.clone())
                .set_plural(max)
                .set_code(if exactly_option_enabled {
                    Count::NOT_EQUAL_COUNT_ERROR
                } else {
                    Count::TOO_MANY_ERROR
                })
                .add_violation()?;
            return Ok(());
        }

        if let Some(min) = constraint.min
            && count < min
        {
            context
                .build_violation(if exactly_option_enabled {
                    constraint.exact_message.as_str()
                } else {
                    constraint.min_message.as_str()
                })?
                .set_parameter("{{ count }}", Value::Int(count))
                .set_parameter("{{ limit }}", Value::Int(min))
                .set_invalid_value(value.clone())
                .set_plural(min)
                .set_code(if exactly_option_enabled {
                    Count::NOT_EQUAL_COUNT_ERROR
                } else {
                    Count::TOO_FEW_ERROR
                })
                .add_violation()?;
            return Ok(());
        }

        if let Some(divisible_by) = constraint.divisible_by {
            let divisible_by = DivisibleBy::new(ComparisonOptions {
                value: Value::Int(divisible_by),
                message: Some(constraint.divisible_by_message.clone()),
                ..ComparisonOptions::default()
            })?;
            let group = context.get_group().map(Groups::from);
            let validator = context.get_validator();
            validator.in_context(context).validate(
                &Value::Int(count),
                Some(Constraints::List(vec![Arc::new(divisible_by)])),
                group,
            )?;
        }
        Ok(())
    }
}
