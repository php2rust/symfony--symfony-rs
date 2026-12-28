//! Port of PropertyInfoConstructorPassTest.php.
//!
//! Upstream: symfony/property-info Tests/DependencyInjection/PropertyInfoConstructorPassTest.php

use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_property_info::dependency_injection::PropertyInfoConstructorPass;
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn assert_first_argument(expected: &[&str], definition: &Definition) -> TestResult {
    let expected = PhpArray::list(expected.iter().map(|id| Value::from(Reference::new(*id))));
    let argument = definition.argument(0_i64)?;
    let values = IteratorArgument::from_value(&argument)
        .ok_or("not an IteratorArgument")?
        .values();
    assert!(
        phpunit_equals(
            &Value::Array(expected.clone()),
            &Value::Array(values.clone())
        ),
        "{expected:?} != {values:?}"
    );
    Ok(())
}

#[test]
fn testServicesAreOrderedAccordingToPriority() -> TestResult {
    let mut container = ContainerBuilder::new();

    let tag = "property_info.constructor_extractor";
    let definition = container.register("property_info.constructor_extractor", None)?;
    definition.set_arguments(PhpArray::list([Value::Null, Value::Null]));
    container
        .register("n2", None)?
        .add_tag(tag, php_array!["priority" => 100]);
    container
        .register("n1", None)?
        .add_tag(tag, php_array!["priority" => 200]);
    container
        .register("n3", None)?
        .add_tag(tag, PhpArray::new());

    let mut pass = PropertyInfoConstructorPass::new();
    pass.process(&mut container)?;

    assert_first_argument(&["n1", "n2", "n3"], &definition)
}

#[test]
fn testReturningEmptyArrayWhenNoService() -> TestResult {
    let mut container = ContainerBuilder::new();
    let property_info_extractor_definition =
        container.register("property_info.constructor_extractor", None)?;
    property_info_extractor_definition
        .set_arguments(PhpArray::list([Value::Array(PhpArray::new())]));

    let mut pass = PropertyInfoConstructorPass::new();
    pass.process(&mut container)?;

    assert_first_argument(&[], &property_info_extractor_definition)
}
