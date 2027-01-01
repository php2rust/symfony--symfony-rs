//! Port of Symfony\Component\Validator\ContainerConstraintValidatorFactory.php:
//! the validator of a constraint from a PSR-11 container (the service of
//! the name `validatedBy()` returns), else a new instance of the class.
//!
//! The container's services are PHP values: a validator service is a
//! [`ConstraintValidatorObject`]. `new $name()` creates the validators
//! [`constraints::new_validator`] knows.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator ContainerConstraintValidatorFactory.php

use std::collections::HashMap;
use std::sync::{Arc, PoisonError, RwLock};

use php2rs_compatibility_tools::value::Thrown;
use psr_container::ContainerInterface;

use crate::constraint::Constraint;
use crate::constraint_validator_factory::{
    ConstraintValidatorFactoryInterface, ConstraintValidatorRef,
};
use crate::constraints;
use crate::constraints::object_constraint_validator::{INTERFACE, ObjectConstraintValidator};
use crate::dependency_injection::ConstraintValidatorObject;
use crate::exception::{Class, Error};

/// `class ContainerConstraintValidatorFactory implements
/// ConstraintValidatorFactoryInterface`.
pub struct ContainerConstraintValidatorFactory {
    container: Arc<dyn ContainerInterface>,
    validators: RwLock<HashMap<String, ConstraintValidatorRef>>,
}

impl ContainerConstraintValidatorFactory {
    /// `ContainerConstraintValidatorFactory::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Validator\\ContainerConstraintValidatorFactory";

    /// `new ContainerConstraintValidatorFactory($container)`.
    pub fn new(container: Arc<dyn ContainerInterface>) -> Self {
        Self {
            container,
            validators: RwLock::new(HashMap::new()),
        }
    }

    /// `$this->container->get($name)`, which must be a validator.
    fn service(&self, name: &str) -> Result<ConstraintValidatorRef, Error> {
        let service = self
            .container
            .get(name.as_bytes())
            .map_err(|error| Error::php(thrown(&*error)))?;
        if let Some(validator) = ConstraintValidatorObject::of(&service) {
            return Ok(validator);
        }
        // A service of a constraint validator class this crate ports, which
        // the container created with no Rust constructor (a validator
        // `validator.php` loads from `Constraints/*Validator.php`).
        service
            .as_object()
            .and_then(|object| constraints::new_validator(object.class()))
            .or_else(|| Some(Arc::new(ObjectConstraintValidator::of(&service)?)))
            .ok_or_else(|| Error::unexpected_type(&service, INTERFACE))
    }
}

/// A container's error as what PHP code threw.
fn thrown(error: &(dyn std::error::Error + Send + Sync + 'static)) -> Thrown {
    match error.downcast_ref::<symfony_dependency_injection::Error>() {
        Some(error) => Thrown::new(error.class(), error.message(), error.code()),
        None => Thrown::new("Exception", error.to_string(), 0),
    }
}

impl std::fmt::Debug for ContainerConstraintValidatorFactory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ContainerConstraintValidatorFactory")
            .finish_non_exhaustive()
    }
}

impl ConstraintValidatorFactoryInterface for ContainerConstraintValidatorFactory {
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

        let validator = if self.container.has(name.as_bytes()) {
            self.service(&name)?
        } else {
            constraints::new_validator(&name).ok_or_else(|| {
                Error::new(
                    Class::Validator,
                    format!(
                        "Constraint validator \"{name}\" does not exist or is not enabled. Check the \"validatedBy\" method in your constraint class \"{}\".",
                        php2rs_compatibility_tools::value::value::debug_class_name(constraint.class())
                    ),
                )
            })?
        };
        self.validators
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(name, validator.clone());
        Ok(validator)
    }
}
