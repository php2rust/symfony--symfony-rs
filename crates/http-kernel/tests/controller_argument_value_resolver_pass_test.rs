//! Port of Symfony\Component\HttpKernel\Tests\DependencyInjection\ControllerArgumentValueResolverPassTest.php.
//! `class_exists(Stopwatch::class)` asks the class registry, which has
//! the class, as the upstream test's autoloader does.
//!
//! Upstream: symfony/http-kernel Tests/DependencyInjection/ControllerArgumentValueResolverPassTest.php

use std::sync::Arc;

use php_value::vectors::phpunit_equals;
use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference};
use symfony_http_kernel::dependency_injection::ControllerArgumentValueResolverPass;

const ARGUMENT_RESOLVER: &str = "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver";
const STOPWATCH: &str = "Symfony\\Component\\Stopwatch\\Stopwatch";

fn container() -> ContainerBuilder {
    let mut registry = ClassRegistry::new();
    registry.add_class(ClassMetadata::class(STOPWATCH));
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container
}

/// `new Definition(ArgumentResolver::class, [null, []])`, set as `argument_resolver`.
fn argument_resolver(container: &mut ContainerBuilder) -> Definition {
    let definition = Definition::new(
        Some(ARGUMENT_RESOLVER),
        PhpArray::list([Value::Null, Value::Array(PhpArray::new())]),
    );
    container
        .set_definition("argument_resolver", definition)
        .unwrap()
}

fn register_services(container: &mut ContainerBuilder) {
    let services = [
        ("n3", PhpArray::new()),
        ("n1", php_array!["priority" => 200]),
        ("n2", php_array!["priority" => 100]),
    ];
    for (id, tag) in services {
        container
            .register(id, None)
            .unwrap()
            .add_tag("controller.argument_value_resolver", tag);
    }
}

fn process(container: &mut ContainerBuilder) {
    ControllerArgumentValueResolverPass::new()
        .process(container)
        .unwrap();
}

fn assert_values(expected: &[&str], definition: &Definition) {
    let expected = PhpArray::list(expected.iter().map(|id| Value::from(Reference::new(*id))));
    let values = IteratorArgument::from_value(&definition.argument(1).unwrap())
        .unwrap()
        .values();
    assert!(
        phpunit_equals(
            &Value::Array(expected.clone()),
            &Value::Array(values.clone())
        ),
        "{expected:?} != {values:?}"
    );
}

#[test]
fn testServicesAreOrderedAccordingToPriority() {
    let mut container = container();
    let definition = argument_resolver(&mut container);
    register_services(&mut container);

    container.set_parameter("kernel.debug", false).unwrap();

    process(&mut container);
    assert_values(&["n1", "n2", "n3"], &definition);

    assert!(!container.has_definition("n1.traceable"));
    assert!(!container.has_definition("n2.traceable"));
    assert!(!container.has_definition("n3.traceable"));
}

#[test]
fn testInDebugWithStopWatchDefinition() {
    let mut container = container();
    container
        .register("debug.stopwatch", Some(STOPWATCH))
        .unwrap();
    let definition = argument_resolver(&mut container);
    register_services(&mut container);

    container.set_parameter("kernel.debug", true).unwrap();

    process(&mut container);
    assert_values(
        &[
            ".debug.value_resolver.n1",
            ".debug.value_resolver.n2",
            ".debug.value_resolver.n3",
        ],
        &definition,
    );

    assert!(container.has_definition(".debug.value_resolver.n1"));
    assert!(container.has_definition(".debug.value_resolver.n2"));
    assert!(container.has_definition(".debug.value_resolver.n3"));

    assert!(container.has_definition("n1"));
    assert!(container.has_definition("n2"));
    assert!(container.has_definition("n3"));
}

#[test]
fn testInDebugWithouStopWatchDefinition() {
    let mut container = container();
    container
        .register("n1", None)
        .unwrap()
        .add_tag("controller.argument_value_resolver", PhpArray::new());
    let definition = argument_resolver(&mut container);

    container.set_parameter("kernel.debug", true).unwrap();

    process(&mut container);
    assert_values(&["n1"], &definition);

    assert!(!container.has_definition("debug.n1"));
    assert!(container.has_definition("n1"));
}

#[test]
fn testReturningEmptyArrayWhenNoService() {
    let mut container = container();
    let definition = argument_resolver(&mut container);

    container.set_parameter("kernel.debug", false).unwrap();

    process(&mut container);
    assert_values(&[], &definition);
}

#[test]
fn testNoArgumentResolver() {
    let mut container = container();

    process(&mut container);

    assert!(!container.has_definition("argument_resolver"));
}
