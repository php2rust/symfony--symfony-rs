//! Port of Symfony\Component\Validator\Validation.php: entry points to
//! the validator.
//!
//! The callables are Rust closures. `createIsValidCallable()`'s by-ref
//! `$violations` parameter is an `Option<&mut ConstraintViolationList>`
//! that receives the violations.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Validation.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;

use crate::ConstraintRef;
use crate::constraint_violation_list::ConstraintViolationList;
use crate::exception::Error;
use crate::validator::recursive_validator::RecursiveValidator;
use crate::validator::{Constraints, ValidatorInterface};
use crate::validator_builder::ValidatorBuilder;

/// `Constraint|ValidatorInterface|null $constraintOrValidator`.
#[derive(Clone)]
pub enum ConstraintOrValidator {
    None,
    Constraint(ConstraintRef),
    Validator(Arc<dyn ValidatorInterface>),
}

impl std::fmt::Debug for ConstraintOrValidator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::None => f.write_str("None"),
            Self::Constraint(constraint) => f.debug_tuple("Constraint").field(constraint).finish(),
            Self::Validator(_) => f.write_str("Validator(..)"),
        }
    }
}

/// `Validation::createCallable($constraintOrValidator, ...$constraints)`:
/// a closure that returns the value when it is valid.
///
/// The closure's error is a `ValidationFailedException` with the value
/// and its violations, or what validating throws.
pub fn create_callable(
    constraint_or_validator: ConstraintOrValidator,
    constraints: Vec<ConstraintRef>,
) -> impl Fn(&Value) -> Result<Value, Error> {
    let validator = create_is_valid_callable(constraint_or_validator, constraints);

    move |value: &Value| {
        let mut violations = ConstraintViolationList::new();
        if !validator(value, Some(&mut violations))? {
            return Err(Error::validation_failed(value.clone(), violations));
        }
        Ok(value.clone())
    }
}

/// `Validation::createIsValidCallable($constraintOrValidator,
/// ...$constraints)`: a closure that tells whether the value is valid and
/// gives the violations to `violations`.
pub fn create_is_valid_callable(
    constraint_or_validator: ConstraintOrValidator,
    mut constraints: Vec<ConstraintRef>,
) -> impl Fn(&Value, Option<&mut ConstraintViolationList>) -> Result<bool, Error> {
    let validator: Arc<dyn ValidatorInterface> = match constraint_or_validator {
        ConstraintOrValidator::Constraint(constraint) => {
            // `func_get_args()`: the first constraint, then the others.
            constraints.insert(0, constraint);
            create_validator()
        }
        ConstraintOrValidator::Validator(validator) => validator,
        ConstraintOrValidator::None => create_validator(),
    };

    move |value: &Value, violations: Option<&mut ConstraintViolationList>| {
        let result =
            validator.validate(value, Some(Constraints::List(constraints.clone())), None)?;
        let valid = result.count() == 0;
        if let Some(violations) = violations {
            *violations = result;
        }
        Ok(valid)
    }
}

/// `Validation::createValidator()`.
pub fn create_validator() -> Arc<RecursiveValidator> {
    create_validator_builder().get_validator()
}

/// `Validation::createValidatorBuilder()`.
pub fn create_validator_builder() -> ValidatorBuilder {
    ValidatorBuilder::new()
}
