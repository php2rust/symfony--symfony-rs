//! Port of Symfony\Component\Validator\ConstraintValidatorFactory.php: the
//! validator of a constraint, by the class `validatedBy()` names.
//!
//! PHP creates the class by name (`new $class()`); here the validators of
//! the built-in constraints are known by name, and others are registered
//! as instances.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator ConstraintValidatorFactory.php ConstraintValidatorFactoryInterface.php

use std::collections::HashMap;
use std::sync::{Arc, PoisonError, RwLock};

use php2rs_compatibility_tools::value::Thrown;

use crate::constraint::Constraint;
use crate::constraint_validator::ConstraintValidatorInterface;
use crate::constraints;
use crate::exception::Error;

/// A shared validator instance.
pub type ConstraintValidatorRef = Arc<dyn ConstraintValidatorInterface>;

/// `ConstraintValidatorFactoryInterface`.
pub trait ConstraintValidatorFactoryInterface: Send + Sync {
    /// `getInstance($constraint)`.
    fn get_instance(&self, constraint: &dyn Constraint) -> Result<ConstraintValidatorRef, Error>;
}

/// `ConstraintValidatorFactory`.
#[derive(Default)]
pub struct ConstraintValidatorFactory {
    validators: RwLock<HashMap<String, ConstraintValidatorRef>>,
}

impl ConstraintValidatorFactory {
    /// `new ConstraintValidatorFactory($validators)`: instances by the
    /// name `validatedBy()` returns.
    pub fn new(validators: impl IntoIterator<Item = (String, ConstraintValidatorRef)>) -> Self {
        Self {
            validators: RwLock::new(validators.into_iter().collect()),
        }
    }
}

impl ConstraintValidatorFactoryInterface for ConstraintValidatorFactory {
    fn get_instance(&self, constraint: &dyn Constraint) -> Result<ConstraintValidatorRef, Error> {
        let name = constraint.validated_by();
        if let Some(validator) = self
            .validators
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&name)
        {
            return Ok(validator.clone());
        }
        let class = if name == "validator.expression" {
            "Symfony\\Component\\Validator\\Constraints\\ExpressionValidator"
        } else {
            &name
        };
        let validator = constraints::new_validator(class).ok_or_else(|| {
            Error::php(Thrown::new(
                "Error",
                format!("Class \"{class}\" not found"),
                0,
            ))
        })?;
        self.validators
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(name, validator.clone());
        Ok(validator)
    }
}
