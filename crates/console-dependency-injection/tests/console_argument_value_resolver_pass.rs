//! Tests/DependencyInjection/ConsoleArgumentValueResolverPassTest.php at
//! symfony/console. Names and assertions are PHPUnit's; `assertEquals()`
//! is `phpunit_equals`.
//!
//! Upstream: symfony/console Tests/DependencyInjection/ConsoleArgumentValueResolverPassTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_console_dependency_injection::ConsoleArgumentValueResolverPass;
use php2rs_rustfony_console_dependency_injection::services::{
    ArgumentResolverObject, register_traceable_resolvers,
};
use symfony_console::argument_resolver::value_resolver::builtin_type_value_resolver::BuiltinTypeValueResolver;
use symfony_console::argument_resolver::value_resolver::default_value_resolver::DefaultValueResolver;
use symfony_console::attribute::argument::Argument;
use symfony_console::attribute::reflection::reflection_member::Parameter;
use symfony_console::attribute::value_resolver::ValueResolver;
use symfony_console::command::invokable_command::Function;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::InputArgument;
use symfony_console::input::input_definition::InputDefinition;
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::{CompilerPassInterface, Pass, PassType};
use symfony_dependency_injection::container_interface::ContainerInterface;
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_dependency_injection::{ContainerBuilder, Definition, InvalidBehavior, Reference};
use symfony_stopwatch::Stopwatch;

const ARGUMENT_RESOLVER: &str = "Symfony\\Component\\Console\\ArgumentResolver\\ArgumentResolver";

const STOPWATCH: &str = "Symfony\\Component\\Stopwatch\\Stopwatch";

fn services() -> [(&'static str, PhpArray); 3] {
    [
        ("n3", PhpArray::new()),
        ("n1", php_array!["priority" => 200]),
        ("n2", php_array!["priority" => 100]),
    ]
}

fn references(ids: &[&str]) -> Value {
    Value::Array(PhpArray::list(
        ids.iter().map(|id| Value::from(Reference::new(*id))),
    ))
}

fn first_argument_values(definition: &Definition) -> Value {
    let argument = definition.argument(0).unwrap();
    Value::Array(IteratorArgument::from_value(&argument).unwrap().values())
}

#[test]
fn testServicesAreOrderedAccordingToPriority() {
    let expected = references(&["n1", "n2", "n3"]);

    let definition = Definition::new(
        Some(ARGUMENT_RESOLVER),
        PhpArray::list([Value::Array(PhpArray::new()), Value::Null]),
    );
    let mut container = ContainerBuilder::new();
    container
        .set_definition("console.argument_resolver", definition.clone())
        .unwrap();

    for (id, tag) in services() {
        container
            .register(id, None)
            .unwrap()
            .add_tag("console.argument_value_resolver", tag);
    }

    container
        .set_parameter("kernel.debug", Value::Bool(false))
        .unwrap();

    ConsoleArgumentValueResolverPass::new()
        .process(&mut container)
        .unwrap();
    assert!(phpunit_equals(
        &expected,
        &first_argument_values(&definition)
    ));

    assert!(!container.has_definition(".debug.console.value_resolver.n1"));
    assert!(!container.has_definition(".debug.console.value_resolver.n2"));
    assert!(!container.has_definition(".debug.console.value_resolver.n3"));
}

#[test]
fn testInDebugWithStopWatchDefinition() {
    let expected = references(&[
        ".debug.console.value_resolver.n1",
        ".debug.console.value_resolver.n2",
        ".debug.console.value_resolver.n3",
    ]);

    let definition = Definition::new(
        Some(ARGUMENT_RESOLVER),
        PhpArray::list([Value::Array(PhpArray::new()), Value::Null]),
    );
    let mut container = ContainerBuilder::new();
    container
        .register(
            "debug.stopwatch",
            Some("Symfony\\Component\\Stopwatch\\Stopwatch"),
        )
        .unwrap();
    container
        .set_definition("console.argument_resolver", definition.clone())
        .unwrap();

    for (id, tag) in services() {
        container
            .register(id, None)
            .unwrap()
            .add_tag("console.argument_value_resolver", tag);
    }

    container
        .set_parameter("kernel.debug", Value::Bool(true))
        .unwrap();

    ConsoleArgumentValueResolverPass::new()
        .process(&mut container)
        .unwrap();
    assert!(phpunit_equals(
        &expected,
        &first_argument_values(&definition)
    ));

    assert!(container.has_definition(".debug.console.value_resolver.n1"));
    assert!(container.has_definition(".debug.console.value_resolver.n2"));
    assert!(container.has_definition(".debug.console.value_resolver.n3"));

    assert!(container.has_definition("n1"));
    assert!(container.has_definition("n2"));
    assert!(container.has_definition("n3"));
}

#[test]
fn testInDebugDisabledResolverIsSkipped() {
    let mut registry = ClassRegistry::new();
    php2rs_rustfony_console_dependency_injection::register_classes(&mut registry);
    symfony_dependency_injection::service_locator::register_classes(&mut registry);
    register_traceable_resolvers(&mut registry, |_| Some(Arc::new(Stopwatch::default())));
    registry.add_class(
        ClassMetadata::class(STOPWATCH)
            .with_constructor(|_| Ok(ServiceObject::new(STOPWATCH).into_value())),
    );
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container
        .set_parameter("kernel.debug", Value::Bool(true))
        .unwrap();
    container
        .register("debug.stopwatch", Some(STOPWATCH))
        .unwrap();
    container
        .register("console.argument_resolver", Some(ARGUMENT_RESOLVER))
        .unwrap()
        .set_arguments(PhpArray::list([Value::Array(PhpArray::new()), Value::Null]))
        .set_public(true);
    for (id, class, priority) in [
        ("builtin", BuiltinTypeValueResolver::CLASS, 100),
        ("default", DefaultValueResolver::CLASS, -100),
    ] {
        container.register(id, Some(class)).unwrap().add_tag(
            "console.argument_value_resolver",
            php_array!["priority" => priority],
        );
    }
    container
        .add_compiler_pass(
            Pass::new(ConsoleArgumentValueResolverPass::new()),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();
    container.compile(false).unwrap();
    let container = Arc::new(Mutex::new(container));
    container
        .lock()
        .unwrap()
        .set_shared(Arc::downgrade(&container));

    let definition =
        InputDefinition::new(vec![InputArgument::simple("foo", None, "").unwrap().into()]).unwrap();
    let input = Input::array(php_array!["foo" => "resolved"], Some(definition)).unwrap();

    let resolver = ContainerInterface::get(
        &*container,
        "console.argument_resolver",
        InvalidBehavior::Exception,
    )
    .unwrap()
    .unwrap();
    let function = Function::closure(
        vec![
            Parameter::new("foo")
                .typed("string")
                .optional("default")
                .with(Argument::default())
                .with(ValueResolver::new(BuiltinTypeValueResolver::CLASS, true)),
        ],
        |invocation| Ok(invocation.value(0)),
    );
    let arguments = ArgumentResolverObject::of(&resolver)
        .unwrap()
        .get_arguments(&input, &function)
        .unwrap();

    assert_eq!([Value::from("default")], *arguments);
}
