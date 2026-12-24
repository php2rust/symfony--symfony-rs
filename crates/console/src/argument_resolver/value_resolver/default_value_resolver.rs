//! Port of Symfony\Component\Console\ArgumentResolver\ValueResolver\DefaultValueResolver.php:
//! the default value of a parameter, or null for a nullable one.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console ArgumentResolver/ValueResolver/DefaultValueResolver.php

use php2rs_compatibility_tools::value::Value;

use super::value_resolver_interface::ValueResolverInterface;
use crate::attribute::reflection::reflection_member::ReflectionMember;
use crate::exception::Result;
use crate::input::input::Input;

/// `DefaultValueResolver`.
#[derive(Debug, Clone, Copy, Default)]
pub struct DefaultValueResolver;

impl DefaultValueResolver {
    /// `DefaultValueResolver::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Console\\ArgumentResolver\\ValueResolver\\DefaultValueResolver";
}

impl ValueResolverInterface for DefaultValueResolver {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn resolve(
        &self,
        _argument_name: &str,
        _input: &Input,
        member: &ReflectionMember<'_>,
    ) -> Result<Vec<Value>> {
        if member.has_default_value() {
            return Ok(vec![member.get_default_value()]);
        }

        if member.is_nullable() && !member.is_variadic() {
            return Ok(vec![Value::Null]);
        }

        Ok(Vec::new())
    }
}
