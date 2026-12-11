//! Port of Symfony\Component\Console\ArgumentResolver\ValueResolver\ValueResolverInterface.php:
//! what gives the value of one parameter of a command's callable.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console ArgumentResolver/ValueResolver/ValueResolverInterface.php

use php_value::Value;

use crate::attribute::reflection::reflection_member::ReflectionMember;
use crate::exception::Result;
use crate::input::input::Input;

/// `ValueResolverInterface`.
pub trait ValueResolverInterface: Send + Sync {
    /// `$resolver::class`.
    fn class(&self) -> &str;

    /// `resolve($argumentName, $input, $member)`: the possible value(s)
    /// for the argument. A `NearMissValueResolverException`
    /// ([`crate::argument_resolver::near_miss`]) says why the resolver
    /// could almost resolve it.
    fn resolve(
        &self,
        argument_name: &str,
        input: &Input,
        member: &ReflectionMember<'_>,
    ) -> Result<Vec<Value>>;
}
