//! Port of Symfony\Component\Console\ArgumentResolver\ValueResolver\InputFileValueResolver.php:
//! an [`InputFile`] from the path a command input argument or option
//! gives.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console ArgumentResolver/ValueResolver/InputFileValueResolver.php

use php2rs_compatibility_tools::value::Value;

use super::value_resolver_interface::ValueResolverInterface;
use crate::attribute::argument::Argument;
use crate::attribute::option::Option as OptionAttribute;
use crate::attribute::reflection::reflection_member::ReflectionMember;
use crate::exception::Result;
use crate::input::file::input_file::{INPUT_FILE_CLASS, InputFile};
use crate::input::input::Input;

/// `null === $value || '' === $value`.
pub(crate) fn is_missing(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(text) => text.as_bytes().is_empty(),
        _ => false,
    }
}

/// `InputFileValueResolver`.
#[derive(Debug, Clone, Copy, Default)]
pub struct InputFileValueResolver;

impl InputFileValueResolver {
    /// `InputFileValueResolver::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Console\\ArgumentResolver\\ValueResolver\\InputFileValueResolver";

    /// `resolveValue()`.
    fn resolve_value(value: Value, member: &ReflectionMember<'_>) -> Result<Vec<Value>> {
        if is_missing(&value) {
            if member.is_nullable() {
                return Ok(vec![Value::Null]);
            }
            return Ok(Vec::new());
        }
        if InputFile::of(&value).is_some() {
            return Ok(vec![value]);
        }
        let path = value.to_php_string().unwrap_or_default();
        Ok(vec![InputFile::from_path(path.as_bytes())?.into_value()])
    }
}

impl ValueResolverInterface for InputFileValueResolver {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn resolve(
        &self,
        _argument_name: &str,
        input: &Input,
        member: &ReflectionMember<'_>,
    ) -> Result<Vec<Value>> {
        if member.get_type_name().is_none_or(|name| {
            !name
                .trim_start_matches('\\')
                .eq_ignore_ascii_case(INPUT_FILE_CLASS)
        }) {
            return Ok(Vec::new());
        }

        if let Some(argument) = Argument::try_from(member)? {
            return Self::resolve_value(input.get_argument(&argument.name)?, member);
        }

        if let Some(option) = OptionAttribute::try_from(member)? {
            return Self::resolve_value(input.get_option(&option.name)?, member);
        }

        Ok(Vec::new())
    }
}
