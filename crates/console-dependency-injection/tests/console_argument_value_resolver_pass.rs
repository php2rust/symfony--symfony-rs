//! Tests/DependencyInjection/ConsoleArgumentValueResolverPassTest.php at
//! symfony/console. Names and assertions are PHPUnit's; `assertEquals()`
//! is `phpunit_equals`.
//!
//! Upstream: symfony/console Tests/DependencyInjection/ConsoleArgumentValueResolverPassTest.php

use php_value::vectors::phpunit_equals;
use php_value::{PhpArray, Value, php_array};
use symfony_console_dependency_injection::ConsoleArgumentValueResolverPass;
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference};

const ARGUMENT_RESOLVER: &str = "Symfony\\Component\\Console\\ArgumentResolver\\ArgumentResolver";

fn services() -> [(&'static str, PhpArray); 3] {
    [
        ("n3", PhpArray::new()),
        ("n1", php_array!["priority" => 200]),
        ("n2", php_array!["priority" => 100]),
    ]
}

fn references(ids: &[&str]) -> Value {
    Value::Array(PhpArray::list(
        ids.iter().map(|id| Value::from(Reference::new(*id))),
    ))
}

fn first_argument_values(definition: &Definition) -> Value {
    let argument = definition.argument(0).unwrap();
    Value::Array(IteratorArgument::from_value(&argument).unwrap().values())
}

#[test]
fn testServicesAreOrderedAccordingToPriority() {
    let expected = references(&["n1", "n2", "n3"]);

    let definition = Definition::new(
        Some(ARGUMENT_RESOLVER),
        PhpArray::list([Value::Array(PhpArray::new()), Value::Null]),
    );
    let mut container = ContainerBuilder::new();
    container
        .set_definition("console.argument_resolver", definition.clone())
        .unwrap();

    for (id, tag) in services() {
        container
            .register(id, None)
            .unwrap()
            .add_tag("console.argument_value_resolver", tag);
    }

    container
        .set_parameter("kernel.debug", Value::Bool(false))
        .unwrap();

    ConsoleArgumentValueResolverPass::new()
        .process(&mut container)
        .unwrap();
    assert!(phpunit_equals(
        &expected,
        &first_argument_values(&definition)
    ));

    assert!(!container.has_definition(".debug.console.value_resolver.n1"));
    assert!(!container.has_definition(".debug.console.value_resolver.n2"));
    assert!(!container.has_definition(".debug.console.value_resolver.n3"));
}

#[test]
fn testInDebugWithStopWatchDefinition() {
    let expected = references(&[
        ".debug.console.value_resolver.n1",
        ".debug.console.value_resolver.n2",
        ".debug.console.value_resolver.n3",
    ]);

    let definition = Definition::new(
        Some(ARGUMENT_RESOLVER),
        PhpArray::list([Value::Array(PhpArray::new()), Value::Null]),
    );
    let mut container = ContainerBuilder::new();
    container
        .register(
            "debug.stopwatch",
            Some("Symfony\\Component\\Stopwatch\\Stopwatch"),
        )
        .unwrap();
    container
        .set_definition("console.argument_resolver", definition.clone())
        .unwrap();

    for (id, tag) in services() {
        container
            .register(id, None)
            .unwrap()
            .add_tag("console.argument_value_resolver", tag);
    }

    container
        .set_parameter("kernel.debug", Value::Bool(true))
        .unwrap();

    ConsoleArgumentValueResolverPass::new()
        .process(&mut container)
        .unwrap();
    assert!(phpunit_equals(
        &expected,
        &first_argument_values(&definition)
    ));

    assert!(container.has_definition(".debug.console.value_resolver.n1"));
    assert!(container.has_definition(".debug.console.value_resolver.n2"));
    assert!(container.has_definition(".debug.console.value_resolver.n3"));

    assert!(container.has_definition("n1"));
    assert!(container.has_definition("n2"));
    assert!(container.has_definition("n3"));
}
