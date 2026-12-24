//! Port of Symfony\Component\Console\ArgumentResolver\ValueResolver\VariadicValueResolver.php:
//! the values of a variadic `#[Argument]` or `#[Option]` parameter.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console ArgumentResolver/ValueResolver/VariadicValueResolver.php

use php2rs_compatibility_tools::value::Value;

use super::value_resolver_interface::ValueResolverInterface;
use crate::attribute::argument::Argument;
use crate::attribute::option::Option as OptionAttribute;
use crate::attribute::reflection::reflection_member::ReflectionMember;
use crate::exception::{ConsoleError, Result};
use crate::input::input::Input;

/// `VariadicValueResolver`.
#[derive(Debug, Clone, Copy, Default)]
pub struct VariadicValueResolver;

impl VariadicValueResolver {
    /// `VariadicValueResolver::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Console\\ArgumentResolver\\ValueResolver\\VariadicValueResolver";
}

/// PHP's `\InvalidArgumentException`.
fn invalid_argument(message: String) -> ConsoleError {
    ConsoleError::Other {
        class: "InvalidArgumentException".to_owned(),
        message,
    }
}

impl ValueResolverInterface for VariadicValueResolver {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn resolve(
        &self,
        _argument_name: &str,
        input: &Input,
        member: &ReflectionMember<'_>,
    ) -> Result<Vec<Value>> {
        if !member.is_variadic() {
            return Ok(Vec::new());
        }

        if let Some(argument) = Argument::try_from(member)? {
            let values = input.get_argument(&argument.name)?;

            let Value::Array(values) = values else {
                return Err(invalid_argument(format!(
                    "The action argument \"...${0}\" is required to be an array, the input argument \"{0}\" contains a type of \"{1}\" instead.",
                    argument.name,
                    values.debug_type()
                )));
            };

            return Ok(values.values().cloned().collect());
        }

        if let Some(option) = OptionAttribute::try_from(member)? {
            let values = input.get_option(&option.name)?;

            let Value::Array(values) = values else {
                return Err(invalid_argument(format!(
                    "The action argument \"...${0}\" is required to be an array, the input option \"--{0}\" contains a type of \"{1}\" instead.",
                    option.name,
                    values.debug_type()
                )));
            };

            return Ok(values.values().cloned().collect());
        }

        Ok(Vec::new())
    }
}
