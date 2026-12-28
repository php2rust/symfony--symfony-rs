//! `ContainerBuilderTest::testAlmostCircular` and
//! `PhpDumperTest::testAlmostCircular` at symfony/dependency-injection
//! 7e8d8611, on `Fixtures/containers/container_almost_circular.php`
//! (`scenarios::almost_circular`): compiled by the builder (shared, as
//! the closures of its iterators reach it), and compiled by the emitter
//! with the `NullDumper` (lazy services created as any other). The
//! comparison of the PHP text is left out (owner, December 16).
//!
//! Upstream: symfony/dependency-injection Tests/ContainerBuilderTest.php
//! Upstream: symfony/dependency-injection Tests/Dumper/PhpDumperTest.php

#![allow(non_snake_case, reason = "PHPUnit's test names")]
#![allow(clippy::unwrap_used, reason = "tests")]

use php_dumper_fixture::classes::registry;
use php_dumper_fixture::{almost_circular_private, almost_circular_public};
use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use rstest::rstest;
use symfony_dependency_injection::InvalidBehavior;
use symfony_dependency_injection::service_object::call_method;

/// `$object->$name`.
fn property(object: &Value, name: &str) -> Value {
    object
        .as_object()
        .and_then(|o| o.properties().get(&name.into()).cloned())
        .unwrap_or_default()
}

/// `new \stdClass()`.
fn std_class() -> Value {
    StdClass::object(PhpArray::new())
}

/// `assertEquals($expected, $actual)`.
#[track_caller]
fn assert_equals(expected: &Value, actual: &Value) {
    assert!(loose_equals(expected, actual), "{expected:?} != {actual:?}");
}

/// `$value instanceof \stdClass`.
fn is_std_class(value: &Value) -> bool {
    value
        .as_object()
        .is_some_and(|o| o.class() == "stdClass" || o.instance_of("stdClass"))
}

/// The assertions both tests make, with `get` as `$container->get()`.
fn assert_almost_circular(get: &mut dyn FnMut(&str) -> Value) {
    let entity_manager = get("doctrine.entity_manager");
    assert_equals(&std_class(), &entity_manager);

    let p_a = get("pA");
    assert_equals(&std_class(), &p_a);

    let logger = get("monolog.logger");
    assert_equals(&std_class(), &property(&logger, "handler"));

    let logger_inline = get("monolog_inline.logger");
    assert_equals(&std_class(), &property(&logger_inline, "handler"));

    let first = get("foo");
    let first_again = property(&property(&property(&first, "bar"), "foobar"), "foo");
    assert!(first.identical(&first_again));

    let second = get("foo2");
    let second_again = property(&property(&property(&second, "bar"), "foobar"), "foo");
    assert!(second.identical(&second_again));

    let foobar4 = get("foobar4");
    assert_eq!(
        PhpArray::new(),
        foobar4.as_object().map(|o| o.properties()).unwrap()
    );

    let foo5 = get("foo5");
    assert!(foo5.identical(&property(&property(&foo5, "bar"), "foo")));

    let manager = get("manager");
    assert_equals(&std_class(), &manager);

    let manager = get("manager2");
    assert_equals(&std_class(), &manager);

    let foo6 = get("foo6");
    assert_equals(&StdClass::object(php_array!["bar6" => std_class()]), &foo6);

    assert!(is_std_class(&get("root")));

    let manager3 = get("manager3");
    let listener3 = get("listener3");
    assert!(
        manager3.identical(&property(&listener3, "manager")),
        "Both should identically be the manager3 service"
    );

    let listener4 = get("listener4");
    assert!(is_std_class(&listener4));

    let loop6 = get("loop6");
    let end = ["loop2", "loop3", "loop1", "loop6"]
        .into_iter()
        .fold(loop6.clone(), |object, key| {
            call_method(&object, "offsetGet", &[Value::from(key)]).unwrap()
        });
    assert!(loop6.identical(&end));
}

/// `ContainerBuilderTest`.
mod container_builder_test {
    use std::sync::{Arc, Mutex};

    use php_dumper_fixture::scenarios::almost_circular;
    use rstest::rstest;
    use symfony_dependency_injection::{ContainerInterface, InvalidBehavior};

    use super::assert_almost_circular;

    /// `ContainerBuilderTest::testAlmostCircular`.
    #[rstest]
    #[case::public(true)]
    #[case::private(false)]
    fn testAlmostCircular(#[case] public: bool) {
        let shared = Arc::new(Mutex::new(almost_circular(public).unwrap()));
        shared.lock().unwrap().set_shared(Arc::downgrade(&shared));
        shared.lock().unwrap().compile(false).unwrap();

        assert_almost_circular(&mut |id| {
            shared
                .get(id, InvalidBehavior::Exception)
                .unwrap()
                .unwrap_or_default()
        });
    }
}

/// `PhpDumperTest::testAlmostCircular`.
#[rstest]
#[case::public(true)]
#[case::private(false)]
fn testAlmostCircular(#[case] public: bool) {
    let container = if public {
        almost_circular_public::container(registry()).unwrap()
    } else {
        almost_circular_private::container(registry()).unwrap()
    };

    assert_almost_circular(&mut |id| {
        container
            .get(id, InvalidBehavior::Exception)
            .unwrap()
            .unwrap_or_default()
    });
}
