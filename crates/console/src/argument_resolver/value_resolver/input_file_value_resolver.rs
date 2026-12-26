//! Port of Symfony\Component\Console\ArgumentResolver\ValueResolver\InputFileValueResolver.php:
//! an [`InputFile`] from the path a command input argument or option
//! gives.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console ArgumentResolver/ValueResolver/InputFileValueResolver.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::backed_enum_value_resolver::to_list;
use super::value_resolver_interface::ValueResolverInterface;
use crate::attribute::argument::Argument;
use crate::attribute::option::Option as OptionAttribute;
use crate::attribute::reflection::reflection_member::ReflectionMember;
use crate::exception::Result;
use crate::input::file::input_file::InputFile;
use crate::input::file::input_file_type::{is_input_file, is_input_file_collection};
use crate::input::input::Input;

/// `null === $value || '' === $value`.
pub(crate) fn is_missing(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(text) => text.as_bytes().is_empty(),
        _ => false,
    }
}

/// `$file instanceof InputFile ? $file : InputFile::fromPath($file)`.
fn to_file(value: Value) -> Result<Value> {
    if InputFile::of(&value).is_some() {
        return Ok(value);
    }
    let path = value.to_php_string().unwrap_or_default();
    Ok(InputFile::from_path(path.as_bytes())?.into_value())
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
        Ok(vec![to_file(value)?])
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
        let is_single = is_input_file(member);
        if !is_single && !is_input_file_collection(member) {
            return Ok(Vec::new());
        }

        let value = if let Some(argument) = Argument::try_from(member)? {
            input.get_argument(&argument.name)?
        } else if let Some(option) = OptionAttribute::try_from(member)? {
            input.get_option(&option.name)?
        } else {
            return Ok(Vec::new());
        };

        if is_single {
            return Self::resolve_value(value, member);
        }

        let files = to_list(value)
            .into_iter()
            .map(to_file)
            .collect::<Result<Vec<_>>>()?;

        // A variadic parameter receives one argument per file; an array parameter receives the whole list.
        Ok(if member.is_variadic() {
            files
        } else {
            vec![Value::Array(PhpArray::list(files))]
        })
    }
}
