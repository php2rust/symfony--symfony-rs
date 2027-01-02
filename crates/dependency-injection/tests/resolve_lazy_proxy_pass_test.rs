//! Tests/Compiler/ResolveLazyProxyPassTest.php at
//! symfony/dependency-injection v8.2.3. Names and assertions are
//! PHPUnit's; the `TestWith` rows run in a loop. The fixture classes
//! are class metadata.
//!
//! Upstream: symfony/dependency-injection Tests/Compiler/ResolveLazyProxyPassTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_dependency_injection::argument::LazyProxyArgument;
use php2rs_rustfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, MethodMetadata,
};
use php2rs_rustfony_dependency_injection::compiler::{CompilerPassInterface, ResolveLazyProxyPass};
use php2rs_rustfony_dependency_injection::{
    ContainerBuilder, ErrorKind, InvalidBehavior, Reference,
};

use crate::support;

const NS: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\";

fn c(short: &str) -> String {
    format!("{NS}{short}")
}

/// A container with the service `foo`, whose argument is a lazy proxy of
/// `reference`.
fn container(reference: Reference, interfaces: &Value) -> ContainerBuilder {
    let mut registry = ClassRegistry::new();
    registry.add_class(ClassMetadata::class(&c("Foo")));
    registry.add_class(ClassMetadata::interface(&c("AInterface")));
    registry.add_class(ClassMetadata::class(&c("A")).with_interfaces(&[&c("AInterface")]));
    registry.add_class(
        ClassMetadata::interface(&c("LazyProxyTestInterface"))
            .with_method(MethodMetadata::public("getSelf")),
    );
    let mut final_implementation = ClassMetadata::class(&c("FinalLazyProxyImplementation"))
        .with_interfaces(&[&c("LazyProxyTestInterface")])
        .with_method(MethodMetadata::public("getSelf"));
    final_implementation.is_final = true;
    registry.add_class(final_implementation);

    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container
        .register("foo", Some(&c("Foo")))
        .unwrap()
        .set_public(true)
        .add_argument(LazyProxyArgument::new(reference, interfaces).unwrap());
    container
}

fn no_interfaces() -> Value {
    Value::Array(PhpArray::new())
}

fn typed(id: &str, type_: &str) -> Reference {
    Reference::typed(id, type_, InvalidBehavior::Exception, None, PhpArray::new())
}

fn argument(container: &ContainerBuilder) -> Value {
    container
        .get_definition("foo")
        .unwrap()
        .argument(0)
        .unwrap()
}

/// The id of the proxy: `(string) $argument->getValues()[2]`.
fn lazy_id(container: &ContainerBuilder) -> String {
    LazyProxyArgument::from_value(&argument(container))
        .unwrap()
        .resolved_reference()
        .unwrap()
        .id()
        .to_owned()
}

fn process(container: &mut ContainerBuilder) -> php2rs_rustfony_dependency_injection::Result<()> {
    ResolveLazyProxyPass::new().process(container)
}

#[track_caller]
fn assert_no_proxy(container: &ContainerBuilder) {
    assert!(
        container
            .get_definitions()
            .keys()
            .all(|id| !id.starts_with(".lazy."))
    );
}

#[track_caller]
fn assert_proxies(container: &ContainerBuilder, id: &str, interfaces: &[&str]) {
    let expected = PhpArray::list(
        interfaces
            .iter()
            .map(|i| Value::Array(php_array!["interface" => c(i)])),
    );
    assert!(Value::Array(expected).identical(&Value::Array(
        container.get_definition(id).unwrap().tag("proxy")
    )));
}

#[test]
fn testResolveLazyProxyArgument() {
    let mut container = container(Reference::new("a"), &no_interfaces());
    container.register("a", Some(&c("A"))).unwrap();

    process(&mut container).unwrap();

    let lazy_id = lazy_id(&container);
    assert!(lazy_id.starts_with(".lazy.a."), "{lazy_id}");
    assert_eq!(
        Some(c("A")),
        container.get_definition(&lazy_id).unwrap().class()
    );
}

#[test]
fn testResolveLazyProxyArgumentWithExplicitInterfaces() {
    let mut container = container(
        Reference::new("final_impl"),
        &Value::from(c("LazyProxyTestInterface")),
    );
    container
        .register("final_impl", Some(&c("FinalLazyProxyImplementation")))
        .unwrap();

    process(&mut container).unwrap();

    let lazy_id = lazy_id(&container);
    assert!(lazy_id.starts_with(".lazy.final_impl."), "{lazy_id}");
    assert_eq!(
        Some(c("FinalLazyProxyImplementation")),
        container.get_definition(&lazy_id).unwrap().class()
    );
    assert_proxies(&container, &lazy_id, &["LazyProxyTestInterface"]);
}

#[test]
fn testResolveLazyProxyArgumentWithIntersectionType() {
    let type_ = format!("{}&{}", c("AInterface"), c("LazyProxyTestInterface"));
    let mut container = container(typed("a", &type_), &no_interfaces());
    container.register("a", Some(&c("A"))).unwrap();

    process(&mut container).unwrap();

    let lazy_id = lazy_id(&container);
    assert!(lazy_id.starts_with(".lazy.a."), "{lazy_id}");
    assert_eq!(
        Some("object".to_string()),
        container.get_definition(&lazy_id).unwrap().class()
    );
    assert_proxies(
        &container,
        &lazy_id,
        &["AInterface", "LazyProxyTestInterface"],
    );
}

#[test]
fn testAlreadyLazyTargetIsNotProxied() {
    let reference = typed("a", &c("A"));
    let mut container = container(reference.clone(), &no_interfaces());
    container
        .register("a", Some(&c("A")))
        .unwrap()
        .set_lazy(true);

    process(&mut container).unwrap();

    assert_eq!(
        Some(&reference),
        Reference::from_value(&argument(&container))
    );
    assert_no_proxy(&container);
}

#[test]
fn testUnionTypeThrows() {
    let type_ = format!("{}|{}", c("A"), c("Foo"));
    let mut container = container(typed("a", &type_), &no_interfaces());
    container.register("a", Some(&c("A"))).unwrap();

    let e = process(&mut container).unwrap_err();
    assert!(e.is(&ErrorKind::Runtime), "{e:?}");
    assert_eq!(
        format!(
            "Cannot lazily proxy union type \"{type_}\" for service \"foo\"; configure the interface(s) that should be proxied instead."
        ),
        e.message()
    );
}

#[test]
fn testReferenceToMissingServiceThrows() {
    let mut container = container(Reference::new("missing"), &no_interfaces());

    let e = process(&mut container).unwrap_err();
    assert!(e.is(&ErrorKind::ServiceNotFound), "{e:?}");
    assert!(
        e.message().contains(
            "The service \"foo\" has a dependency on a non-existent service \"missing\"."
        ),
        "{}",
        e.message()
    );
}

#[test]
fn testOptionalReferenceToMissingServiceIsLeftUntouched() {
    for behavior in [InvalidBehavior::Ignore, InvalidBehavior::Null] {
        let reference = Reference::with_behavior("missing", behavior);
        let mut container = container(reference.clone(), &no_interfaces());

        process(&mut container).unwrap();

        assert_eq!(
            Some(&reference),
            Reference::from_value(&argument(&container))
        );
        assert_no_proxy(&container);
    }
}

#[test]
fn testOptionalReferenceToMissingServiceIsNullAfterCompilation() {
    for behavior in [InvalidBehavior::Ignore, InvalidBehavior::Null] {
        let mut container = container(
            Reference::with_behavior("missing", behavior),
            &no_interfaces(),
        );

        support::compile(&mut container, false).unwrap();

        assert!(argument(&container).is_null());
    }
}

#[test]
fn testTargetWithoutClassThrows() {
    let mut container = container(Reference::new("a"), &no_interfaces());
    container.register("a", None).unwrap().set_synthetic(true);

    let e = process(&mut container).unwrap_err();
    assert!(e.is(&ErrorKind::InvalidArgument), "{e:?}");
    assert_eq!(
        "Cannot create a lazy proxy for service \"a\" because it has no class; configure the interface(s) that should be proxied instead.",
        e.message()
    );
}

#[test]
fn testLazyProxyArgumentIsResolvedDuringCompilation() {
    let reference = typed("a", &c("A"));
    let mut container = container(reference.clone(), &no_interfaces());
    container.register("a", Some(&c("A"))).unwrap();

    support::compile(&mut container, false).unwrap();

    let argument = LazyProxyArgument::from_value(&argument(&container)).unwrap();
    assert_eq!(reference, argument.service());
    assert_eq!(PhpArray::new(), argument.interfaces());
    let lazy_id = lazy_id(&container);
    assert!(lazy_id.starts_with(".lazy.a."), "{lazy_id}");
    assert!(container.get_definition(&lazy_id).unwrap().is_lazy());
}
