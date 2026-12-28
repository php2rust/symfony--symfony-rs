//! The tests of Tests/Argument/LazyClosureTest.php at
//! symfony/dependency-injection 7e8d8611 that also run on the dumped
//! container: each runs on the shared `ContainerBuilder` and on the
//! container the emitter compiled from it (`new
//! \Symfony_DI_LazyClosure_...()`). The other tests of the class are in
//! crates/dependency-injection/tests/lazy_closure_test.rs.
//!
//! Upstream: symfony/dependency-injection Tests/Argument/LazyClosureTest.php

#![allow(non_snake_case, reason = "PHPUnit's test names")]
#![allow(clippy::unwrap_used, reason = "tests")]

use std::sync::{Arc, Mutex};

use php_dumper_fixture::classes::{INHERITED_STATIC_CALLABLE, registry};
use php_dumper_fixture::scenarios::{
    lazy_closure_never_return_type, lazy_closure_static_in_nullable_or_union,
    lazy_closure_static_method,
};
use php2rs_compatibility_tools::value::Value;
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::service_object::call_method;
use symfony_dependency_injection::{Container, ContainerBuilder, Error, InvalidBehavior, Result};

/// The builder (shared, as a lazy closure needs it) or the compiled
/// container.
enum TestContainer {
    Builder(Arc<Mutex<ContainerBuilder>>),
    Compiled(Arc<Container>),
}

impl TestContainer {
    /// `$container->get($id)`; the builder's lock is released before the
    /// service is used.
    fn get(&self, id: &str) -> Value {
        match self {
            Self::Builder(builder) => builder
                .lock()
                .unwrap()
                .get(id, InvalidBehavior::Exception)
                .unwrap()
                .unwrap_or_default(),
            Self::Compiled(container) => container
                .get(id, InvalidBehavior::Exception)
                .unwrap()
                .unwrap_or_default(),
        }
    }

    /// `$container->initialized($id)`.
    fn initialized(&self, id: &str) -> bool {
        match self {
            Self::Builder(builder) => builder.lock().unwrap().initialized(id),
            Self::Compiled(container) => container.initialized(id),
        }
    }
}

/// `[$container, new \Symfony_DI_LazyClosure_...()]`.
fn containers(
    build: fn() -> Result<ContainerBuilder>,
    compiled: fn(
        Arc<symfony_dependency_injection::class_metadata::ClassRegistry>,
    ) -> Result<Arc<Container>>,
) -> [TestContainer; 2] {
    let shared = Arc::new(Mutex::new(build().unwrap()));
    shared.lock().unwrap().set_shared(Arc::downgrade(&shared));
    [
        TestContainer::Builder(shared),
        TestContainer::Compiled(compiled(registry()).unwrap()),
    ]
}

/// `$closure()`.
fn invoke(closure: &Value) -> std::result::Result<Value, Error> {
    Closure::from_value(closure).unwrap().invoke(&[])
}

fn is_inherited_static_callable(value: &Value) -> bool {
    value
        .as_object()
        .is_some_and(|o| o.class() == INHERITED_STATIC_CALLABLE)
}

#[test]
fn testLazyClosureWithStaticMethod() {
    for container in containers(
        lazy_closure_static_method,
        php_dumper_fixture::lazy_closure_static_method::container,
    ) {
        let closure = container.get("closure");
        let adapter = container.get("adapter");

        assert!(!container.initialized("target"));
        assert!(is_inherited_static_callable(&invoke(&closure).unwrap()));
        assert!(container.initialized("target"));
        assert!(is_inherited_static_callable(
            &call_method(&adapter, "foo", &[]).unwrap()
        ));
    }
}

#[test]
fn testLazyClosureWithStaticInNullableOrUnionReturnType() {
    for container in containers(
        lazy_closure_static_in_nullable_or_union,
        php_dumper_fixture::lazy_closure_static_in_nullable_or_union::container,
    ) {
        assert!(is_inherited_static_callable(
            &invoke(&container.get("nullable")).unwrap()
        ));
        assert!(is_inherited_static_callable(
            &invoke(&container.get("union")).unwrap()
        ));
    }
}

#[test]
fn testLazyClosureWithNeverReturnType() {
    for container in containers(
        lazy_closure_never_return_type,
        php_dumper_fixture::lazy_closure_never_return_type::container,
    ) {
        let closure = container.get("closure");
        let adapter = container.get("adapter");
        let callbacks: [&dyn Fn() -> std::result::Result<Value, Error>; 2] =
            [&|| invoke(&closure), &|| {
                call_method(&adapter, "__invoke", &[])
            }];

        assert!(!container.initialized("target"));
        for callback in callbacks {
            match callback() {
                Err(e) if e.class() == "DomainException" => {
                    assert_eq!("Call failed.", e.message());
                    assert!(container.initialized("target"));
                }
                _ => panic!("The callable did not throw."),
            }
        }
    }
}
