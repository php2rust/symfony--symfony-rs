//! Port of Symfony\Component\Console\ArgumentResolver\ValueResolver\BackedEnumValueResolver.php:
//! the case of a backed enum named by an `#[Argument]` or `#[Option]`.
//!
//! The enums are the ones declared with [`crate::php::register_enum`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console ArgumentResolver/ValueResolver/BackedEnumValueResolver.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::value_resolver_interface::ValueResolverInterface;
use crate::attribute::argument::{Argument, backed_enum_class};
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
pub(crate) fn to_list(value: Value) -> Vec<Value> {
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

    Argument::resolve_backed_enum(type_name, &value).ok_or_else(|| invalid(&text))
}

/// The value of a member: one case, one per value of a variadic member, or
/// the list of an array member.
fn resolve_cases(
    type_name: &str,
    class: &str,
    value: Value,
    member: &ReflectionMember<'_>,
    invalid: &dyn Fn(&str) -> ConsoleError,
) -> Result<Vec<Value>> {
    let resolve = |value| resolve_case(class, value, invalid);

    if member.is_variadic() {
        return to_list(value).into_iter().map(resolve).collect();
    }

    if type_name == "array" && !value.is_null() {
        let cases: Result<Vec<Value>> = to_list(value).into_iter().map(resolve).collect();
        return Ok(vec![Value::Array(PhpArray::list(cases?))]);
    }

    Ok(vec![resolve(value)?])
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
            let Some(class) = backed_enum_class(&argument.type_name, member) else {
                return Ok(Vec::new());
            };

            let value = input.get_argument(&argument.name)?;
            let invalid = |value: &str| {
                invalid_argument_enum(&argument.name, value, &argument.suggested_values)
            };
            return resolve_cases(&argument.type_name, &class, value, member, &invalid);
        }

        if let Some(option) = OptionAttribute::try_from(member)? {
            let Some(class) = backed_enum_class(&option.type_name, member) else {
                return Ok(Vec::new());
            };

            let value = input.get_option(&option.name)?;
            if option.type_name == "array"
                && option.allow_null
                && value.as_array().is_some_and(PhpArray::is_empty)
            {
                return Ok(vec![Value::Null]);
            }

            let invalid =
                |value: &str| invalid_option_enum(&option.name, value, &option.suggested_values);
            return resolve_cases(&option.type_name, &class, value, member, &invalid);
        }

        Ok(Vec::new())
    }
}
