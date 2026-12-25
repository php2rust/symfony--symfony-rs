//! Port of Symfony\Component\Console\ArgumentResolver\ValueResolver\ValueResolverInterface.php:
//! what gives the value of one parameter of a command's callable.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console ArgumentResolver/ValueResolver/ValueResolverInterface.php

use php2rs_compatibility_tools::value::Value;

use crate::attribute::reflection::reflection_member::ReflectionMember;
use crate::exception::Result;
use crate::input::input::Input;

/// `ValueResolverInterface`.
pub trait ValueResolverInterface: Send + Sync {
    /// `$resolver::class`.
    fn class(&self) -> &str;

    /// The class of the resolver itself, or of the one a
    /// `TraceableValueResolver` decorates.
    fn decorated_class(&self) -> &str {
        self.class()
    }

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

    /// `resolve($argumentName, $input, $member)` read the way `foreach`
    /// reads a PHP generator: one value at a time, the resolver's code
    /// running between them. A resolver whose PHP `resolve()` returns an
    /// array gives its values at once (the default); a generator yields
    /// them as it goes (as
    /// [`super::traceable_value_resolver::TraceableValueResolver`] does).
    fn resolve_lazily<'a>(
        &'a self,
        argument_name: &'a str,
        input: &'a Input,
        member: &'a ReflectionMember<'a>,
    ) -> Box<dyn Iterator<Item = Result<Value>> + 'a> {
        match self.resolve(argument_name, input, member) {
            Ok(values) => Box::new(values.into_iter().map(Ok)),
            Err(error) => Box::new(std::iter::once(Err(error))),
        }
    }
}
