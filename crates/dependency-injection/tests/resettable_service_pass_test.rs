//! Tests/Compiler/ResettableServicePassTest.php at
//! symfony/dependency-injection v8.2.2. Names and assertions are
//! PHPUnit's.
//!
//! `$container->compile()` is `support::compile()` (nothing is
//! autowired). The fixture classes are class metadata.
//!
//! testNonSharedServiceIsResetThroughWeakMap gets services from a shared
//! builder (`service_container` is the factory of the resetter's map);
//! `ResettableService::$counter` is a thread-local counter.
//!
//! Upstream: symfony/dependency-injection Tests/Compiler/ResettableServicePassTest.php

use std::cell::Cell;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_dependency_injection::argument::IteratorArgument;
use php2rs_rustfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use php2rs_rustfony_dependency_injection::compiler::{Pass, PassType, ResettableServicePass};
use php2rs_rustfony_dependency_injection::service_object::call_method;
use php2rs_rustfony_dependency_injection::services_resetter::{self, SERVICES_RESETTER_CLASS};
use php2rs_rustfony_dependency_injection::{
    ContainerBuilder, Definition, ErrorKind, InvalidBehavior, Reference, Result, ServiceObject,
};

use crate::support;

const FIXTURES: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\";
const SERVICES_RESETTER: &str = SERVICES_RESETTER_CLASS;

fn f(short: &str) -> String {
    format!("{FIXTURES}{short}")
}

thread_local! {
    /// `ResettableService::$counter`.
    static COUNTER: Cell<usize> = const { Cell::new(0) };
}

/// `ResettableService`: `reset()` increments its counter.
fn resettable_service() -> ClassMetadata {
    let class = f("ResettableService");
    let reset_class = class.clone();
    ClassMetadata::class(&class).with_constructor(move |_| {
        Ok(ServiceObject::new(&reset_class)
            .method("reset", |_, _| {
                COUNTER.with(|c| c.set(c.get() + 1));
                Ok(Value::Null)
            })
            .into_value())
    })
}

/// The compiled builder, shared (`service_container` is the factory of
/// the resetter's map).
fn shared(container: ContainerBuilder) -> Arc<Mutex<ContainerBuilder>> {
    let container = Arc::new(Mutex::new(container));
    container
        .lock()
        .unwrap()
        .set_shared(Arc::downgrade(&container));
    container
}

/// `$container->get($id)`: the lock is released before the service is
/// used, as the service's iterators get services from the builder.
fn get(container: &Arc<Mutex<ContainerBuilder>>, id: &str) -> Value {
    container
        .lock()
        .unwrap()
        .get(id, InvalidBehavior::Exception)
        .unwrap()
        .unwrap()
}

/// A container that knows the fixture classes.
fn container() -> ContainerBuilder {
    let mut registry = ClassRegistry::new();
    for class in [
        f("ClearableService"),
        f("MultiResettableService"),
        f("ShutdownAwareService"),
    ] {
        registry.add_class(ClassMetadata::class(&class));
    }
    registry.add_class(resettable_service());
    services_resetter::register_classes(&mut registry);
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container
}

fn register_resetter(container: &mut ContainerBuilder) {
    container
        .register("services_resetter", Some(SERVICES_RESETTER))
        .unwrap()
        .set_public(true)
        .set_arguments(PhpArray::list([Value::Null, Value::Array(PhpArray::new())]));
}

/// `addCompilerPass(new ResettableServicePass())`, then `compile()`.
fn compile(container: &mut ContainerBuilder) -> Result<()> {
    container
        .add_compiler_pass(
            Pass::new(ResettableServicePass),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();
    support::compile(container, false)
}

fn ignore_uninitialized(id: &str) -> Value {
    Value::from(Reference::with_behavior(
        id,
        InvalidBehavior::IgnoreUninitialized,
    ))
}

#[track_caller]
fn assert_iterator(expected: &[(&str, Value)], actual: &Value) {
    let actual = IteratorArgument::from_value(actual).unwrap();
    assert!(!actual.is_tagged());
    let values = actual.values();
    let keys: Vec<String> = values
        .keys()
        .map(|k| String::from_utf8_lossy(&k.bytes()).into_owned())
        .collect();
    assert_eq!(expected.iter().map(|(k, _)| *k).collect::<Vec<_>>(), keys);
    for ((_, e), a) in expected.iter().zip(values.values()) {
        assert_eq!(Reference::from_value(e), Reference::from_value(a));
    }
}

/// `[$method, $optional, $onShutdown]`.
fn reset_method(method: &str, optional: bool, on_shutdown: Option<&str>) -> Value {
    Value::Array(php_array![
        method,
        optional,
        on_shutdown.map_or(Value::Null, Value::from),
    ])
}

/// A list of required reset methods.
fn methods(names: &[&str]) -> Value {
    Value::Array(PhpArray::list(
        names.iter().map(|name| reset_method(name, false, None)),
    ))
}

#[test]
fn testCompilerPass() {
    let mut container = container();
    container
        .register("one", Some(&f("ResettableService")))
        .unwrap()
        .set_public(true)
        .add_tag("kernel.reset", php_array!["method" => "reset"]);
    container
        .register("two", Some(&f("ClearableService")))
        .unwrap()
        .set_public(true)
        .add_tag("kernel.reset", php_array!["method" => "clear"]);
    container
        .register("three", Some(&f("MultiResettableService")))
        .unwrap()
        .set_public(true)
        .add_tag("kernel.reset", php_array!["method" => "resetFirst"])
        .add_tag("kernel.reset", php_array!["method" => "resetSecond"]);

    register_resetter(&mut container);
    compile(&mut container).unwrap();

    let definition = container.get_definition("services_resetter").unwrap();

    let arguments = definition.arguments();
    assert_eq!(2, arguments.len());
    assert_iterator(
        &[
            ("one", ignore_uninitialized("one")),
            ("two", ignore_uninitialized("two")),
            ("three", ignore_uninitialized("three")),
        ],
        arguments.get(&Key::Int(0)).unwrap(),
    );
    assert!(
        Value::Array(php_array![
            "one" => methods(&["reset"]),
            "two" => methods(&["clear"]),
            "three" => methods(&["resetFirst", "resetSecond"]),
        ])
        .identical(arguments.get(&Key::Int(1)).unwrap())
    );
}

#[test]
fn testShutdownMetadata() {
    for on_shutdown in [Some("flag"), Some("only"), None] {
        for is_shared in [true, false] {
            let mut container = container();
            let mut attributes = php_array!["method" => "reset"];
            if let Some(mode) = on_shutdown {
                attributes.insert("on_shutdown", Value::from(mode));
            }
            container
                .register("service", Some(&f("ShutdownAwareService")))
                .unwrap()
                .set_public(true)
                .set_shared(is_shared)
                .add_tag("kernel.reset", attributes);
            register_resetter(&mut container);

            compile(&mut container).unwrap();

            let method = reset_method("reset", false, on_shutdown);
            let (expected, actual) = if is_shared {
                (
                    php_array!["service" => php_array![method]],
                    container
                        .get_definition("services_resetter")
                        .unwrap()
                        .argument(1)
                        .unwrap(),
                )
            } else {
                (
                    php_array![php_array!["method" => method]],
                    Value::Array(
                        container
                            .get_definition("service")
                            .unwrap()
                            .tag("container.tracked_for_reset"),
                    ),
                )
            };
            assert!(Value::Array(expected).identical(&actual), "{actual:?}");
        }
    }
}

#[test]
fn testInvalidShutdownMode() {
    for on_shutdown in [
        Value::Bool(true),
        Value::Bool(false),
        Value::from("invalid"),
        Value::from(""),
        Value::Int(1),
        Value::Array(PhpArray::new()),
    ] {
        let mut container = container();
        container
            .register("service", Some(&f("ShutdownAwareService")))
            .unwrap()
            .add_tag(
                "kernel.reset",
                php_array!["method" => "reset", "on_shutdown" => on_shutdown],
            );
        container
            .register("services_resetter", Some(SERVICES_RESETTER))
            .unwrap()
            .set_arguments(PhpArray::list([Value::Null, Value::Array(PhpArray::new())]));

        let e = compile(&mut container).unwrap_err();
        assert!(e.is(&ErrorKind::Runtime));
        assert_eq!(
            "The \"on_shutdown\" attribute of tag \"kernel.reset\" on service \"service\" must be \"flag\" or \"only\".",
            e.message()
        );
    }
}

#[test]
fn testMissingMethod() {
    let mut container = container();
    container
        .register(&f("ResettableService"), None)
        .unwrap()
        .add_tag("kernel.reset", PhpArray::new());
    container
        .register("services_resetter", Some(SERVICES_RESETTER))
        .unwrap()
        .set_arguments(PhpArray::list([Value::Null, Value::Array(PhpArray::new())]));

    let e = compile(&mut container).unwrap_err();
    assert!(e.is(&ErrorKind::Runtime));
    assert_eq!(
        "Tag \"kernel.reset\" requires the \"method\" attribute to be set on service \"Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\ResettableService\".",
        e.message()
    );
}

#[test]
fn testIgnoreInvalidMethod() {
    for attributes in [
        php_array!["method" => "missingMethod", "on_invalid" => "ignore"],
        php_array!["method" => "?missingMethod"],
    ] {
        let mut container = container();
        container
            .register(&f("ResettableService"), None)
            .unwrap()
            .set_public(true)
            .add_tag("kernel.reset", attributes);
        register_resetter(&mut container);

        compile(&mut container).unwrap();

        let mut expected = PhpArray::new();
        expected.insert(
            f("ResettableService").as_str(),
            Value::Array(PhpArray::list([reset_method("missingMethod", true, None)])),
        );
        assert!(
            Value::Array(expected).identical(
                &container
                    .get_definition("services_resetter")
                    .unwrap()
                    .argument(1)
                    .unwrap()
            )
        );

        let container = shared(container);
        let _resettable = get(&container, &f("ResettableService"));
        let resetter = get(&container, "services_resetter");
        call_method(&resetter, "reset", &[]).unwrap();
    }
}

#[test]
fn testCompilerPassWithNonSharedServices() {
    let mut container = container();
    container
        .register("shared", Some(&f("ResettableService")))
        .unwrap()
        .set_public(true)
        .add_tag("kernel.reset", php_array!["method" => "reset"]);
    container
        .register("non_shared", Some(&f("ClearableService")))
        .unwrap()
        .set_public(true)
        .set_shared(false)
        .add_tag("kernel.reset", php_array!["method" => "clear"]);

    register_resetter(&mut container);
    compile(&mut container).unwrap();

    let definition = container.get_definition("services_resetter").unwrap();

    // Non-shared services should NOT be in the IteratorArgument
    assert_iterator(
        &[("shared", ignore_uninitialized("shared"))],
        &definition.argument(0).unwrap(),
    );

    // Methods should only contain shared services
    assert!(
        Value::Array(php_array!["shared" => methods(&["reset"])])
            .identical(&definition.argument(1).unwrap())
    );

    // A Definition with factory [service_container, getResetMap] should be passed as 3rd argument
    let arg2 = Definition::from_value(&definition.argument(2).unwrap()).unwrap();
    assert_eq!(Some("WeakMap".to_string()), arg2.class());
    assert_factory(&arg2);

    // Non-shared service should have container.tracked_for_reset tag
    assert!(
        Value::Array(PhpArray::list([Value::Array(
            php_array!["method" => reset_method("clear", false, None)]
        )]))
        .identical(&Value::Array(
            container
                .get_definition("non_shared")
                .unwrap()
                .tag("container.tracked_for_reset")
        ))
    );
}

#[track_caller]
fn assert_factory(definition: &Definition) {
    let Value::Array(factory) = definition.factory() else {
        panic!("no factory");
    };
    assert_eq!(2, factory.len());
    assert_eq!(
        Some(&Reference::new("service_container")),
        Reference::from_value(factory.get(&Key::Int(0)).unwrap())
    );
    assert!(Value::from("getResetMap").identical(factory.get(&Key::Int(1)).unwrap()));
}

#[test]
fn testCompilerPassWithOnlyNonSharedServices() {
    let mut container = container();
    container
        .register("non_shared", Some(&f("ResettableService")))
        .unwrap()
        .set_public(true)
        .set_shared(false)
        .add_tag("kernel.reset", php_array!["method" => "reset"]);

    register_resetter(&mut container);
    compile(&mut container).unwrap();

    // services_resetter should still exist even with only non-shared services
    assert!(container.has("services_resetter"));

    let definition = container.get_definition("services_resetter").unwrap();

    // IteratorArgument should be empty
    assert_iterator(&[], &definition.argument(0).unwrap());

    // Methods should be empty (non-shared methods are in the container.tracked_for_reset tag)
    assert!(Value::Array(PhpArray::new()).identical(&definition.argument(1).unwrap()));

    // A Definition with factory should be passed
    let arg2 = Definition::from_value(&definition.argument(2).unwrap()).unwrap();
    assert_factory(&arg2);
}

#[test]
fn testCompilerPassWithNonSharedMultipleResetMethods() {
    let mut container = container();
    container
        .register("non_shared", Some(&f("ResettableService")))
        .unwrap()
        .set_public(true)
        .set_shared(false)
        .add_tag("kernel.reset", php_array!["method" => "reset"])
        .add_tag("kernel.reset", php_array!["method" => "clear"]);

    register_resetter(&mut container);
    compile(&mut container).unwrap();

    assert!(
        Value::Array(PhpArray::list([
            Value::Array(php_array!["method" => reset_method("reset", false, None)]),
            Value::Array(php_array!["method" => reset_method("clear", false, None)]),
        ]))
        .identical(&Value::Array(
            container
                .get_definition("non_shared")
                .unwrap()
                .tag("container.tracked_for_reset")
        ))
    );
}

#[test]
fn testCompilerPassWithNonSharedOnInvalidIgnore() {
    let mut container = container();
    container
        .register("non_shared", Some(&f("ResettableService")))
        .unwrap()
        .set_public(true)
        .set_shared(false)
        .add_tag(
            "kernel.reset",
            php_array!["method" => "reset", "on_invalid" => "ignore"],
        );

    register_resetter(&mut container);
    compile(&mut container).unwrap();

    assert!(
        Value::Array(PhpArray::list([Value::Array(
            php_array!["method" => reset_method("reset", true, None)]
        )]))
        .identical(&Value::Array(
            container
                .get_definition("non_shared")
                .unwrap()
                .tag("container.tracked_for_reset")
        ))
    );
}

#[test]
fn testCompilerPassWithoutResetters() {
    let mut container = container();
    container
        .register("services_resetter", Some(SERVICES_RESETTER))
        .unwrap()
        .set_arguments(PhpArray::list([Value::Null, Value::Array(PhpArray::new())]));

    compile(&mut container).unwrap();

    assert!(!container.has("services_resetter"));
}

#[test]
fn testNonSharedServiceIsResetThroughWeakMap() {
    let mut container = container();
    container
        .register("non_shared", Some(&f("ResettableService")))
        .unwrap()
        .set_public(true)
        .set_shared(false)
        .add_tag("kernel.reset", php_array!["method" => "reset"]);

    register_resetter(&mut container);
    compile(&mut container).unwrap();
    let container = shared(container);

    COUNTER.with(|c| c.set(0));

    let instance = get(&container, "non_shared");

    let resetter = get(&container, "services_resetter");
    call_method(&resetter, "reset", &[]).unwrap();

    assert_eq!(1, COUNTER.with(Cell::get));
    drop(instance);
}
