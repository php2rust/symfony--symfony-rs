//! Port of PropertyInfoPassTest.php.
//!
//! Upstream: symfony/property-info Tests/DependencyInjection/PropertyInfoPassTest.php

use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_property_info::dependency_injection::PropertyInfoPass;
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// `$definition->getArgument($index)` equals `new
/// IteratorArgument($references)`.
fn assert_iterator_argument(expected: &[&str], definition: &Definition, index: i64) -> TestResult {
    let expected = PhpArray::list(expected.iter().map(|id| Value::from(Reference::new(*id))));
    let argument = definition.argument(index)?;
    let values = IteratorArgument::from_value(&argument)
        .ok_or("not an IteratorArgument")?
        .values();
    assert!(
        phpunit_equals(
            &Value::Array(expected.clone()),
            &Value::Array(values.clone())
        ),
        "argument {index}: {expected:?} != {values:?}"
    );
    Ok(())
}

#[test]
fn testServicesAreOrderedAccordingToPriority() -> TestResult {
    for (index, tag) in [
        (0, "property_info.list_extractor"),
        (1, "property_info.type_extractor"),
        (2, "property_info.description_extractor"),
        (3, "property_info.access_extractor"),
        (4, "property_info.initializable_extractor"),
        (5, "property_info.name_extractor"),
    ] {
        let mut container = ContainerBuilder::new();

        let definition = container.register("property_info", None)?;
        definition.set_arguments(PhpArray::list((0..6).map(|_| Value::Null)));
        container
            .register("n2", None)?
            .add_tag(tag, php_array!["priority" => 100]);
        container
            .register("n1", None)?
            .add_tag(tag, php_array!["priority" => 200]);
        container
            .register("n3", None)?
            .add_tag(tag, PhpArray::new());

        let mut property_info_pass = PropertyInfoPass::new();
        property_info_pass.process(&mut container)?;

        assert_iterator_argument(&["n1", "n2", "n3"], &definition, index)?;
    }
    Ok(())
}

#[test]
fn testReturningEmptyArrayWhenNoService() -> TestResult {
    let mut container = ContainerBuilder::new();
    let property_info_extractor_definition = container.register("property_info", None)?;
    property_info_extractor_definition.set_arguments(PhpArray::list(
        (0..6).map(|_| Value::Array(PhpArray::new())),
    ));

    let mut property_info_pass = PropertyInfoPass::new();
    property_info_pass.process(&mut container)?;

    for index in 0..6 {
        assert_iterator_argument(&[], &property_info_extractor_definition, index)?;
    }
    Ok(())
}
