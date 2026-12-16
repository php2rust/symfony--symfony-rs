//! Tests/Argument/LazyClosureTest.php at symfony/dependency-injection
//! 9b34cad8. Names and assertions are PHPUnit's. `LazyClosure::getCode()`
//! is [`ContainerBuilder::lazy_closure`], which evaluates the code
//! upstream writes; its checks are the same. The fixture interfaces are
//! class metadata.
//!
//! Pending:
//! - testMagicGetThrows: a lazy closure is a Rust closure value, which has
//!   no `__get()`;
//! - testLazyClosureWithStaticMethod,
//!   testLazyClosureWithStaticInNullableOrUnionReturnType,
//!   testLazyClosureWithNeverReturnType: each also runs on the dumped
//!   container, and the emitter does not write lazy closures yet.
//!
//! Upstream: symfony/dependency-injection Tests/Argument/LazyClosureTest.php

use std::sync::Arc;

use php_value::object::StdClass;
use php_value::{PhpArray, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::{ContainerBuilder, Definition, ErrorKind};

const NS: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Argument\\";

fn c(short: &str) -> String {
    format!("{NS}{short}")
}

fn container() -> ContainerBuilder {
    let mut registry = ClassRegistry::new();
    registry.add_class(ClassMetadata::class(&c("LazyClosureTest")));
    registry.add_class(
        ClassMetadata::interface(&c("FunctionalInterface"))
            .with_method(MethodMetadata::public("foo")),
    );
    registry.add_class(
        ClassMetadata::interface(&c("NonFunctionalInterface"))
            .with_method(MethodMetadata::public("foo"))
            .with_method(MethodMetadata::public("bar")),
    );
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container
}

#[track_caller]
fn assert_runtime_exception(
    container: &mut ContainerBuilder,
    callable: &PhpArray,
    class: &str,
    id: &str,
    message: &str,
) {
    let e = container
        .lazy_closure(callable, class, Some(id))
        .unwrap_err();
    assert!(e.is(&ErrorKind::Runtime), "{e}");
    assert_eq!(message, e.message());
}

#[test]
fn testThrowsWhenNotUsingInterface() {
    assert_runtime_exception(
        &mut container(),
        &PhpArray::list([StdClass::object(PhpArray::new()), Value::from("bar")]),
        &c("LazyClosureTest"),
        "foo",
        "Cannot create adapter for service \"foo\" because \"Symfony\\Component\\DependencyInjection\\Tests\\Argument\\LazyClosureTest\" is not an interface.",
    );
}

#[test]
fn testThrowsOnNonFunctionalInterface() {
    assert_runtime_exception(
        &mut container(),
        &PhpArray::list([StdClass::object(PhpArray::new()), Value::from("bar")]),
        &c("NonFunctionalInterface"),
        "foo",
        "Cannot create adapter for service \"foo\" because interface \"Symfony\\Component\\DependencyInjection\\Tests\\Argument\\NonFunctionalInterface\" doesn't have exactly one method.",
    );
}

#[test]
fn testThrowsOnUnknownMethodInInterface() {
    assert_runtime_exception(
        &mut container(),
        &PhpArray::list([
            Definition::with_class(&c("FunctionalInterface")).to_value(),
            Value::from("bar"),
        ]),
        "Closure",
        "bar",
        "Cannot create lazy closure for service \"bar\" because its corresponding callable is invalid.",
    );
}
