//! Tests/Compiler/IntegrationTest.php: compiler passes working together,
//! on a `ContainerBuilder` compiled with every default pass.
//!
//! Upstream: symfony/dependency-injection Tests/Compiler/IntegrationTest.php

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::service_locator::{self, SERVICE_LOCATOR_CLASS};
use symfony_dependency_injection::service_object::call_method;
use symfony_dependency_injection::{
    Alias, ContainerBuilder, Definition, InvalidBehavior, Reference, ServiceObject,
};

/// `Tests\Compiler\*` classes declared in `IntegrationTest.php`.
const NS: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\";

/// A builder without resource tracking (`setResourceTracking(false)`).
fn container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container.set_resource_tracking(false);
    container
}

/// `$definition->getArguments()[$i]` as a definition.
fn argument_definition(definition: &Definition, i: i64) -> Option<Definition> {
    definition
        .arguments()
        .get(&i.into())
        .and_then(Definition::from_value)
}

/// This tests that dependencies are correctly processed.
///
/// We're checking that:
///
/// * A is public, B/C are private
/// * A -> C
/// * B -> C
#[test]
fn testProcessRemovesAndInlinesRecursively() {
    let mut container = container();

    let a = container.register("a", Some("\\stdClass")).unwrap();
    a.add_argument(Value::from(Reference::new("c")))
        .set_public(true);

    container
        .register("b", Some("\\stdClass"))
        .unwrap()
        .add_argument(Value::from(Reference::new("c")));

    let c = container.register("c", Some("\\stdClass")).unwrap();

    container.compile(false).unwrap();

    assert!(container.has_definition("a"));
    assert!(argument_definition(&a, 0).is_some_and(|argument| argument.ptr_eq(&c)));
    assert!(!container.has_definition("b"));
    assert!(!container.has_definition("c"));
}

#[test]
fn testProcessInlinesReferencesToAliases() {
    let mut container = container();

    let a = container.register("a", Some("\\stdClass")).unwrap();
    a.add_argument(Value::from(Reference::new("b")))
        .set_public(true);

    container.set_alias("b", Alias::new("c", false)).unwrap();

    let c = container.register("c", Some("\\stdClass")).unwrap();

    container.compile(false).unwrap();

    assert!(container.has_definition("a"));
    assert!(argument_definition(&a, 0).is_some_and(|argument| argument.ptr_eq(&c)));
    assert!(!container.has_alias("b"));
    assert!(!container.has_definition("c"));
}

#[test]
fn testProcessInlinesWhenThereAreMultipleReferencesButFromTheSameDefinition() {
    let mut container = container();

    container
        .register("a", Some("\\stdClass"))
        .unwrap()
        .add_argument(Value::from(Reference::new("b")))
        .add_method_call(
            "setC",
            PhpArray::list([Value::from(Reference::new("c"))]),
            false,
        )
        .unwrap()
        .set_public(true);

    container
        .register("b", Some("\\stdClass"))
        .unwrap()
        .add_argument(Value::from(Reference::new("c")));

    container.register("c", Some("\\stdClass")).unwrap();

    container.compile(false).unwrap();

    assert!(container.has_definition("a"));
    assert!(!container.has_definition("b"));
    assert!(!container.has_definition("c"), "Service C was not inlined.");
}

/// `$container->get($id)`.
fn get(container: &mut ContainerBuilder, id: &str) -> Value {
    container
        .get(id, InvalidBehavior::Exception)
        .unwrap()
        .unwrap_or_default()
}

/// `$value instanceof $class`: its own class, or one it declares.
fn instance_of(value: &Value, class: &str) -> bool {
    value
        .as_object()
        .is_some_and(|o| o.class().eq_ignore_ascii_case(class) || o.instance_of(class))
}

/// `DecoratedServiceLocator` (`implements ServiceProviderInterface`,
/// `__construct(ServiceLocator $locator)`, delegating `get()`, `has()`
/// and `getProvidedServices()`), with `ServiceLocator` itself.
fn decorated_service_locator_classes() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    service_locator::register_classes(&mut registry);
    registry
        .add_class(ClassMetadata::interface(
            "Psr\\Container\\ContainerInterface",
        ))
        .add_class(
            ClassMetadata::interface("Symfony\\Contracts\\Service\\ServiceProviderInterface")
                .with_interfaces(&["Psr\\Container\\ContainerInterface"]),
        );
    let class = format!("{NS}DecoratedServiceLocator");
    let constructed = class.clone();
    registry.add_class(
        ClassMetadata::class(&class)
            .with_interfaces(&["Symfony\\Contracts\\Service\\ServiceProviderInterface"])
            .with_method(MethodMetadata::public("__construct").with_parameters(vec![
                ParameterMetadata::new("locator", Some(SERVICE_LOCATOR_CLASS)),
            ]))
            .with_constructor(move |arguments| {
                let locator = arguments.get(&0.into()).cloned().unwrap_or_default();
                let delegate = |name: &'static str| {
                    let locator = locator.clone();
                    move |_: &ServiceObject, args: &[Value]| call_method(&locator, name, args)
                };
                Ok(ServiceObject::new(&constructed)
                    .method("get", delegate("get"))
                    .method("has", delegate("has"))
                    .method("getProvidedServices", delegate("getProvidedServices"))
                    .into_value())
            }),
    );
    Arc::new(registry)
}

#[test]
fn testAliasDecoratedService() {
    let decorated_service_locator = format!("{NS}DecoratedServiceLocator");
    let mut container = ContainerBuilder::new();
    container.set_class_registry(decorated_service_locator_classes());

    container
        .register("service", Some(SERVICE_LOCATOR_CLASS))
        .unwrap()
        .set_public(true)
        .set_arguments(PhpArray::list([Value::Array(PhpArray::new())]));
    container
        .register("decorator", Some(&decorated_service_locator))
        .unwrap()
        .set_decorated_service(Some("service"), None, 0, InvalidBehavior::Exception)
        .unwrap()
        .set_autowired(true)
        .set_public(true);
    container
        .set_alias(SERVICE_LOCATOR_CLASS, "decorator.inner")
        .unwrap()
        .set_public(true);
    container
        .register("user_service", Some(&decorated_service_locator))
        .unwrap()
        .set_autowired(true);

    container.compile(false).unwrap();

    assert!(instance_of(
        &get(&mut container, "service"),
        &decorated_service_locator
    ));
    assert!(instance_of(
        &get(&mut container, SERVICE_LOCATOR_CLASS),
        SERVICE_LOCATOR_CLASS
    ));
    let service = get(&mut container, "service");
    assert!(service.identical(&get(&mut container, "decorator")));
}
