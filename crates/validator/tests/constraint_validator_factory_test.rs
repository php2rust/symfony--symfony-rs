//! Port of ConstraintValidatorFactoryTest.php. `new $className()` of the
//! fixture validator is its registered constructor, which counts the
//! instances it creates (`assertInstanceOf()`).
//!
//! Upstream: symfony/validator Tests/ConstraintValidatorFactoryTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::constraint::{Constraint, ConstraintBase};
use php2rs_rustfony_validator::constraint_validator::ConstraintValidatorInterface;
use php2rs_rustfony_validator::constraint_validator_factory::{
    ConstraintValidatorFactory, ConstraintValidatorFactoryInterface, ConstraintValidatorRef,
};
use php2rs_rustfony_validator::context::execution_context::ExecutionContext;

const DUMMY_CONSTRAINT_VALIDATOR: &str =
    "Symfony\\Component\\Validator\\Tests\\Fixtures\\DummyConstraintValidator";

/// `DummyConstraint` (Tests/Fixtures/DummyConstraint.php).
#[derive(Debug, Clone, PartialEq)]
struct DummyConstraint {
    base: ConstraintBase,
}

impl DummyConstraint {
    const CLASS: &'static str = "Symfony\\Component\\Validator\\Tests\\Fixtures\\DummyConstraint";

    fn new() -> Self {
        Self {
            base: ConstraintBase::new(None, Value::Null),
        }
    }

    fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties
    }
}

php2rs_rustfony_validator::constraint!(DummyConstraint {
    fn validated_by(&self) -> String {
        DUMMY_CONSTRAINT_VALIDATOR.to_owned()
    }
});

/// `DummyConstraintValidator` (Tests/Fixtures/DummyConstraintValidator.php).
struct DummyConstraintValidator;

impl ConstraintValidatorInterface for DummyConstraintValidator {
    fn validate(
        &self,
        _value: &Value,
        _constraint: &dyn Constraint,
        _context: &mut ExecutionContext,
    ) -> Result<(), php2rs_rustfony_validator::Error> {
        Ok(())
    }
}

/// How many `new DummyConstraintValidator()` ran.
static DUMMY_VALIDATORS: AtomicUsize = AtomicUsize::new(0);

fn new_dummy_validator() -> ConstraintValidatorRef {
    DUMMY_VALIDATORS.fetch_add(1, Ordering::SeqCst);
    Arc::new(DummyConstraintValidator)
}

#[test]
fn testGetInstance() -> Result<(), php2rs_rustfony_validator::Error> {
    php2rs_rustfony_validator::constraints::register_validator(DUMMY_CONSTRAINT_VALIDATOR, || {
        Some(new_dummy_validator())
    });
    let factory = ConstraintValidatorFactory::default();
    let before = DUMMY_VALIDATORS.load(Ordering::SeqCst);
    factory.get_instance(&DummyConstraint::new())?;
    assert!(DUMMY_VALIDATORS.load(Ordering::SeqCst) > before);
    Ok(())
}

#[test]
fn testPredefinedGetInstance() -> Result<(), php2rs_rustfony_validator::Error> {
    let validator: ConstraintValidatorRef = Arc::new(DummyConstraintValidator);
    let factory = ConstraintValidatorFactory::new([(
        DUMMY_CONSTRAINT_VALIDATOR.to_owned(),
        Arc::clone(&validator),
    )]);
    let instance = factory.get_instance(&DummyConstraint::new())?;
    assert!(Arc::ptr_eq(&instance, &validator));
    Ok(())
}
