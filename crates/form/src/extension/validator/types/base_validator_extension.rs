//! Port of Symfony\Component\Form\Extension\Validator\Type\BaseValidatorExtension.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Validator/Type/BaseValidatorExtension.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_options_resolver::{OptionClosure, OptionsResolver};
use symfony_validator::constraints::group_sequence::GroupSequence;

use crate::callable::Callable;
use crate::exception::Error;
use crate::extension::core::types::resolver_error;

/// `BaseValidatorExtension::configureOptions()`: the `validation_groups`
/// option, which ends up as `null`, a callable, a `GroupSequence` or an
/// array.
///
/// # Errors
///
/// What the resolver throws.
pub fn configure_options(resolver: &OptionsResolver) -> Result<(), Error> {
    // Make sure that validation groups end up as null, closure or array.
    let validation_groups_normalizer = OptionClosure::new(|_, groups| {
        if matches!(groups, Value::Bool(false)) {
            return Ok(Value::Array(PhpArray::new()));
        }

        if !groups.is_truthy() {
            return Ok(Value::Null);
        }

        if Callable::from_value(&groups).is_some() {
            return Ok(groups);
        }

        if groups
            .as_object()
            .is_some_and(|object| object.downcast_ref::<GroupSequence>().is_some())
        {
            return Ok(groups);
        }

        // `(array) $groups`
        Ok(match groups {
            Value::Array(_) => groups,
            other => Value::Array(PhpArray::list([other])),
        })
    });

    (|| {
        resolver.set_defaults([("validation_groups", Value::Null)])?;
        resolver.set_normalizer("validation_groups", validation_groups_normalizer)?;
        Ok(())
    })()
    .map_err(|e| resolver_error(&e))
}
