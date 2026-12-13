//! Port of Symfony\Component\Translation\Tests\DependencyInjection\TranslationDumperPassTest.php.
//!
//! Upstream: symfony/translation Tests/DependencyInjection/TranslationDumperPassTest.php

use php_value::compare::loose_equals;
use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Reference};
use symfony_translation::dependency_injection::TranslationDumperPass;

#[test]
fn testProcess() {
    let mut container = ContainerBuilder::new();
    let writer_definition = container.register("translation.writer", None).unwrap();
    container
        .register("foo.id", None)
        .unwrap()
        .add_tag("translation.dumper", php_array!["alias" => "bar.alias"]);

    TranslationDumperPass.process(&mut container).unwrap();

    assert!(loose_equals(
        &Value::Array(PhpArray::list([Value::Array(PhpArray::list([
            Value::from("addDumper"),
            Value::Array(PhpArray::list([
                Value::from("bar.alias"),
                Value::from(Reference::new("foo.id")),
            ])),
        ]))])),
        &Value::Array(writer_definition.method_calls())
    ));
}

#[test]
fn testProcessNoDefinitionFound() {
    let mut container = ContainerBuilder::new();

    let definitions_before = container.get_definitions().len();
    let aliases_before = container.get_aliases().len();

    TranslationDumperPass.process(&mut container).unwrap();

    // the container is untouched (i.e. no new definitions or aliases)
    assert_eq!(definitions_before, container.get_definitions().len());
    assert_eq!(aliases_before, container.get_aliases().len());
}
