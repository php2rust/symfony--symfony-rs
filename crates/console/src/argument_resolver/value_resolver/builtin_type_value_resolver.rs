//! Port of Symfony\Component\Console\ArgumentResolver\ValueResolver\BuiltinTypeValueResolver.php:
//! the value of an `#[Argument]` or `#[Option]` parameter of a built-in
//! type (`string`, `bool`, `int`, `float`, `array`, or an allowed union).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console ArgumentResolver/ValueResolver/BuiltinTypeValueResolver.php

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::filter::{
    FILTER_NULL_ON_FAILURE, FILTER_VALIDATE_BOOL, filter_var,
};
use php2rs_compatibility_tools::value::numeric::is_numeric;

use super::value_resolver_interface::ValueResolverInterface;
use crate::attribute::argument::Argument;
use crate::attribute::option::{ALLOWED_UNION_TYPES, Option as OptionAttribute};
use crate::attribute::reflection::reflection_member::ReflectionMember;
use crate::exception::{ConsoleError, Result};
use crate::input::input::Input;

/// `BuiltinTypeValueResolver::BUILTIN_TYPES`.
const BUILTIN_TYPES: [&str; 5] = ["string", "bool", "int", "float", "array"];

/// `BuiltinTypeValueResolver`.
#[derive(Debug, Clone, Copy, Default)]
pub struct BuiltinTypeValueResolver;

impl BuiltinTypeValueResolver {
    /// `BuiltinTypeValueResolver::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Console\\ArgumentResolver\\ValueResolver\\BuiltinTypeValueResolver";
}

/// `\is_string($value) && (('int' === $typeName && null ===
/// Argument::toInt($value)) || ('float' === $typeName &&
/// !is_numeric($value)))`: the text of such a value.
fn is_not_numeric_for(type_name: &str, value: &Value) -> Option<String> {
    let Value::String(string) = value else {
        return None;
    };
    let is_invalid = match type_name {
        "int" => Argument::to_int(string.as_bytes()).is_none(),
        "float" => !is_numeric(string.as_bytes()),
        _ => false,
    };
    is_invalid.then(|| string.to_string_lossy().into_owned())
}

/// Whether the type is one of the built-in ones the resolver takes.
pub(crate) fn is_builtin_type(type_name: &str) -> bool {
    BUILTIN_TYPES.contains(&type_name)
}

/// `InvalidArgumentException::fromInvalidType($name, $value, $type)`.
pub(crate) fn invalid_argument_type(name: &str, value: &str, type_name: &str) -> ConsoleError {
    ConsoleError::InvalidArgument(format!(
        "The value \"{value}\" is not valid for the \"{name}\" argument. Expected a value of type \"{type_name}\"."
    ))
}

/// `InvalidOptionException::fromInvalidType($name, $value, $type)`.
pub(crate) fn invalid_option_type(name: &str, value: &str, type_name: &str) -> ConsoleError {
    ConsoleError::InvalidOption(format!(
        "The value \"{value}\" is not valid for the \"{name}\" option. Expected a value of type \"{type_name}\"."
    ))
}

impl BuiltinTypeValueResolver {
    /// `resolveOption($option, $input)`.
    pub(crate) fn resolve_option(option: &OptionAttribute, input: &Input) -> Result<Value> {
        let value = input.get_option(&option.name)?;

        if value.is_null() && ALLOWED_UNION_TYPES.contains(&option.type_name.as_str()) {
            return Ok(Value::Bool(true));
        }

        let expected_type = match option.type_name.as_str() {
            "int" | "bool|int" => "int",
            "float" | "bool|float" => "float",
            _ => "",
        };

        if let Some(value) = is_not_numeric_for(expected_type, &value) {
            return Err(invalid_option_type(&option.name, &value, expected_type));
        }

        if option.type_name == "array"
            && option.allow_null
            && matches!(&value, Value::Array(array) if array.is_empty())
        {
            return Ok(Value::Null);
        }

        if option.type_name == "bool" {
            if option.allow_null && value.is_null() {
                return Ok(Value::Null);
            }

            return Ok(if value.is_null() {
                option.default.clone()
            } else {
                value
            });
        }

        Ok(value)
    }
}

impl ValueResolverInterface for BuiltinTypeValueResolver {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn resolve(
        &self,
        _argument_name: &str,
        input: &Input,
        member: &ReflectionMember<'_>,
    ) -> Result<Vec<Value>> {
        if member.is_variadic() {
            return Ok(Vec::new());
        }

        if let Some(argument) = Argument::try_from(member)? {
            if !BUILTIN_TYPES.contains(&argument.type_name.as_str()) {
                return Ok(Vec::new());
            }

            let value = input.get_argument(&argument.name)?;

            if argument.type_name == "bool"
                && let Value::String(text) = &value
            {
                let flags = Value::Int(FILTER_NULL_ON_FAILURE);
                return match filter_var(&value, FILTER_VALIDATE_BOOL, &flags) {
                    Ok(valid) if !valid.is_null() => Ok(vec![valid]),
                    _ => Err(invalid_argument_type(
                        &argument.name,
                        &text.to_string_lossy(),
                        "bool",
                    )),
                };
            }

            if let Some(value) = is_not_numeric_for(&argument.type_name, &value) {
                return Err(invalid_argument_type(
                    &argument.name,
                    &value,
                    &argument.type_name,
                ));
            }

            return Ok(vec![value]);
        }

        if let Some(option) = OptionAttribute::try_from(member)? {
            if !BUILTIN_TYPES.contains(&option.type_name.as_str())
                && !ALLOWED_UNION_TYPES.contains(&option.type_name.as_str())
            {
                return Ok(Vec::new());
            }

            return Ok(vec![Self::resolve_option(&option, input)?]);
        }

        Ok(Vec::new())
    }
}
