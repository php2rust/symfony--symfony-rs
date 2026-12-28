//! Tests/DependencyInjection/AddConsoleCommandPassTest.php at
//! symfony/console. Names and assertions are PHPUnit's; `assertEquals()`
//! is `phpunit_equals`; a data provider's cases run in one test, in order.
//!
//! The fixture classes are class metadata (`#[AsCommand]` as attribute
//! arguments). The tests that get commands from the container are in
//! `add_console_command_pass_services.rs`; what the pass registers for
//! them is also recorded from PHP (`tests/di_passes_vectors.rs`).
//!
//! Upstream: symfony/console Tests/DependencyInjection/AddConsoleCommandPassTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_console_dependency_injection::AddConsoleCommandPass;
use symfony_dependency_injection::argument::ServiceClosureArgument;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata,
};
use symfony_dependency_injection::compiler::{CompilerPassInterface, Pass, PassType};
use symfony_dependency_injection::{ContainerBuilder, Definition, InvalidBehavior, Reference};

const AS_COMMAND: &str = "Symfony\\Component\\Console\\Attribute\\AsCommand";
const COMMAND: &str = "Symfony\\Component\\Console\\Command\\Command";
const CONTAINER_COMMAND_LOADER: &str =
    "Symfony\\Component\\Console\\CommandLoader\\ContainerCommandLoader";
const NS: &str = "Symfony\\Component\\Console\\Tests\\DependencyInjection\\";

fn ns(class: &str) -> String {
    format!("{NS}{class}")
}

fn as_command(arguments: PhpArray) -> AttributeMetadata {
    AttributeMetadata {
        class: AS_COMMAND.to_string(),
        arguments,
    }
}

fn with_attribute(mut class: ClassMetadata, arguments: PhpArray) -> ClassMetadata {
    class.attributes = vec![as_command(arguments)];
    class
}

fn method(name: &str, arguments: Option<PhpArray>) -> MethodMetadata {
    let mut method = MethodMetadata::public(name);
    method.attributes = arguments.into_iter().map(as_command).collect();
    method
}

/// The test file's fixture classes.
fn registry() -> Arc<ClassRegistry> {
    let mut r = ClassRegistry::new();
    php2rs_rustfony_console_dependency_injection::register_classes(&mut r);
    r.add_class(ClassMetadata::class("SplObjectStorage"));
    r.add_class(ClassMetadata::class(&ns("MyCommand")).with_parent(COMMAND));
    r.add_class(with_attribute(
        ClassMetadata::class(&ns("NamedCommand")).with_parent(COMMAND),
        php_array!["name" => "default"],
    ));
    r.add_class(
        with_attribute(
            ClassMetadata::class(&ns("AttributeOnBothCommand")),
            php_array!["name" => "both"],
        )
        .with_method(method(
            "__invoke",
            Some(php_array!["name" => "both-invoke"]),
        )),
    );
    r.add_class(
        with_attribute(
            ClassMetadata::class(&ns("RepeatedPrefixCommands")),
            php_array!["name" => "group"],
        )
        .with_method(method("one", Some(php_array!["name" => "group:one"]))),
    );
    Arc::new(r)
}

fn container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(registry());
    container
}

fn add_pass(container: &mut ContainerBuilder) {
    container
        .add_compiler_pass(
            Pass::new(AddConsoleCommandPass::new()),
            PassType::BeforeRemoving,
            0,
        )
        .unwrap();
}

fn s(v: &str) -> Value {
    Value::from(v)
}

fn locator_arguments(container: &ContainerBuilder) -> (Definition, Definition) {
    let command_loader = container.get_definition("console.command_loader").unwrap();
    let locator_id = command_loader.argument(0).unwrap();
    let locator_id = Reference::from_value(&locator_id).unwrap().id().to_string();
    let command_locator = container.get_definition(&locator_id).unwrap();
    (command_loader, command_locator)
}

fn typed(id: &str, class: &str) -> Value {
    Value::from(Reference::typed(
        id,
        class,
        InvalidBehavior::Exception,
        None,
        PhpArray::new(),
    ))
}

fn process(container: &mut ContainerBuilder) -> symfony_dependency_injection::Result<()> {
    AddConsoleCommandPass::new().process(container)
}

fn run_test_process(public: bool) {
    let mut container = container();
    add_pass(&mut container);
    container
        .set_parameter("my-command.class", s(&ns("MyCommand")))
        .unwrap();

    let id = "my-command";
    let definition = Definition::new(Some("%my-command.class%"), PhpArray::new());
    definition.set_public(public);
    definition.add_tag("console.command", PhpArray::new());
    container.set_definition(id, definition).unwrap();

    container.compile(false).unwrap();

    let alias = "console.command.public_alias.my-command";

    if public {
        assert!(!container.has_alias(alias));
    } else {
        // The alias is replaced by a Definition by the ReplaceAliasByActualDefinitionPass
        // in case the original service is private
        assert!(!container.has_definition(id));
        assert!(container.has_definition(alias));
    }

    assert!(container.has_parameter("console.command.ids"));
    assert_eq!(
        Value::Array(PhpArray::list([s(if public { id } else { alias })])),
        container.get_parameter("console.command.ids").unwrap()
    );
}

/// `visibilityProvider()`: `[true]`, `[false]`, in order.
#[test]
fn testProcess() {
    for public in [true, false] {
        run_test_process(public);
    }
}

#[test]
fn testProcessRegistersLazyCommands() {
    let mut container = container();
    let command = container
        .register("my-command", Some(&ns("MyCommand")))
        .unwrap();
    command
        .add_tag("console.command", php_array!["command" => "my:command"])
        .add_tag("console.command", php_array!["command" => "my:alias"]);

    process(&mut container).unwrap();

    let (command_loader, command_locator) = locator_arguments(&container);

    assert_eq!(
        Some(CONTAINER_COMMAND_LOADER.to_string()),
        command_loader.class()
    );
    assert_eq!(
        Value::Array(php_array!["my:command" => "my-command", "my:alias" => "my-command"]),
        command_loader.argument(1).unwrap()
    );
    assert!(phpunit_equals(
        &Value::Array(PhpArray::list([Value::Array(php_array![
            "my-command" => ServiceClosureArgument::new(typed("my-command", &ns("MyCommand"))).to_value()
        ])])),
        &Value::Array(command_locator.arguments())
    ));
    assert_eq!(
        Value::Array(PhpArray::new()),
        container.get_parameter("console.command.ids").unwrap()
    );
    assert_eq!(
        Value::Array(PhpArray::list([
            Value::Array(PhpArray::list([
                s("setName"),
                Value::Array(PhpArray::list([s("my:command")]))
            ])),
            Value::Array(PhpArray::list([
                s("setAliases"),
                Value::Array(PhpArray::list([Value::Array(PhpArray::list([s(
                    "my:alias"
                )]))])),
            ])),
        ])),
        Value::Array(command.method_calls())
    );
}

#[test]
fn testProcessFallsBackToDefaultName() {
    let mut container = container();
    container
        .register("with-default-name", Some(&ns("NamedCommand")))
        .unwrap()
        .add_tag("console.command", PhpArray::new());

    let mut pass = AddConsoleCommandPass::new();
    pass.process(&mut container).unwrap();

    let (command_loader, command_locator) = locator_arguments(&container);

    assert_eq!(
        Some(CONTAINER_COMMAND_LOADER.to_string()),
        command_loader.class()
    );
    assert_eq!(
        Value::Array(php_array!["default" => "with-default-name"]),
        command_loader.argument(1).unwrap()
    );
    assert!(phpunit_equals(
        &Value::Array(PhpArray::list([Value::Array(php_array![
            "with-default-name" => ServiceClosureArgument::new(typed("with-default-name", &ns("NamedCommand"))).to_value()
        ])])),
        &Value::Array(command_locator.arguments())
    ));
    assert_eq!(
        Value::Array(PhpArray::new()),
        container.get_parameter("console.command.ids").unwrap()
    );

    let mut container = self::container();
    container
        .register("with-default-name", Some(&ns("NamedCommand")))
        .unwrap()
        .add_tag("console.command", php_array!["command" => "new-name"]);

    pass.process(&mut container).unwrap();

    assert_eq!(
        Value::Array(php_array!["new-name" => "with-default-name"]),
        container
            .get_definition("console.command_loader")
            .unwrap()
            .argument(1)
            .unwrap()
    );
}

#[test]
fn testProcessThrowAnExceptionIfTheServiceIsAbstract() {
    let mut container = container();
    container.set_resource_tracking(false);
    add_pass(&mut container);

    let definition = Definition::new(Some(&ns("MyCommand")), PhpArray::new());
    definition.add_tag("console.command", PhpArray::new());
    definition.set_abstract(true);
    container.set_definition("my-command", definition).unwrap();

    let e = container.compile(false).unwrap_err();
    assert_exception(&e, "InvalidArgumentException");
    assert_message(
        &e,
        "The service \"my-command\" tagged \"console.command\" must not be abstract.",
    );
}

#[test]
fn testProcessThrowAnExceptionIfTheServiceIsNotASubclassOfCommand() {
    let mut container = container();
    container.set_resource_tracking(false);
    add_pass(&mut container);

    let definition = Definition::new(Some("SplObjectStorage"), PhpArray::new());
    definition.add_tag("console.command", PhpArray::new());
    container.set_definition("my-command", definition).unwrap();

    let e = container.compile(false).unwrap_err();
    assert_exception(&e, "InvalidArgumentException");
    assert_message(
        &e,
        "The service \"my-command\" tagged \"console.command\" must either be a subclass of \"Symfony\\Component\\Console\\Command\\Command\", have an \"__invoke()\" method, or declare method-level commands.",
    );
}

#[test]
fn testProcessPrivateServicesWithSameCommand() {
    let mut container = container();
    let class_name = ns("MyCommand");

    let definition1 = Definition::new(Some(&class_name), PhpArray::new());
    definition1.add_tag("console.command", PhpArray::new());

    let definition2 = Definition::new(Some(&class_name), PhpArray::new());
    definition2.add_tag("console.command", PhpArray::new());

    container
        .set_definition("my-command1", definition1)
        .unwrap();
    container
        .set_definition("my-command2", definition2)
        .unwrap();

    process(&mut container).unwrap();

    let alias_prefix = "console.command.public_alias.";
    assert!(container.has_alias(&format!("{alias_prefix}my-command1")));
    assert!(container.has_alias(&format!("{alias_prefix}my-command2")));
}

#[test]
fn testProcessRejectsTheAttributeOnBothTheClassAndItsInvokeMethod() {
    let mut container = container();

    let definition = Definition::new(Some(&ns("AttributeOnBothCommand")), PhpArray::new());
    definition.add_tag("console.command", PhpArray::new());
    definition.add_tag("console.command", php_array!["method" => "__invoke"]);
    container
        .set_definition(&ns("AttributeOnBothCommand"), definition)
        .unwrap();

    let e = process(&mut container).unwrap_err();
    assert_exception(&e, "InvalidArgumentException");
    assert_message(
        &e,
        "The \"Symfony\\Component\\Console\\Tests\\DependencyInjection\\AttributeOnBothCommand\" class and its \"__invoke()\" method cannot both have the \"Symfony\\Component\\Console\\Attribute\\AsCommand\" attribute.",
    );
}

#[test]
fn testProcessRejectsAMethodCommandRepeatingTheClassLevelName() {
    let mut container = container();

    let definition = Definition::new(Some(&ns("RepeatedPrefixCommands")), PhpArray::new());
    definition.add_tag("console.command", PhpArray::new());
    definition.add_tag("console.command", php_array!["method" => "one"]);
    container
        .set_definition(&ns("RepeatedPrefixCommands"), definition)
        .unwrap();

    let e = process(&mut container).unwrap_err();
    assert_exception(&e, "InvalidArgumentException");
    assert_message(
        &e,
        "The name \"group:one\" of the command \"Symfony\\Component\\Console\\Tests\\DependencyInjection\\RepeatedPrefixCommands::one()\" repeats the class-level name \"group\": method-level names are relative to it, use \"one\" instead.",
    );
}

fn child_container(parent_class: Option<&str>, child_class: Option<&str>) -> ContainerBuilder {
    let mut container = container();
    add_pass(&mut container);

    let parent_id = "my-parent-command";
    let child_id = "my-child-command";

    let parent_definition = Definition::new(parent_class, PhpArray::new());
    parent_definition.set_abstract(true);

    let child_definition = Definition::child(parent_id);
    child_definition
        .add_tag("console.command", PhpArray::new())
        .set_public(true);
    if let Some(class) = child_class {
        child_definition.set_class(Some(class));
    }

    container
        .set_definition(parent_id, parent_definition)
        .unwrap();
    container
        .set_definition(child_id, child_definition)
        .unwrap();
    container
}

fn assert_instance_of(container: &ContainerBuilder, value: &Value, class: &str) {
    let object = value.as_object().unwrap();
    assert!(container.class_registry().is_a(object.class(), class));
}

#[test]
fn testProcessOnChildDefinitionWithClass() {
    let class_name = ns("MyCommand");
    let mut container = child_container(None, Some(&class_name));

    container.compile(false).unwrap();
    let command = container
        .get("my-child-command", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();

    assert_instance_of(&container, &command, &class_name);
}

#[test]
fn testProcessOnChildDefinitionWithParentClass() {
    let class_name = ns("MyCommand");
    let mut container = child_container(Some(&class_name), None);

    container.compile(false).unwrap();
    let command = container
        .get("my-child-command", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();

    assert_instance_of(&container, &command, &class_name);
}

#[test]
fn testProcessOnChildDefinitionWithoutClass() {
    let mut container = child_container(None, None);

    let e = container.compile(false).unwrap_err();
    assert_exception(&e, "RuntimeException");
    assert_message(&e, "The definition for \"my-child-command\" has no class.");
}

/// `expectExceptionMessage($message)`: the message contains it.
fn assert_message(e: &symfony_dependency_injection::Error, message: &str) {
    assert!(
        e.message().contains(message),
        "{} does not contain {message}",
        e.message()
    );
}

/// `expectException(\X::class)`: the dependency-injection exceptions
/// extend PHP's of the same short name.
fn assert_exception(e: &symfony_dependency_injection::Error, class: &str) {
    assert_eq!(
        format!("Symfony\\Component\\DependencyInjection\\Exception\\{class}"),
        e.class()
    );
}
