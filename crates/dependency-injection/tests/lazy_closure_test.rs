//! Tests/Argument/LazyClosureTest.php at symfony/dependency-injection
//! v8.2.3. Names and assertions are PHPUnit's. `LazyClosure::getCode()`
//! is [`ContainerBuilder::lazy_closure`], which evaluates the code
//! upstream writes; its checks are the same. The fixture interfaces are
//! class metadata.
//!
//! testMagicGetThrows reads a property of [`LazyClosure`] with
//! [`LazyClosure::get`] (`__get()`).
//!
//! testLazyClosureWithStaticMethod,
//! testLazyClosureWithStaticInNullableOrUnionReturnType and
//! testLazyClosureWithNeverReturnType also run on the dumped container:
//! they are in fixtures/php-dumper/tests/lazy_closure_test.rs.
//!
//! Upstream: symfony/dependency-injection Tests/Argument/LazyClosureTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_dependency_injection::argument::LazyClosure;
use php2rs_rustfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, MethodMetadata,
};
use php2rs_rustfony_dependency_injection::{ContainerBuilder, Definition, ErrorKind};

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
    registry.add_class(
        ClassMetadata::class(&c("MagicCallable")).with_method(MethodMetadata::public("__call")),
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
        "Cannot create lazy closure for service \"bar\" because method \"Symfony\\Component\\DependencyInjection\\Tests\\Argument\\FunctionalInterface::bar()\" does not exist.",
    );
}

#[test]
fn testThrowsOnMethodHandledByMagicCall() {
    assert_runtime_exception(
        &mut container(),
        &PhpArray::list([
            Definition::with_class(&c("MagicCallable")).to_value(),
            Value::from("foo"),
        ]),
        "Closure",
        "bar",
        "Cannot create lazy closure for service \"bar\" because method \"Symfony\\Component\\DependencyInjection\\Tests\\Argument\\MagicCallable::foo()\" does not exist. A lazy closure cannot forward calls to \"__call()\": if it comes from \"#[AutowireCallable]\" or \"#[AutowireMethodOf]\", pass \"lazy: false\" to create it eagerly.",
    );
}

#[test]
fn testMagicGetThrows() {
    let closure = LazyClosure::new(|| Ok(Value::Null));

    let error = closure.get("foo").unwrap_err();
    assert_eq!(&ErrorKind::InvalidArgument, error.kind());
    assert_eq!(
        "Cannot read property \"foo\" from a lazy closure.",
        error.message()
    );
}
