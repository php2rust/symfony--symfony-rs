//! Port of Symfony\Component\HttpKernel\Tests\DependencyInjection\ControllerArgumentValueResolverPassTest.php.
//! `class_exists(Stopwatch::class)` asks the class registry, which has
//! the class, as the upstream test's autoloader does.
//!
//! Upstream: symfony/http-kernel Tests/DependencyInjection/ControllerArgumentValueResolverPassTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::date::object::date_of;
use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{Handle, PhpArray, Value, php_array};
use php2rs_rustfony_http_kernel::argument_resolver::ValueResolver;
use php2rs_rustfony_http_kernel::controller::{Controller, ControllerResult, Parameter};
use php2rs_rustfony_http_kernel::date_time_value_resolver::DateTimeValueResolver;
use php2rs_rustfony_http_kernel::debug;
use php2rs_rustfony_http_kernel::dependency_injection::ControllerArgumentValueResolverPass;
use php2rs_rustfony_http_kernel::query_parameter_value_resolver::{
    MapQueryParameter, QueryParameterValueResolver,
};
use php2rs_rustfony_http_kernel::services::{ArgumentResolverObject, register_classes};
use php2rs_rustfony_http_kernel::value_resolver::{
    DefaultValueResolver, RequestAttributeValueResolver,
};
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::container_interface::ContainerInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, InvalidBehavior, Reference};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;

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

/// The container of `testInDebug...` with the real classes: debug mode, a
/// stopwatch and a public `argument_resolver`.
fn debug_container() -> ContainerBuilder {
    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    symfony_dependency_injection::service_locator::register_classes(&mut registry);
    debug::services::register_classes(&mut registry);
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container.set_parameter("kernel.debug", true).unwrap();
    container
        .register("debug.stopwatch", Some(STOPWATCH))
        .unwrap();
    container
        .register("argument_resolver", Some(ARGUMENT_RESOLVER))
        .unwrap()
        .set_arguments(PhpArray::list([Value::Null, Value::Array(PhpArray::new())]))
        .set_public(true);
    container
}

/// `$container->compile()` with the pass, then
/// `$container->get('argument_resolver')->getArguments($request, static fn
/// ($parameter) => ...)`.
fn compiled_arguments(
    mut container: ContainerBuilder,
    request: &RequestHandle,
    parameter: Parameter,
) -> Vec<Value> {
    process(&mut container);
    container.compile(false).unwrap();
    let container = Arc::new(Mutex::new(container));
    container
        .lock()
        .unwrap()
        .set_shared(Arc::downgrade(&container));

    let resolver =
        ContainerInterface::get(&*container, "argument_resolver", InvalidBehavior::Exception)
            .unwrap()
            .unwrap();
    let resolver = resolver
        .as_object()
        .and_then(|o| o.downcast_ref::<ArgumentResolverObject>())
        .unwrap();
    let controller = Controller::new(|_| Ok(ControllerResult::Value(Value::Null)));
    resolver
        .0
        .get_arguments(request, &controller, &[parameter])
        .unwrap()
}

#[test]
fn testInDebugPinnedSourceResolverKeepsTheResolverChain() {
    let mut container = debug_container();
    container
        .register("query", Some(QueryParameterValueResolver::CLASS))
        .unwrap()
        .add_tag(
            "controller.targeted_value_resolver",
            php_array!["name" => QueryParameterValueResolver::CLASS],
        );
    for (id, class) in [
        ("date_time", DateTimeValueResolver::CLASS),
        ("attribute", RequestAttributeValueResolver::CLASS),
    ] {
        container
            .register(id, Some(class))
            .unwrap()
            .add_tag("controller.argument_value_resolver", PhpArray::new());
    }

    let request = Handle::new(Request::create("/?from=2026-01-15").unwrap());
    let parameter = Parameter::new("from")
        .typed("DateTimeImmutable")
        .with_attributes([MapQueryParameter::new().object()]);
    let arguments = compiled_arguments(container, &request, parameter);

    assert_eq!(
        "2026-01-15",
        date_of(&arguments[0]).unwrap().format("Y-m-d")
    );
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

#[test]
fn testInDebugDisabledResolverIsSkipped() {
    let mut container = debug_container();
    container
        .register("attribute", Some(RequestAttributeValueResolver::CLASS))
        .unwrap()
        .add_tag(
            "controller.argument_value_resolver",
            php_array!["priority" => 100],
        );
    container
        .register("default", Some(DefaultValueResolver::CLASS))
        .unwrap()
        .add_tag(
            "controller.argument_value_resolver",
            php_array!["priority" => -100],
        );

    let request = Handle::new(Request::create("/").unwrap());
    request.with_mut(|r| r.attributes_mut().set("foo", Value::Int(2)));
    let foo = Parameter::new("foo")
        .typed("int")
        .with_default(Value::Int(1))
        .with_attributes([ValueResolver::new(RequestAttributeValueResolver::CLASS, true).object()]);

    assert_eq!(
        vec![Value::Int(1)],
        compiled_arguments(container, &request, foo)
    );
}
