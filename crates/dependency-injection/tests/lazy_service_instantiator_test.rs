//! Tests/LazyProxy/Instantiator/LazyServiceInstantiatorTest.php,
//! RealServiceInstantiatorTest.php and
//! Tests/LazyProxy/PhpDumper/NullDumperTest.php at
//! symfony/dependency-injection 7e8d8611. Names and assertions are
//! PHPUnit's.
//!
//! testNullDumper leaves out the two `getProxyFactoryCode()` and
//! `getProxyCode()` checks: they read PHP text only, which the Rust
//! emitter replaces (owner, December 16).
//!
//! Upstream: symfony/dependency-injection Tests/LazyProxy/Instantiator/LazyServiceInstantiatorTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, MethodMetadata,
};
use php2rs_rustfony_dependency_injection::container::Container;
use php2rs_rustfony_dependency_injection::definition::Definition;
use php2rs_rustfony_dependency_injection::lazy_proxy::{
    DumperInterface, InstantiatorInterface, LazyServiceInstantiator, NullDumper,
    RealServiceInstantiator,
};
use php2rs_rustfony_dependency_injection::object::downcast;
use php2rs_rustfony_dependency_injection::service_object::{ServiceObject, call_method};

const ABSTRACT_SAY_CLASS: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\AbstractSayClass";
const LAZY_PROXIED_TEST_SERVICE: &str = "Symfony\\Component\\DependencyInjection\\Tests\\LazyProxy\\Instantiator\\LazyProxiedTestService";

fn classes() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    registry.add_class(
        ClassMetadata::class(ABSTRACT_SAY_CLASS)
            .with_abstract(true)
            .with_method(MethodMetadata::public("say")),
    );
    registry.add_class(
        ClassMetadata::class(LAZY_PROXIED_TEST_SERVICE)
            .with_method(MethodMetadata::public("create").with_static(true))
            .with_method(MethodMetadata::public("say")),
    );
    Arc::new(registry)
}

/// `LazyProxiedTestService::create()`.
fn lazy_proxied_test_service() -> Value {
    ServiceObject::new(LAZY_PROXIED_TEST_SERVICE)
        .method("say", |_, _| Ok(Value::from("hello")))
        .into_value()
}

#[test]
fn testInstantiateAbstractClassProxy() {
    let instantiator = LazyServiceInstantiator::new(classes());
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = calls.clone();
    // new class extends AbstractSayClass
    let instance = ServiceObject::new(ABSTRACT_SAY_CLASS)
        .method("say", move |_, _| {
            counter.fetch_add(1, Ordering::SeqCst);
            Ok(Value::from("Hello from the abstract class!"))
        })
        .into_value();

    let definition = Definition::new(Some(ABSTRACT_SAY_CLASS), PhpArray::new());
    definition.set_lazy(true);

    let proxy = instantiator
        .instantiate_proxy(
            &*Container::new(None),
            &definition,
            "foo",
            Box::new(move || Ok(instance.clone())),
        )
        .unwrap();

    assert_eq!(0, calls.load(Ordering::SeqCst));
    assert!(
        Value::from("Hello from the abstract class!")
            .identical(&call_method(&proxy, "say", &[]).unwrap())
    );
    assert_eq!(1, calls.load(Ordering::SeqCst));
}

#[test]
fn testInstantiateProxyWithFactoryAndLeadingBackslashClassName() {
    let instantiator = LazyServiceInstantiator::new(classes());
    let definition = Definition::new(
        Some(&format!("\\{LAZY_PROXIED_TEST_SERVICE}")),
        PhpArray::new(),
    );
    definition.set_factory(Value::Array(PhpArray::list([
        Value::from(LAZY_PROXIED_TEST_SERVICE),
        Value::from("create"),
    ])));
    definition.set_lazy(true);

    let proxy = instantiator
        .instantiate_proxy(
            &*Container::new(None),
            &definition,
            "foo",
            Box::new(|| Ok(lazy_proxied_test_service())),
        )
        .unwrap();

    assert!(
        downcast::<ServiceObject>(&proxy)
            .unwrap()
            .instance_of(LAZY_PROXIED_TEST_SERVICE)
    );
    assert!(Value::from("hello").identical(&call_method(&proxy, "say", &[]).unwrap()));
}

#[test]
fn testInstantiateProxy() {
    let instantiator = RealServiceInstantiator;
    let instance = php2rs_compatibility_tools::value::object::StdClass::object(PhpArray::new());
    let returned = instance.clone();

    assert!(
        instance.identical(
            &instantiator
                .instantiate_proxy(
                    &*Container::new(None),
                    &Definition::new(None, PhpArray::new()),
                    "foo",
                    Box::new(move || Ok(returned.clone())),
                )
                .unwrap()
        )
    );
}

#[test]
fn testNullDumper() {
    let dumper = NullDumper;
    let definition = Definition::new(Some("stdClass"), PhpArray::new());

    assert!(
        dumper
            .is_proxy_candidate(&definition, None)
            .unwrap()
            .is_none()
    );
}
