//! Port of Symfony\Component\Console\ArgumentResolver\ValueResolver\BackedEnumValueResolver.php:
//! the case of a backed enum named by an `#[Argument]` or `#[Option]`.
//!
//! The enums are the ones declared with [`crate::php::register_enum`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console ArgumentResolver/ValueResolver/BackedEnumValueResolver.php

use php2rs_compatibility_tools::value as php_value;
use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::object::{EnumCase, backed_enum_from};

use super::value_resolver_interface::ValueResolverInterface;
use crate::attribute::argument::Argument;
use crate::attribute::option::Option as OptionAttribute;
use crate::attribute::reflection::reflection_member::ReflectionMember;
use crate::exception::{ConsoleError, Result};
use crate::input::SuggestedValues;
use crate::input::input::Input;

/// `BackedEnumValueResolver`.
#[derive(Debug, Clone, Copy, Default)]
pub struct BackedEnumValueResolver;

impl BackedEnumValueResolver {
    /// `BackedEnumValueResolver::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Console\\ArgumentResolver\\ValueResolver\\BackedEnumValueResolver";
}

/// `' Supported values are "%s".'` of `fromEnumValue()`, for an array.
fn supported_values(suggested_values: &SuggestedValues) -> String {
    match suggested_values {
        SuggestedValues::Closure(_) => String::new(),
        SuggestedValues::None => " Supported values are \"\".".to_owned(),
        SuggestedValues::List(values) => format!(
            " Supported values are \"{}\".",
            values
                .iter()
                .map(|v| {
                    v.to_php_string()
                        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
                })
                .collect::<Vec<_>>()
                .join("\", \"")
        ),
    }
}

/// `InvalidArgumentException::fromEnumValue($name, $value, $suggestedValues)`.
pub(crate) fn invalid_argument_enum(
    name: &str,
    value: &str,
    suggested_values: &SuggestedValues,
) -> ConsoleError {
    ConsoleError::InvalidArgument(format!(
        "The value \"{value}\" is not valid for the \"{name}\" argument.{}",
        supported_values(suggested_values)
    ))
}

/// `InvalidOptionException::fromEnumValue($name, $value, $suggestedValues)`.
pub(crate) fn invalid_option_enum(
    name: &str,
    value: &str,
    suggested_values: &SuggestedValues,
) -> ConsoleError {
    ConsoleError::InvalidOption(format!(
        "The value \"{value}\" is not valid for the \"{name}\" option.{}",
        supported_values(suggested_values)
    ))
}

/// `(array) $value`.
fn to_list(value: Value) -> Vec<Value> {
    match value {
        Value::Null => Vec::new(),
        Value::Array(array) => array.values().cloned().collect(),
        other => vec![other],
    }
}

/// `resolveArgument()` and `resolveOption()`: `$value` as a case of
/// `$typeName`, or the exception `invalid` makes of the value's text.
fn resolve_case(
    type_name: &str,
    value: Value,
    invalid: &dyn Fn(&str) -> ConsoleError,
) -> Result<Value> {
    if value.is_null() {
        return Ok(Value::Null);
    }

    if let Value::Object(object) = &value
        && object.instance_of(type_name)
    {
        return Ok(value);
    }

    let text = match &value {
        Value::String(s) => s.to_string_lossy().into_owned(),
        Value::Int(i) => i.to_string(),
        other => return Err(invalid(&other.debug_type())),
    };

    // $typeName::tryFrom($value)
    let cases: Vec<php_value::Object> = crate::php::enum_cases(type_name)
        .unwrap_or_default()
        .into_iter()
        .map(EnumCase::object)
        .collect();
    match backed_enum_from(type_name, &cases, &value) {
        Some(Ok(case)) => Ok(Value::Object(case)),
        Some(Err(php_value::object::EnumFromError::TypeError(message))) => Err(
            ConsoleError::Thrown(php_value::Thrown::new("TypeError", message, 0)),
        ),
        _ => Err(invalid(&text)),
    }
}

impl ValueResolverInterface for BackedEnumValueResolver {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn resolve(
        &self,
        _argument_name: &str,
        input: &Input,
        member: &ReflectionMember<'_>,
    ) -> Result<Vec<Value>> {
        if let Some(argument) = Argument::try_from(member)? {
            if !crate::php::is_backed_enum(&argument.type_name) {
                return Ok(Vec::new());
            }

            let value = input.get_argument(&argument.name)?;
            let invalid = |value: &str| {
                invalid_argument_enum(&argument.name, value, &argument.suggested_values)
            };

            return if member.is_variadic() {
                to_list(value)
                    .into_iter()
                    .map(|value| resolve_case(&argument.type_name, value, &invalid))
                    .collect()
            } else {
                Ok(vec![resolve_case(&argument.type_name, value, &invalid)?])
            };
        }

        if let Some(option) = OptionAttribute::try_from(member)? {
            if !crate::php::is_backed_enum(&option.type_name) {
                return Ok(Vec::new());
            }

            let value = input.get_option(&option.name)?;
            let invalid =
                |value: &str| invalid_option_enum(&option.name, value, &option.suggested_values);

            return if member.is_variadic() {
                to_list(value)
                    .into_iter()
                    .map(|value| resolve_case(&option.type_name, value, &invalid))
                    .collect()
            } else {
                Ok(vec![resolve_case(&option.type_name, value, &invalid)?])
            };
        }

        Ok(Vec::new())
    }
}
