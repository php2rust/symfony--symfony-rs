//! Port of Symfony\Component\Validator\Tests\DependencyInjection\AddConstraintValidatorsPassTest.php.
//!
//! `assertEquals()` on the locator's definition compares its class, tags
//! and arguments (`==`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Tests/DependencyInjection/AddConstraintValidatorsPassTest.php

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_validator::dependency_injection::AddConstraintValidatorsPass;
use symfony_dependency_injection::argument::ServiceClosureArgument;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference};

const NAMESPACE: &str = "Symfony\\Component\\Validator\\Tests\\DependencyInjection";
const SERVICE_LOCATOR: &str = "Symfony\\Component\\DependencyInjection\\ServiceLocator";

fn validator1() -> String {
    format!("{NAMESPACE}\\Validator1")
}

fn validator2() -> String {
    format!("{NAMESPACE}\\Validator2")
}

fn closure(id: &str) -> Value {
    ServiceClosureArgument::new(Value::from(Reference::new(id))).to_value()
}

#[test]
fn testThatConstraintValidatorServicesAreProcessed() {
    let mut container = ContainerBuilder::new();
    let validator_factory = container
        .register("validator.validator_factory", None)
        .expect("register");
    validator_factory.add_argument(Value::Array(PhpArray::new()));

    container
        .register("my_constraint_validator_service1", Some(&validator1()))
        .expect("register")
        .add_tag(
            "validator.constraint_validator",
            php_array!["alias" => "my_constraint_validator_alias1"],
        );
    container
        .register("my_constraint_validator_service2", Some(&validator2()))
        .expect("register")
        .add_tag("validator.constraint_validator", PhpArray::new());

    let mut add_constraint_validators_pass = AddConstraintValidatorsPass::new();
    add_constraint_validators_pass
        .process(&mut container)
        .expect("process");

    let argument = validator_factory.argument(0_i64).expect("argument");
    let locator_id = Reference::from_value(&argument).expect("a reference");
    let locator = container
        .get_definition(locator_id.id())
        .expect("the locator");
    assert!(locator.is_private());
    let expected = Definition::new(
        Some(SERVICE_LOCATOR),
        PhpArray::list([Value::Array(php_array![
            validator1() => closure("my_constraint_validator_service1"),
            "my_constraint_validator_alias1" => closure("my_constraint_validator_service1"),
            validator2() => closure("my_constraint_validator_service2"),
        ])]),
    );
    expected.add_tag("container.service_locator", PhpArray::new());
    assert_eq!(expected.class(), locator.class());
    assert!(loose_equals(
        &Value::Array(expected.tags()),
        &Value::Array(locator.tags())
    ));
    assert!(loose_equals(
        &Value::Array(expected.arguments()),
        &Value::Array(locator.arguments())
    ));
}

#[test]
fn testAbstractConstraintValidator() {
    let mut container = ContainerBuilder::new();
    container
        .register("validator.validator_factory", None)
        .expect("register")
        .add_argument(Value::Array(PhpArray::new()));

    container
        .register("my_abstract_constraint_validator", None)
        .expect("register")
        .set_abstract(true)
        .add_tag("validator.constraint_validator", PhpArray::new());

    let mut add_constraint_validators_pass = AddConstraintValidatorsPass::new();

    let error = add_constraint_validators_pass
        .process(&mut container)
        .expect_err("an InvalidArgumentException");
    assert!(error.instance_of("InvalidArgumentException"), "{error:?}");
    assert_eq!(
        "The service \"my_abstract_constraint_validator\" tagged \"validator.constraint_validator\" must not be abstract.",
        error.message()
    );
}

#[test]
fn testThatCompilerPassIsIgnoredIfThereIsNoConstraintValidatorFactoryDefinition() {
    let mut container = ContainerBuilder::new();

    let definitions_before = container.get_definitions().len();
    let aliases_before = container.get_aliases().len();

    let mut add_constraint_validators_pass = AddConstraintValidatorsPass::new();
    add_constraint_validators_pass
        .process(&mut container)
        .expect("process");

    // the container is untouched (i.e. no new definitions or aliases)
    assert_eq!(definitions_before, container.get_definitions().len());
    assert_eq!(aliases_before, container.get_aliases().len());
}
