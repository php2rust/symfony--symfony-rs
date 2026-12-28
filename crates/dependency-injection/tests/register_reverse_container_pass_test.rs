//! Tests/Compiler/RegisterReverseContainerPassTest.php at
//! symfony/dependency-injection 7e8d8611.
//!
//! `compile()` is `support::compile()` (nothing is autowired).
//!
//! testPublicServices and testReversibleServices compile a shared
//! builder whose class registry has the `ReverseContainer` and
//! `ServiceLocator` constructors; the builder lock is released before
//! `getId()`/`getService()`, which reach the builder again.
//! `fills_the_locator_argument` runs the pass alone on their container.
//!
//! Upstream: symfony/dependency-injection Tests/Compiler/RegisterReverseContainerPassTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_dependency_injection::argument::ServiceLocatorArgument;
use php2rs_rustfony_dependency_injection::class_metadata::ClassRegistry;
use php2rs_rustfony_dependency_injection::compiler::{
    CompilerPassInterface, Pass, PassType, RegisterReverseContainerPass,
};
use php2rs_rustfony_dependency_injection::{
    ContainerBuilder, InvalidBehavior, Reference, reverse_container, service_locator,
};
use rstest::{fixture, rstest};

use crate::support;

#[test]
fn testCompileRemovesUnusedServices() {
    let mut container = ContainerBuilder::new();
    container.register("foo", Some("stdClass")).unwrap();
    container
        .register(
            "reverse_container",
            Some("Symfony\\Component\\DependencyInjection\\ReverseContainer"),
        )
        .unwrap()
        .add_argument(Reference::new("service_container"))
        .add_argument(ServiceLocatorArgument::new(PhpArray::new()).to_value())
        .set_public(true);

    container
        .add_compiler_pass(
            Pass::new(RegisterReverseContainerPass::new(true)),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();
    support::compile(&mut container, false).unwrap();

    assert!(!container.has("foo"));
}

/// testReversibleServices's container, with the pass run before removing.
#[test]
fn fills_the_locator_argument() {
    let mut container = ContainerBuilder::new();
    container
        .register("bar", Some("stdClass"))
        .unwrap()
        .set_property("foo", Reference::new("foo"))
        .set_public(true);
    container
        .register("foo", Some("stdClass"))
        .unwrap()
        .add_tag("container.reversible", PhpArray::new());
    let locator = ServiceLocatorArgument::new(PhpArray::new());
    container
        .register(
            "reverse_container",
            Some("Symfony\\Component\\DependencyInjection\\ReverseContainer"),
        )
        .unwrap()
        .add_argument(Reference::new("service_container"))
        .add_argument(locator.to_value())
        .set_public(true);

    RegisterReverseContainerPass::new(true)
        .process(&mut container)
        .unwrap();

    let values = locator.values();
    let ids: Vec<Key> = values.keys().cloned().collect();
    assert_eq!(vec![Key::from("foo"), Key::from("reverse_container")], ids);
    let foo = Reference::from_value(values.get(&Key::from("foo")).unwrap()).unwrap();
    assert_eq!(InvalidBehavior::IgnoreUninitialized, foo.invalid_behavior());

    RegisterReverseContainerPass::new(false)
        .process(&mut container)
        .unwrap();
    let values = locator.values();
    assert_eq!(1, values.len());
    let foo: &Value = values.get(&Key::from("foo")).unwrap();
    assert_eq!(
        InvalidBehavior::Exception,
        Reference::from_value(foo).unwrap().invalid_behavior()
    );
}

const REVERSE_CONTAINER: &str = "Symfony\\Component\\DependencyInjection\\ReverseContainer";

/// A shared builder that can create the `ReverseContainer` service.
#[fixture]
fn shared() -> Arc<Mutex<ContainerBuilder>> {
    let mut registry = ClassRegistry::new();
    service_locator::register_classes(&mut registry);
    reverse_container::register_classes(&mut registry);
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    let shared = Arc::new(Mutex::new(container));
    shared.lock().unwrap().set_shared(Arc::downgrade(&shared));
    shared
}

fn register_reverse_container(container: &mut ContainerBuilder) {
    container
        .register("reverse_container", Some(REVERSE_CONTAINER))
        .unwrap()
        .add_argument(Reference::new("service_container"))
        .add_argument(ServiceLocatorArgument::new(PhpArray::new()).to_value())
        .set_public(true);
}

/// The passes of both tests, then `compile()`.
fn compile_with_passes(container: &mut ContainerBuilder) {
    container
        .add_compiler_pass(
            Pass::new(RegisterReverseContainerPass::new(true)),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();
    container
        .add_compiler_pass(
            Pass::new(RegisterReverseContainerPass::new(false)),
            PassType::AfterRemoving,
            0,
        )
        .unwrap();
    support::compile(container, false).unwrap();
}

fn get(shared: &Arc<Mutex<ContainerBuilder>>, id: &str) -> Value {
    shared
        .lock()
        .unwrap()
        .get(id, InvalidBehavior::Exception)
        .unwrap()
        .unwrap()
}

fn call(object: &Value, method: &str, arguments: &[Value]) -> Value {
    object
        .as_object()
        .unwrap()
        .call_method(method, arguments)
        .unwrap()
        .unwrap()
}

#[rstest]
fn testPublicServices(shared: Arc<Mutex<ContainerBuilder>>) {
    {
        let mut container = shared.lock().unwrap();
        container
            .register("foo", Some("stdClass"))
            .unwrap()
            .set_public(true);
        register_reverse_container(&mut container);
        compile_with_passes(&mut container);
    }

    let foo = get(&shared, "foo");

    let reverse = get(&shared, "reverse_container");
    assert_eq!(
        Value::from("foo"),
        call(&reverse, "getId", std::slice::from_ref(&foo))
    );
    let reverse = get(&shared, "reverse_container");
    assert!(foo.identical(&call(&reverse, "getService", &[Value::from("foo")])));
}

#[rstest]
fn testReversibleServices(shared: Arc<Mutex<ContainerBuilder>>) {
    {
        let mut container = shared.lock().unwrap();
        container
            .register("bar", Some("stdClass"))
            .unwrap()
            .set_property("foo", Reference::new("foo"))
            .set_public(true);
        container
            .register("foo", Some("stdClass"))
            .unwrap()
            .add_tag("container.reversible", PhpArray::new());
        register_reverse_container(&mut container);
        compile_with_passes(&mut container);
    }

    let foo = get(&shared, "bar")
        .as_object()
        .unwrap()
        .properties()
        .get(&Key::from("foo"))
        .cloned()
        .unwrap();

    let reverse = get(&shared, "reverse_container");
    assert_eq!(
        Value::from("foo"),
        call(&reverse, "getId", std::slice::from_ref(&foo))
    );
    let reverse = get(&shared, "reverse_container");
    assert!(foo.identical(&call(&reverse, "getService", &[Value::from("foo")])));
}
