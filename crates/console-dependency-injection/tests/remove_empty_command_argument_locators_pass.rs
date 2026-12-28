//! Tests/DependencyInjection/RemoveEmptyCommandArgumentLocatorsPassTest.php
//! at symfony/console. Names and assertions are PHPUnit's.
//!
//! Upstream: symfony/console Tests/DependencyInjection/RemoveEmptyCommandArgumentLocatorsPassTest.php

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_console_dependency_injection::RemoveEmptyCommandArgumentLocatorsPass;
use symfony_dependency_injection::argument::ServiceClosureArgument;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference};

const SERVICE_LOCATOR: &str = "Symfony\\Component\\DependencyInjection\\ServiceLocator";

fn r(id: &str) -> Value {
    Value::from(Reference::new(id))
}

fn closure(id: &str) -> Value {
    ServiceClosureArgument::new(r(id)).to_value()
}

fn locator(map: PhpArray) -> Definition {
    Definition::new(Some(SERVICE_LOCATOR), PhpArray::list([Value::Array(map)]))
}

fn wrapper(inner: &str) -> Definition {
    let wrapper = Definition::new(Some(SERVICE_LOCATOR), PhpArray::new());
    wrapper.set_factory(Value::Array(PhpArray::list([
        r(inner),
        Value::from("getInstance"),
    ])));
    wrapper
}

fn resolver(locator_id: &str) -> Definition {
    Definition::new(Some("stdClass"), PhpArray::list([r(locator_id)]))
}

fn commands(container: &ContainerBuilder, id: &str) -> PhpArray {
    container
        .get_definition(id)
        .unwrap()
        .argument(0)
        .unwrap()
        .as_array()
        .cloned()
        .unwrap()
}

fn process(container: &mut ContainerBuilder) {
    RemoveEmptyCommandArgumentLocatorsPass::new()
        .process(container)
        .unwrap();
}

#[test]
fn testProcessWithoutServiceResolver() {
    let mut container = ContainerBuilder::new();

    process(&mut container);
}

#[test]
fn testProcessWithNullArgument() {
    let mut container = ContainerBuilder::new();
    container
        .register("console.argument_resolver.service", None)
        .unwrap()
        .add_argument(Value::Null);

    process(&mut container);
}

#[test]
fn testProcessRemovesEmptyLocators() {
    let mut container = ContainerBuilder::new();

    container
        .set_definition("empty_argument_locator", locator(PhpArray::new()))
        .unwrap();
    container
        .set_definition(
            "non_empty_argument_locator",
            locator(php_array!["service" => r("some.service")]),
        )
        .unwrap();
    container
        .set_definition(
            "command_locator",
            locator(php_array![
                "empty:command" => closure("empty_argument_locator"),
                "non-empty:command" => closure("non_empty_argument_locator"),
            ]),
        )
        .unwrap();
    container
        .set_definition(
            "console.argument_resolver.service",
            resolver("command_locator"),
        )
        .unwrap();

    process(&mut container);

    let commands = commands(&container, "command_locator");

    assert!(commands.get(&Key::from("empty:command")).is_none());
    assert!(commands.get(&Key::from("non-empty:command")).is_some());
}

#[test]
fn testProcessWithFactory() {
    let mut container = ContainerBuilder::new();

    container
        .set_definition("empty_argument_locator_inner", locator(PhpArray::new()))
        .unwrap();
    container
        .set_definition(
            "empty_argument_locator",
            wrapper("empty_argument_locator_inner"),
        )
        .unwrap();
    container
        .set_definition(
            "command_locator_inner",
            locator(php_array!["empty:command" => closure("empty_argument_locator")]),
        )
        .unwrap();
    container
        .set_definition("command_locator", wrapper("command_locator_inner"))
        .unwrap();
    container
        .set_definition(
            "console.argument_resolver.service",
            resolver("command_locator"),
        )
        .unwrap();

    process(&mut container);

    let commands = commands(&container, "command_locator_inner");

    assert!(commands.get(&Key::from("empty:command")).is_none());
}

#[test]
fn testProcessPreservesNonEmptyLocators() {
    let mut container = ContainerBuilder::new();

    container
        .set_definition(
            "argument_locator",
            locator(php_array!["logger" => r("logger")]),
        )
        .unwrap();
    container
        .set_definition(
            "command_locator",
            locator(php_array!["test:command" => closure("argument_locator")]),
        )
        .unwrap();
    container
        .set_definition(
            "console.argument_resolver.service",
            resolver("command_locator"),
        )
        .unwrap();

    process(&mut container);

    let commands = commands(&container, "command_locator");

    assert!(commands.get(&Key::from("test:command")).is_some());
}
