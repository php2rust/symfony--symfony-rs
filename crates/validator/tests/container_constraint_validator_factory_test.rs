//! Port of Symfony\Component\Validator\Tests\ContainerConstraintValidatorFactoryTest.php.
//!
//! The fixtures `DummyConstraint` and `DummyConstraintValidator` are
//! here; `new DummyConstraintValidator()` is registered, and counts the
//! instances it creates (`assertInstanceOf()`). The constraint mock is
//! [`MockConstraint`], whose `validatedBy()` counts its calls.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Tests/ContainerConstraintValidatorFactoryTest.php Tests/Fixtures/DummyConstraint.php Tests/Fixtures/DummyConstraintValidator.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::constraint::{Constraint, ConstraintBase};
use php2rs_rustfony_validator::constraint_validator::ConstraintValidatorInterface;
use php2rs_rustfony_validator::constraint_validator_factory::{
    ConstraintValidatorFactoryInterface, ConstraintValidatorRef,
};
use php2rs_rustfony_validator::constraints::blank::Blank;
use php2rs_rustfony_validator::container_constraint_validator_factory::ContainerConstraintValidatorFactory;
use php2rs_rustfony_validator::context::execution_context::ExecutionContext;
use php2rs_rustfony_validator::dependency_injection::ConstraintValidatorObject;
use symfony_dependency_injection::container::Container;

const DUMMY_CONSTRAINT_VALIDATOR: &str =
    "Symfony\\Component\\Validator\\Tests\\Fixtures\\DummyConstraintValidator";

/// `DummyConstraint`.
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

/// `DummyConstraintValidator`: validates nothing.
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

/// `$this->createMock(Constraint::class)`, whose `validatedBy()` returns
/// a class that does not exist.
#[derive(Debug, Clone, PartialEq)]
struct MockConstraint {
    base: ConstraintBase,
}

impl MockConstraint {
    const CLASS: &'static str = "MockObject_Constraint";

    fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties
    }
}

/// How many times `MockConstraint::validatedBy()` ran.
static VALIDATED_BY_CALLS: AtomicUsize = AtomicUsize::new(0);

php2rs_rustfony_validator::constraint!(MockConstraint {
    fn validated_by(&self) -> String {
        VALIDATED_BY_CALLS.fetch_add(1, Ordering::SeqCst);
        "Fully\\Qualified\\ConstraintValidator\\Class\\Name".to_owned()
    }
});

/// `new ContainerConstraintValidatorFactory($container)`.
fn factory(container: Arc<Container>) -> ContainerConstraintValidatorFactory {
    ContainerConstraintValidatorFactory::new(container)
}

#[test]
fn testGetInstanceCreatesValidator() {
    php2rs_rustfony_validator::constraints::register_validator(DUMMY_CONSTRAINT_VALIDATOR, || {
        Some(new_dummy_validator())
    });
    let factory = factory(Container::new(None));
    let before = DUMMY_VALIDATORS.load(Ordering::SeqCst);
    factory
        .get_instance(&DummyConstraint::new())
        .expect("a DummyConstraintValidator");
    assert_eq!(before + 1, DUMMY_VALIDATORS.load(Ordering::SeqCst));
}

#[test]
fn testGetInstanceReturnsExistingValidator() {
    let factory = factory(Container::new(None));
    let v1 = factory
        .get_instance(&Blank::default_constraint())
        .expect("a validator");
    let v2 = factory
        .get_instance(&Blank::default_constraint())
        .expect("a validator");
    assert!(Arc::ptr_eq(&v1, &v2));
}

#[test]
fn testGetInstanceReturnsService() {
    let validator: ConstraintValidatorRef = Arc::new(DummyConstraintValidator);
    let container = Container::new(None);
    container
        .set(
            DUMMY_CONSTRAINT_VALIDATOR,
            Some(ConstraintValidatorObject::value(
                DUMMY_CONSTRAINT_VALIDATOR,
                validator.clone(),
            )),
        )
        .expect("set");

    let factory = factory(container);

    let instance = factory
        .get_instance(&DummyConstraint::new())
        .expect("the service");
    assert!(Arc::ptr_eq(&validator, &instance));
}

#[test]
fn testGetInstanceInvalidValidatorClass() {
    let constraint = MockConstraint {
        base: ConstraintBase::new(None, Value::Null),
    };
    let before = VALIDATED_BY_CALLS.load(Ordering::SeqCst);

    let factory = factory(Container::new(None));

    let error = factory
        .get_instance(&constraint)
        .err()
        .expect("a ValidatorException");
    assert!(
        error.is_a("Symfony\\Component\\Validator\\Exception\\ValidatorException"),
        "{error:?}"
    );
    assert_eq!(before + 1, VALIDATED_BY_CALLS.load(Ordering::SeqCst));
}
