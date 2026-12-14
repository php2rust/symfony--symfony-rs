//! Tests/DependencyInjection/RegisterCommandArgumentLocatorsPassTest.php at
//! symfony/console. Names and assertions are PHPUnit's; `assertEquals()`
//! is `phpunit_equals`. The fixture classes are class metadata.
//!
//! `testProcessTargetedArgumentIsAutowired` gets the command's service
//! from the compiled container, shared so that its service closures
//! resolve; psr/log's `NullLogger` comes from symfony-dependency-injection's
//! `logger_object`.
//!
//! Upstream: symfony/console Tests/DependencyInjection/RegisterCommandArgumentLocatorsPassTest.php

use std::sync::{Arc, Mutex};

use php_value::array::Key;
use php_value::object::GenericObject;
use php_value::vectors::phpunit_equals;
use php_value::{PhpArray, Value};
use symfony_console_dependency_injection::RegisterCommandArgumentLocatorsPass;
use symfony_dependency_injection::argument::ServiceClosureArgument;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::container_interface::ContainerInterface;
use symfony_dependency_injection::logger_object::NULL_LOGGER;
use symfony_dependency_injection::{
    ContainerBuilder, Definition, Error, InvalidBehavior, Reference,
};

const LOGGER_INTERFACE: &str = "Psr\\Log\\LoggerInterface";
const SERVICE_LOCATOR: &str = "Symfony\\Component\\DependencyInjection\\ServiceLocator";
const AUTOWIRE: &str = "Symfony\\Component\\DependencyInjection\\Attribute\\Autowire";
const TARGET: &str = "Symfony\\Component\\DependencyInjection\\Attribute\\Target";
const NS: &str = "Symfony\\Component\\Console\\Tests\\DependencyInjection\\";

fn fixture(name: &str) -> String {
    format!("{NS}{name}")
}

fn attribute(class: &str, name: Option<&str>, value: &str) -> AttributeMetadata {
    let key = name.map_or(Key::Int(0), Key::from);
    AttributeMetadata {
        class: class.to_string(),
        arguments: std::iter::once((key, Value::from(value))).collect(),
    }
}

fn invokable(name: &str, parameters: Vec<ParameterMetadata>) -> ClassMetadata {
    ClassMetadata::class(&fixture(name))
        .with_method(MethodMetadata::public("__invoke").with_parameters(parameters))
}

fn with(mut p: ParameterMetadata, attribute: AttributeMetadata) -> ParameterMetadata {
    p.attributes.push(attribute);
    p
}

/// The test file's fixture classes, and psr/log's.
fn registry() -> Arc<ClassRegistry> {
    let mut r = ClassRegistry::new();
    symfony_console_dependency_injection::register_classes(&mut r);
    r.add_class(ClassMetadata::interface(LOGGER_INTERFACE));
    symfony_dependency_injection::logger_object::register_classes(&mut r);
    symfony_dependency_injection::service_locator::register_classes(&mut r);
    symfony_dependency_injection::closure::register_classes(&mut r);
    let logger = || ParameterMetadata::new("logger", Some(LOGGER_INTERFACE));
    r.add_class(invokable("CommandWithServiceArguments", vec![logger()]));
    r.add_class(invokable(
        "CommandWithAutowireAttribute",
        vec![with(
            logger(),
            attribute(AUTOWIRE, Some("service"), "logger"),
        )],
    ));
    r.add_class(invokable(
        "CommandWithAutowireAttributeInvalidReference",
        vec![with(
            ParameterMetadata::new("service2", Some("stdClass")),
            attribute(AUTOWIRE, Some("service"), "invalid.id"),
        )],
    ));
    r.add_class(invokable(
        "CommandWithAutowireAttributeNullableInvalidReference",
        vec![with(
            ParameterMetadata::new("service2", Some("?stdClass")).with_default(Value::Null),
            attribute(AUTOWIRE, Some("service"), "invalid.id"),
        )],
    ));
    r.add_class(invokable(
        "CommandWithTarget",
        vec![with(logger(), attribute(TARGET, None, "request.logger"))],
    ));
    r.add_class(invokable(
        "CommandWithInputOutput",
        vec![
            ParameterMetadata::new(
                "input",
                Some("Symfony\\Component\\Console\\Input\\InputInterface"),
            ),
            ParameterMetadata::new(
                "output",
                Some("Symfony\\Component\\Console\\Output\\OutputInterface"),
            ),
        ],
    ));
    r.add_class(
        ClassMetadata::class(&fixture("MultiMethodCommand"))
            .with_method(MethodMetadata::public("cmd1").with_parameters(vec![logger()]))
            .with_method(MethodMetadata::public("cmd2").with_parameters(vec![logger()])),
    );
    Arc::new(r)
}

fn container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(registry());
    container
}

fn command(class: &str) -> Definition {
    Definition::new(Some(&fixture(class)), PhpArray::new())
}

fn tag(entries: &[(&str, &str)]) -> PhpArray {
    entries
        .iter()
        .map(|(k, v)| (Key::from(*k), Value::from(*v)))
        .collect()
}

/// The command locator's map (`getArgument(0)` of the locator the
/// resolver's argument names).
fn commands(container: &ContainerBuilder) -> PhpArray {
    let service_resolver_def = container
        .get_definition("console.argument_resolver.service")
        .unwrap();
    let argument = service_resolver_def.argument(0).unwrap();
    let command_locator_ref = Reference::from_value(&argument).expect("a Reference");
    let command_locator = container.get_definition(command_locator_ref.id()).unwrap();
    command_locator
        .argument(0)
        .unwrap()
        .as_array()
        .cloned()
        .unwrap_or_default()
}

fn assert_message(error: &Error, expected: &str) {
    assert!(
        error.message().contains(expected),
        "\"{}\" does not contain \"{expected}\"",
        error.message()
    );
}

#[test]
fn testProcessWithoutServiceResolver() {
    let mut container = container();
    let mut pass = RegisterCommandArgumentLocatorsPass::new();

    pass.process(&mut container).unwrap();
}

#[test]
fn testProcessWithServiceArguments() {
    let mut container = container();
    container
        .register("logger", Some(LOGGER_INTERFACE))
        .unwrap();
    container
        .register("console.argument_resolver.service", None)
        .unwrap()
        .add_argument(Value::Null);

    let command = command("CommandWithServiceArguments");
    command.set_autowired(true);
    command.add_tag("console.command", tag(&[("command", "test:command")]));
    command.add_tag("console.command.service_arguments", PhpArray::new());
    container.set_definition("test.command", command).unwrap();

    let mut pass = RegisterCommandArgumentLocatorsPass::new();
    pass.process(&mut container).unwrap();

    let service_resolver_def = container
        .get_definition("console.argument_resolver.service")
        .unwrap();
    let command_locator_ref = service_resolver_def.argument(0).unwrap();

    let command_locator_ref = Reference::from_value(&command_locator_ref).expect("a Reference");

    let command_locator = container.get_definition(command_locator_ref.id()).unwrap();
    assert_eq!(Some(SERVICE_LOCATOR), command_locator.class().as_deref());

    let commands = command_locator.argument(0).unwrap();
    assert!(
        commands
            .as_array()
            .unwrap()
            .contains_key(&Key::from("test:command"))
    );
}

#[test]
fn testProcessServiceArgumentWithAutowireAttribute() {
    let mut container = container();
    container
        .register("console.argument_resolver.service", None)
        .unwrap()
        .set_synthetic(true)
        .add_argument(Value::Null);
    container
        .register("logger", None)
        .unwrap()
        .set_synthetic(true);

    let command = command("CommandWithAutowireAttribute");
    command.add_tag("console.command", tag(&[("command", "test:command")]));
    command.add_tag("console.command.service_arguments", PhpArray::new());
    container.set_definition("test.command", command).unwrap();

    let mut pass = RegisterCommandArgumentLocatorsPass::new();

    pass.process(&mut container).unwrap();
    container.compile(false).unwrap();
}

#[test]
fn testProcessNullableAutowireAttributeWithInvalidService() {
    let mut container = container();
    container
        .register("console.argument_resolver.service", None)
        .unwrap()
        .set_synthetic(true)
        .add_argument(Value::Null);

    let command = command("CommandWithAutowireAttributeNullableInvalidReference");
    command.set_autowired(true);
    command.add_tag("console.command", tag(&[("command", "test:command")]));
    command.add_tag("console.command.service_arguments", PhpArray::new());
    container.set_definition("test.command", command).unwrap();

    let mut pass = RegisterCommandArgumentLocatorsPass::new();
    pass.process(&mut container).unwrap();

    container.compile(false).unwrap();
}

#[test]
fn testProcessThrowsOnInvalidAutowiredService() {
    let mut container = container();
    container
        .register("console.argument_resolver.service", None)
        .unwrap()
        .set_synthetic(true)
        .add_argument(Value::Null);

    let command = command("CommandWithAutowireAttributeInvalidReference");
    command.set_autowired(true);
    command.add_tag("console.command", tag(&[("command", "test:command")]));
    command.add_tag("console.command.service_arguments", PhpArray::new());
    container.set_definition("test.command", command).unwrap();

    let mut pass = RegisterCommandArgumentLocatorsPass::new();
    pass.process(&mut container).unwrap();

    let error = container.compile(false).unwrap_err();
    assert_eq!(
        "Symfony\\Component\\DependencyInjection\\Exception\\ServiceNotFoundException",
        error.class()
    );
}

#[test]
fn testProcessWithManualArgumentMapping() {
    let mut container = container();
    container
        .register("my.logger", Some(LOGGER_INTERFACE))
        .unwrap();
    container
        .register("console.argument_resolver.service", None)
        .unwrap()
        .add_argument(Value::Null);

    let command = command("CommandWithServiceArguments");
    command.add_tag("console.command", tag(&[("command", "test:command")]));
    command.add_tag(
        "console.command.service_arguments",
        tag(&[("argument", "logger"), ("id", "my.logger")]),
    );
    container.set_definition("test.command", command).unwrap();

    let mut pass = RegisterCommandArgumentLocatorsPass::new();
    pass.process(&mut container).unwrap();

    assert!(commands(&container).contains_key(&Key::from("test:command")));
}

#[test]
fn testProcessSkipsInputOutputParameters() {
    let mut container = container();
    container
        .register("console.argument_resolver.service", None)
        .unwrap()
        .add_argument(Value::Null);

    let command = command("CommandWithInputOutput");
    command.set_autowired(true);
    command.add_tag("console.command", tag(&[("command", "test:command")]));
    command.add_tag("console.command.service_arguments", PhpArray::new());
    container.set_definition("test.command", command).unwrap();

    let mut pass = RegisterCommandArgumentLocatorsPass::new();
    pass.process(&mut container).unwrap();

    assert!(!commands(&container).contains_key(&Key::from("test:command")));
}

#[test]
fn testProcessWithMultipleMethods() {
    let mut container = container();
    container
        .register("logger", Some(LOGGER_INTERFACE))
        .unwrap();
    container
        .register("console.argument_resolver.service", None)
        .unwrap()
        .add_argument(Value::Null);

    let command = command("MultiMethodCommand");
    command.set_autowired(true);
    command.add_tag(
        "console.command",
        tag(&[("command", "test:cmd1"), ("method", "cmd1")]),
    );
    command.add_tag(
        "console.command",
        tag(&[("command", "test:cmd2"), ("method", "cmd2")]),
    );
    command.add_tag("console.command.service_arguments", PhpArray::new());
    container.set_definition("test.command", command).unwrap();

    let mut pass = RegisterCommandArgumentLocatorsPass::new();
    pass.process(&mut container).unwrap();

    let commands = commands(&container);
    assert!(commands.contains_key(&Key::from("test:cmd1")));
    assert!(commands.contains_key(&Key::from("test:cmd2")));
}

#[test]
fn testProcessForwardsTargetAttribute() {
    let mut container = container();
    container
        .register("console.argument_resolver.service", None)
        .unwrap()
        .add_argument(Value::Null);

    let command = command("CommandWithTarget");
    command.set_autowired(true);
    command.add_tag("console.command", tag(&[("command", "test:command")]));
    command.add_tag("console.command.service_arguments", PhpArray::new());
    container.set_definition("test.command", command).unwrap();

    let mut pass = RegisterCommandArgumentLocatorsPass::new();
    pass.process(&mut container).unwrap();

    let commands = commands(&container);
    let closure =
        ServiceClosureArgument::from_value(commands.get(&Key::from("test:command")).unwrap())
            .expect("a ServiceClosureArgument");
    let locator = container
        .get_definition(Reference::from_value(&closure.value()).unwrap().id())
        .unwrap();
    let factory = locator.factory();
    let factory_service =
        Reference::from_value(factory.as_array().unwrap().get(&Key::Int(0)).unwrap()).unwrap();
    let locator = container.get_definition(factory_service.id()).unwrap();

    let mut target = PhpArray::new();
    target.insert("name", Value::from("request.logger"));
    let mut expected = PhpArray::new();
    expected.insert(
        "logger",
        ServiceClosureArgument::new(Value::from(Reference::typed(
            LOGGER_INTERFACE,
            LOGGER_INTERFACE,
            InvalidBehavior::RuntimeException,
            Some("requestLogger".to_string()),
            PhpArray::list([Value::new_object(GenericObject::new(TARGET, target))]),
        )))
        .to_value(),
    );
    assert!(phpunit_equals(
        &Value::Array(expected),
        &locator.argument(0).unwrap()
    ));
}

/// `$service->get($id)` of a `ServiceLocator` value.
fn locator_get(locator: &Value, id: &str) -> Value {
    locator
        .as_object()
        .expect("a ServiceLocator")
        .call_method("get", &[Value::from(id)])
        .expect("a get() method")
        .unwrap()
}

#[test]
fn testProcessTargetedArgumentIsAutowired() {
    let mut container = container();
    container
        .register("console.argument_resolver.service", Some("stdClass"))
        .unwrap()
        .add_argument(Value::Null);

    container
        .register("request.logger", Some(NULL_LOGGER))
        .unwrap();
    container
        .register_alias_for_argument("request.logger", LOGGER_INTERFACE, None, None)
        .unwrap();

    let command = command("CommandWithTarget");
    command.set_autowired(true);
    command.add_tag("console.command", tag(&[("command", "test:command")]));
    command.add_tag("console.command.service_arguments", PhpArray::new());
    container.set_definition("test.command", command).unwrap();

    let mut pass = RegisterCommandArgumentLocatorsPass::new();
    pass.process(&mut container).unwrap();

    let resolver = container
        .get_definition("console.argument_resolver.service")
        .unwrap();
    let locator_id = Reference::from_value(&resolver.argument(0).unwrap())
        .unwrap()
        .id()
        .to_owned();
    container
        .get_definition(&locator_id)
        .unwrap()
        .set_public(true);

    container.compile(false).unwrap();
    let container = Arc::new(Mutex::new(container));
    container
        .lock()
        .unwrap()
        .set_shared(Arc::downgrade(&container));

    let commands = ContainerInterface::get(&*container, &locator_id, InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    let locator = locator_get(&commands, "test:command");
    let logger = locator_get(&locator, "logger");
    assert!(logger.as_object().unwrap().instance_of(NULL_LOGGER));
}

#[test]
fn testProcessThrowsOnMissingArgumentAttribute() {
    let mut container = container();
    container
        .register("console.argument_resolver.service", None)
        .unwrap()
        .add_argument(Value::Null);

    let command = command("CommandWithServiceArguments");
    command.add_tag("console.command", tag(&[("command", "test:command")]));
    command.add_tag(
        "console.command.service_arguments",
        tag(&[("argument", "logger")]),
    );
    container.set_definition("test.command", command).unwrap();

    let mut pass = RegisterCommandArgumentLocatorsPass::new();

    let error = pass.process(&mut container).unwrap_err();
    assert_eq!(
        "Symfony\\Component\\DependencyInjection\\Exception\\InvalidArgumentException",
        error.class()
    );
    assert_message(&error, "Missing \"id\" attribute");
}

#[test]
fn testProcessThrowsOnMissingIdAttribute() {
    let mut container = container();
    container
        .register("console.argument_resolver.service", None)
        .unwrap()
        .add_argument(Value::Null);

    let command = command("CommandWithServiceArguments");
    command.add_tag("console.command", tag(&[("command", "test:command")]));
    command.add_tag(
        "console.command.service_arguments",
        tag(&[("id", "my.logger")]),
    );
    container.set_definition("test.command", command).unwrap();

    let mut pass = RegisterCommandArgumentLocatorsPass::new();

    let error = pass.process(&mut container).unwrap_err();
    assert_eq!(
        "Symfony\\Component\\DependencyInjection\\Exception\\InvalidArgumentException",
        error.class()
    );
    assert_message(&error, "Missing \"argument\" attribute");
}
