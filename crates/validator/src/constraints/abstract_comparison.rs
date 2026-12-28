//! Port of Symfony\Component\Validator\Constraints\AbstractComparison.php,
//! AbstractComparisonValidator.php and ZeroComparisonConstraintTrait.php:
//! a constraint that compares the value with a fixed `value` or with the
//! value at `propertyPath` of the validated object.
//!
//! Each comparison constraint is a struct made by [`comparison_constraint`]
//! (or [`zero_comparison_constraint`] for the ones that compare with 0),
//! and each validator by [`comparison_validator`], with its own
//! `compareValues()` as a function.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/AbstractComparison.php Constraints/AbstractComparisonValidator.php Constraints/ZeroComparisonConstraintTrait.php

use php2rs_compatibility_tools::date::object::date_of;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_clock::SharedClock;

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::{Format, format_type_of, format_value};
use crate::constraints::bc_math_number::{is_bc_math_number, to_bc_math_number};
use crate::constraints::range::{convert_date, foreign_date, is_date_time, unsupported};
use crate::constraints::{Common, property_path_value};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};

/// `AbstractComparison::class`.
pub const CLASS: &str = "Symfony\\Component\\Validator\\Constraints\\AbstractComparison";

/// The named arguments of `new LessThan(...)` and the other comparison
/// constraints.
#[derive(Debug, Clone, Default)]
pub struct ComparisonOptions {
    pub value: Value,
    pub property_path: Option<String>,
    pub message: Option<String>,
    pub common: Common,
}

/// The named arguments of `new Positive(...)` and the other constraints
/// that use `ZeroComparisonConstraintTrait` (their `value` is always 0).
#[derive(Debug, Clone, Default)]
pub struct ZeroComparisonOptions {
    pub message: Option<String>,
    pub common: Common,
}

/// The `AbstractComparison` properties of a comparison constraint.
#[derive(Debug, Clone, Copy)]
pub struct ComparisonRef<'a> {
    pub message: &'a str,
    pub value: &'a Value,
    pub property_path: Option<&'a str>,
}

/// The checks of `AbstractComparison::__construct()`.
pub fn check(class: &str, value: &Value, property_path: Option<&str>) -> Result<(), Error> {
    if value.is_null() && property_path.is_none() {
        return Err(Error::new(
            Class::ConstraintDefinition,
            format!(
                "The \"{class}\" constraint requires either the \"value\" or \"propertyPath\" option to be set."
            ),
        ));
    }
    if !value.is_null() && property_path.is_some() {
        return Err(Error::new(
            Class::ConstraintDefinition,
            format!(
                "The \"{class}\" constraint requires only one of the \"value\" or \"propertyPath\" options to be set, not both."
            ),
        ));
    }
    Ok(())
}

/// `(array) $constraint` of a comparison constraint.
pub fn php_properties(base: &ConstraintBase, comparison: ComparisonRef<'_>) -> PhpArray {
    let mut properties = PhpArray::new();
    base.properties(&mut properties);
    properties.insert("message", Value::from(comparison.message));
    properties.insert("value", comparison.value.clone());
    properties.insert(
        "propertyPath",
        comparison.property_path.map_or(Value::Null, Value::from),
    );
    properties
}

/// `$path` is truthy: PHP's `if ($path = $constraint->propertyPath)`.
fn is_truthy_path(path: &str) -> bool {
    !path.is_empty() && path != "0"
}

/// `AbstractComparisonValidator::validate()`, with the validator's
/// `compareValues()` and `getErrorCode()`.
pub fn validate(
    value: &Value,
    constraint: &dyn Constraint,
    context: &mut ExecutionContext,
    clock: Option<&SharedClock>,
    compare_values: fn(&Value, &Value) -> Result<bool, Error>,
    error_code: &str,
) -> Result<(), Error> {
    let Some(comparison) = constraint.abstract_comparison() else {
        return Err(Error::unexpected_constraint(constraint.class(), CLASS));
    };

    if value.is_null() {
        return Ok(());
    }

    let path = comparison.property_path;
    let mut compared_value = match path.filter(|path| is_truthy_path(path)) {
        Some(path) => match property_path_value(context, path, constraint.class())? {
            Some(compared_value) => compared_value,
            None => return Ok(()),
        },
        None => comparison.value.clone(),
    };

    // Convert strings to date-time objects if comparing to another
    // date-time object. This allows to compare with any date/time value
    // supported by date-time constructors:
    // https://php.net/datetime.formats
    if let Value::String(text) = &compared_value
        && is_date_time(value)
    {
        if date_of(value).is_none() {
            return Err(foreign_date(constraint.class()));
        }
        let text = text.to_string_lossy();
        match convert_date(&text, value, clock) {
            Ok(date) => compared_value = date,
            Err(error) => {
                if let Some(error) = unsupported(&error) {
                    return Err(error);
                }
                // A text read from the object is data, not a definition.
                if !path.is_some_and(is_truthy_path) {
                    return Err(Error::new(
                        Class::ConstraintDefinition,
                        format!(
                            "The compared value \"{text}\" could not be converted to a \"{}\" instance in the \"{}\" constraint.",
                            value.debug_type(),
                            constraint.class()
                        ),
                    ));
                }
            }
        }
    }

    // The compared value is converted so that the comparison keeps its
    // arbitrary precision, and so that the violation message renders it
    // without quotes
    if is_bc_math_number(value) {
        compared_value = to_bc_math_number(compared_value);
    }

    if !compare_values(value, &compared_value)? {
        let format = Format::OBJECT_TO_STRING | Format::PRETTY_DATE;
        let mut builder = context
            .build_violation(comparison.message)?
            .set_parameter("{{ value }}", format_value(value, format))
            .set_parameter(
                "{{ compared_value }}",
                format_value(&compared_value, format),
            )
            .set_parameter(
                "{{ compared_value_type }}",
                format_type_of(&compared_value).as_str(),
            )
            .set_code(error_code);

        if let Some(path) = path {
            builder = builder.set_parameter("{{ compared_value_path }}", path);
        }

        builder.add_violation()?;
    }
    Ok(())
}

/// A comparison constraint: `class $name extends AbstractComparison`
/// with its `ERROR_NAMES` and default `$message`.
macro_rules! comparison_constraint {
    (
        $(#[$doc:meta])*
        $name:ident, $class:literal, $message:literal,
        errors [$($code_name:ident = $code:literal),* $(,)?]
    ) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq)]
        pub struct $name {
            pub base: $crate::constraint::ConstraintBase,
            pub message: String,
            pub value: ::php2rs_compatibility_tools::value::Value,
            pub property_path: Option<String>,
        }

        impl $name {
            pub const CLASS: &'static str = $class;
            $(pub const $code_name: &'static str = $code;)*
            const ERROR_NAMES: &'static [(&'static str, &'static str)] =
                &[$(($code, stringify!($code_name))),*];

            /// `new $name(...)`.
            pub fn new(
                options: $crate::constraints::abstract_comparison::ComparisonOptions,
            ) -> Result<Self, $crate::exception::Error> {
                $crate::constraints::abstract_comparison::check(
                    Self::CLASS,
                    &options.value,
                    options.property_path.as_deref(),
                )?;
                Ok(Self {
                    base: $crate::constraint::ConstraintBase::new(
                        options.common.groups,
                        options.common.payload,
                    ),
                    message: options.message.unwrap_or_else(|| $message.to_owned()),
                    value: options.value,
                    property_path: options.property_path,
                })
            }

            fn comparison(&self) -> $crate::constraints::abstract_comparison::ComparisonRef<'_> {
                $crate::constraints::abstract_comparison::ComparisonRef {
                    message: &self.message,
                    value: &self.value,
                    property_path: self.property_path.as_deref(),
                }
            }

            /// `(array) $constraint`.
            pub fn php_properties(&self) -> ::php2rs_compatibility_tools::value::PhpArray {
                $crate::constraints::abstract_comparison::php_properties(
                    &self.base,
                    self.comparison(),
                )
            }
        }

        impl $crate::constraints::ClassName for $name {
            const NAME: &'static str = Self::CLASS;
        }

        $crate::constraint!($name, extends [$crate::constraints::abstract_comparison::CLASS] {
            fn error_names(&self) -> &'static [(&'static str, &'static str)] {
                Self::ERROR_NAMES
            }

            fn abstract_comparison(
                &self,
            ) -> Option<$crate::constraints::abstract_comparison::ComparisonRef<'_>> {
                Some(self.comparison())
            }
        });
    };
}

pub(crate) use comparison_constraint;

/// A constraint that compares with 0: `class $name extends $parent` with
/// `use ZeroComparisonConstraintTrait`, validated by the parent's
/// validator.
macro_rules! zero_comparison_constraint {
    ($(#[$doc:meta])* $name:ident, $class:literal, $message:literal, extends $parent:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq)]
        pub struct $name {
            pub base: $crate::constraint::ConstraintBase,
            pub message: String,
            pub value: ::php2rs_compatibility_tools::value::Value,
            pub property_path: Option<String>,
        }

        impl $name {
            pub const CLASS: &'static str = $class;

            /// `new $name(...)`: `parent::__construct(0, null, $message,
            /// $groups, $payload)`.
            pub fn new(
                options: $crate::constraints::abstract_comparison::ZeroComparisonOptions,
            ) -> Self {
                Self {
                    base: $crate::constraint::ConstraintBase::new(
                        options.common.groups,
                        options.common.payload,
                    ),
                    message: options.message.unwrap_or_else(|| $message.to_owned()),
                    value: ::php2rs_compatibility_tools::value::Value::Int(0),
                    property_path: None,
                }
            }

            fn comparison(&self) -> $crate::constraints::abstract_comparison::ComparisonRef<'_> {
                $crate::constraints::abstract_comparison::ComparisonRef {
                    message: &self.message,
                    value: &self.value,
                    property_path: self.property_path.as_deref(),
                }
            }

            /// `(array) $constraint`.
            pub fn php_properties(&self) -> ::php2rs_compatibility_tools::value::PhpArray {
                $crate::constraints::abstract_comparison::php_properties(
                    &self.base,
                    self.comparison(),
                )
            }
        }

        impl $crate::constraints::ClassName for $name {
            const NAME: &'static str = Self::CLASS;
        }

        $crate::constraint!($name, extends [
            $parent::CLASS,
            $crate::constraints::abstract_comparison::CLASS
        ] {
            /// `parent::class.'Validator'`.
            fn validated_by(&self) -> String {
                format!("{}Validator", $parent::CLASS)
            }

            fn error_names(&self) -> &'static [(&'static str, &'static str)] {
                $parent::ERROR_NAMES
            }

            fn abstract_comparison(
                &self,
            ) -> Option<$crate::constraints::abstract_comparison::ComparisonRef<'_>> {
                Some(self.comparison())
            }
        });
    };
}

pub(crate) use zero_comparison_constraint;

/// A validator that extends `AbstractComparisonValidator`:
/// `new $name(null, $clock)`. The property accessor is always
/// `PropertyAccess::createPropertyAccessor()`.
macro_rules! comparison_validator {
    ($(#[$doc:meta])* $name:ident, $code:expr, $compare_values:expr) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Default)]
        pub struct $name {
            clock: Option<::symfony_clock::SharedClock>,
        }

        impl $name {
            /// `new $name(null, $clock)`.
            pub fn with_clock(clock: ::symfony_clock::SharedClock) -> Self {
                Self { clock: Some(clock) }
            }
        }

        impl $crate::constraint_validator::ConstraintValidatorInterface for $name {
            fn validate(
                &self,
                value: &::php2rs_compatibility_tools::value::Value,
                constraint: &dyn $crate::constraint::Constraint,
                context: &mut $crate::context::execution_context::ExecutionContext,
            ) -> Result<(), $crate::exception::Error> {
                $crate::constraints::abstract_comparison::validate(
                    value,
                    constraint,
                    context,
                    self.clock.as_ref(),
                    $compare_values,
                    $code,
                )
            }
        }
    };
}

pub(crate) use comparison_validator;
