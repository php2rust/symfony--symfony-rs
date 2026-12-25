//! Port of Tests/DependencyInjection/AddScheduleMessengerPassTest.php.
//!
//! The fixture classes are class metadata (`#[AsCommand]` as attribute
//! arguments).
//!
//! Upstream: symfony/scheduler Tests/DependencyInjection/AddScheduleMessengerPassTest.php

use std::sync::Arc;

use php_value::array::Key;
use php_value::{PhpArray, Value, php_array};
use rstest::rstest;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata,
};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition};
use symfony_scheduler::dependency_injection::AddScheduleMessengerPass;

const NS: &str = "Symfony\\Component\\Scheduler\\Tests\\DependencyInjection\\";
const AS_COMMAND: &str = "Symfony\\Component\\Console\\Attribute\\AsCommand";
const RUN_COMMAND_MESSAGE: &str = "Symfony\\Component\\Console\\Messenger\\RunCommandMessage";
const SERVICE_CALL_MESSAGE: &str = "Symfony\\Component\\Scheduler\\Messenger\\ServiceCallMessage";

fn ns(class: &str) -> String {
    format!("{NS}{class}")
}

fn with_as_command(class: &str, arguments: PhpArray) -> ClassMetadata {
    let mut class = ClassMetadata::class(&ns(class));
    class.attributes = vec![as_command(arguments)];
    class
}

/// `#[AsCommand(...$arguments)]`.
fn as_command(arguments: PhpArray) -> AttributeMetadata {
    AttributeMetadata {
        class: AS_COMMAND.to_owned(),
        arguments,
    }
}

/// The test file's fixture classes.
fn container() -> ContainerBuilder {
    let mut registry = ClassRegistry::new();
    registry.add_class(with_as_command(
        "SchedulableCommand",
        php_array!["name" => "schedulable"],
    ));
    registry.add_class(with_as_command(
        "SchedulableCommandWithAlias",
        php_array![
            "name" => "schedulable-with-alias",
            "aliases" => php_array!["schedulable-alias"]
        ],
    ));
    registry.add_class(ClassMetadata::class(&ns("MultiCommandSchedulableCommand")));
    registry.add_class(ClassMetadata::class(&ns(
        "MixedCommandAndPlainSchedulableCommand",
    )));
    for class in [
        "UnnamedSchedulableCommand",
        "SchedulableCommandNamedInConfigure",
    ] {
        registry.add_class(ClassMetadata::class(&ns(class)));
    }
    let mut one = MethodMetadata::public("one");
    one.attributes = vec![as_command(php_array!["name" => "one"])];
    registry.add_class(
        with_as_command(
            "PrefixedMethodsSchedulableCommand",
            php_array!["name" => "app"],
        )
        .with_method(one),
    );
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container
}

/// `$schedulerProvider->getMethodCalls()[0][1]`: the task definitions.
fn tasks(container: &ContainerBuilder) -> Vec<Definition> {
    let scheduler_provider = container
        .get_definition("scheduler.provider.default")
        .unwrap();
    let calls = scheduler_provider.method_calls();
    let call = calls.get(&Key::Int(0)).and_then(Value::as_array).unwrap();
    call.get(&Key::Int(1))
        .and_then(Value::as_array)
        .unwrap()
        .values()
        .map(|task| Definition::from_value(task).unwrap())
        .collect()
}

/// `$task->getArgument('$message')`.
fn message(task: &Definition) -> Definition {
    Definition::from_value(&task.argument("$message").unwrap()).unwrap()
}

fn every_hour() -> PhpArray {
    php_array!["trigger" => "every", "frequency" => "1 hour"]
}

fn with(mut attributes: PhpArray, key: &str, value: impl Into<Value>) -> PhpArray {
    attributes.insert(key, value.into());
    attributes
}

#[rstest]
#[case::no_arguments(every_hour(), "schedulable", "SchedulableCommand")]
#[case::null_arguments(
    with(every_hour(), "arguments", Value::Null),
    "schedulable",
    "SchedulableCommand"
)]
#[case::empty_arguments(
    with(every_hour(), "arguments", ""),
    "schedulable",
    "SchedulableCommand"
)]
#[case::test_argument(
    with(every_hour(), "arguments", "test"),
    "schedulable test",
    "SchedulableCommand"
)]
#[case::array_arguments(
    with(every_hour(), "arguments", php_array!["arg1", "arg2"]),
    "schedulable arg1 arg2",
    "SchedulableCommand"
)]
#[case::array_arguments_with_spaces(
    with(every_hour(), "arguments", php_array!["hello world", "foo"]),
    "schedulable 'hello world' foo",
    "SchedulableCommand"
)]
#[case::empty_array_arguments(
    with(every_hour(), "arguments", PhpArray::new()),
    "schedulable",
    "SchedulableCommand"
)]
#[case::array_options(
    with(every_hour(), "arguments", php_array!["--option1" => "first", "--option2" => "second", "--option3" => false]),
    "schedulable --option1=first --option2=second --option3",
    "SchedulableCommand"
)]
#[case::array_arguments_and_options(
    with(
        every_hour(),
        "arguments",
        php_array![
            "arg1" => "first_one",
            "arg2" => "second_one",
            "--option1" => "first",
            "--option2" => "second",
            "--option3" => false
        ]
    ),
    "schedulable first_one second_one --option1=first --option2=second --option3",
    "SchedulableCommand"
)]
#[case::alias_no_arguments(every_hour(), "schedulable-with-alias", "SchedulableCommandWithAlias")]
#[case::alias_with_argument(
    with(every_hour(), "arguments", "test"),
    "schedulable-with-alias test",
    "SchedulableCommandWithAlias"
)]
fn testProcessSchedulerTaskCommand(
    #[case] arguments: PhpArray,
    #[case] expected_command: &str,
    #[case] command_class: &str,
) {
    let mut container = container();
    let command_class = ns(command_class);

    let definition = Definition::with_class(&command_class);
    definition.add_tag("console.command", PhpArray::new());
    definition.add_tag("scheduler.task", arguments);
    container
        .set_definition(&command_class, definition)
        .unwrap();

    AddScheduleMessengerPass::new()
        .process(&mut container)
        .unwrap();

    let scheduler_provider = container
        .get_definition("scheduler.provider.default")
        .unwrap();
    let calls = scheduler_provider.method_calls();

    assert_eq!(1, calls.len());
    assert_eq!(
        2,
        calls
            .get(&Key::Int(0))
            .and_then(Value::as_array)
            .unwrap()
            .len()
    );

    let command = message(&tasks(&container)[0]).argument(0).unwrap();

    assert_eq!(Value::from(expected_command), command);
}

#[rstest]
#[case::tag_command_attribute_overrides_attribute_name(php_array!["command" => "custom-name"], "custom-name")]
#[case::tag_command_attribute_with_aliases(php_array!["command" => "custom-name|alias1|alias2"], "custom-name")]
#[case::tag_command_attribute_with_hidden_leading_pipe(php_array!["command" => "|real-name"], "real-name")]
fn testProcessSchedulerTaskCommandNameFromTag(
    #[case] command_tag_attributes: PhpArray,
    #[case] expected_command: &str,
) {
    let mut container = container();
    let class = ns("SchedulableCommand");

    let definition = Definition::with_class(&class);
    definition.add_tag("console.command", command_tag_attributes);
    definition.add_tag("scheduler.task", every_hour());
    container.set_definition(&class, definition).unwrap();

    AddScheduleMessengerPass::new()
        .process(&mut container)
        .unwrap();

    let command = message(&tasks(&container)[0]).argument(0).unwrap();

    assert_eq!(Value::from(expected_command), command);
}

#[test]
fn testProcessSchedulerTaskCommandWithMultipleCommandMethods() {
    let mut container = container();
    let class = ns("MultiCommandSchedulableCommand");

    let definition = Definition::with_class(&class);
    definition.add_tag(
        "console.command",
        php_array!["command" => "schedulable:one", "method" => "command1"],
    );
    definition.add_tag(
        "console.command",
        php_array!["command" => "schedulable:two", "method" => "command2"],
    );
    definition.add_tag("scheduler.task", with(every_hour(), "method", "command1"));
    definition.add_tag("scheduler.task", with(every_hour(), "method", "command2"));
    container.set_definition(&class, definition).unwrap();

    AddScheduleMessengerPass::new()
        .process(&mut container)
        .unwrap();

    let tasks = tasks(&container);

    assert_eq!(
        Value::from("schedulable:one"),
        message(&tasks[0]).argument(0).unwrap()
    );
    assert_eq!(
        Value::from("schedulable:two"),
        message(&tasks[1]).argument(0).unwrap()
    );
}

#[test]
fn testProcessSchedulerTaskCommandWithMixedCommandAndPlainMethods() {
    let mut container = container();
    let class = ns("MixedCommandAndPlainSchedulableCommand");

    let definition = Definition::with_class(&class);
    definition.add_tag(
        "console.command",
        php_array!["command" => "schedulable:command", "method" => "command1"],
    );
    definition.add_tag("scheduler.task", with(every_hour(), "method", "command1"));
    definition.add_tag("scheduler.task", with(every_hour(), "method", "plainTask"));
    container.set_definition(&class, definition).unwrap();

    AddScheduleMessengerPass::new()
        .process(&mut container)
        .unwrap();

    let tasks = tasks(&container);

    assert_eq!(
        Some(RUN_COMMAND_MESSAGE.to_owned()),
        message(&tasks[0]).class()
    );
    assert_eq!(
        Some(SERVICE_CALL_MESSAGE.to_owned()),
        message(&tasks[1]).class()
    );
    assert_eq!(
        Value::from("plainTask"),
        message(&tasks[1]).argument(1).unwrap()
    );
}

#[test]
fn testProcessSchedulerTaskCommandWithClassLevelCommandAndTaskMethod() {
    let mut container = container();
    let class = ns("SchedulableCommand");

    let definition = Definition::with_class(&class);
    definition.add_tag("console.command", PhpArray::new());
    definition.add_tag("scheduler.task", with(every_hour(), "method", "someMethod"));
    container.set_definition(&class, definition).unwrap();

    AddScheduleMessengerPass::new()
        .process(&mut container)
        .unwrap();

    let tasks = tasks(&container);

    assert_eq!(
        Some(RUN_COMMAND_MESSAGE.to_owned()),
        message(&tasks[0]).class()
    );
    assert_eq!(
        Value::from("schedulable"),
        message(&tasks[0]).argument(0).unwrap()
    );
}

/// `['command' => $name, 'method' => 'one']`.
fn method_one(name: &str) -> PhpArray {
    php_array!["command" => name, "method" => "one"]
}

/// `processSchedulerTaskMethodLevelCommandNameProvider()`.
#[rstest]
#[case::class_level_name(vec![php_array!["command" => "app"], method_one("one")], "app:one")]
#[case::class_level_name_with_aliases(
    vec![php_array!["command" => "app|a"], method_one("one")],
    "app:one"
)]
#[case::hidden_class_level_name(
    vec![php_array!["command" => "|app"], method_one("one")],
    "app:one"
)]
#[case::class_level_name_from_the_tag(
    vec![php_array!["command" => "other"], method_one("one")],
    "other:one"
)]
#[case::class_level_name_from_the_attribute(vec![PhpArray::new(), method_one("one")], "app:one")]
#[case::no_class_level_tag(vec![method_one("one")], "app:one")]
#[case::hidden_method_level_name(
    vec![php_array!["command" => "app"], method_one("|one|o")],
    "app:one"
)]
#[case::method_level_name_from_the_attribute(
    vec![php_array!["command" => "app"], php_array!["method" => "one"]],
    "app:one"
)]
fn testProcessSchedulerTaskMethodLevelCommandName(
    #[case] command_tags: Vec<PhpArray>,
    #[case] expected_command: &str,
) {
    let mut container = container();
    let class = ns("PrefixedMethodsSchedulableCommand");

    let definition = Definition::with_class(&class);
    for command_tag in command_tags {
        definition.add_tag("console.command", command_tag);
    }
    definition.add_tag("scheduler.task", with(every_hour(), "method", "one"));
    container.set_definition(&class, definition).unwrap();

    AddScheduleMessengerPass::new()
        .process(&mut container)
        .unwrap();

    assert_eq!(
        Value::from(expected_command),
        message(&tasks(&container)[0]).argument(0).unwrap()
    );
}

/// A `scheduler.task` on the command `class`, whose name is not known.
fn assert_name_is_rejected(class: &str) {
    let mut container = container();
    let class = ns(class);

    let definition = Definition::with_class(&class);
    definition.add_tag("console.command", PhpArray::new());
    definition.add_tag("scheduler.task", every_hour());
    container.set_definition(&class, definition).unwrap();

    let error = AddScheduleMessengerPass::new()
        .process(&mut container)
        .unwrap_err();

    assert!(
        error.to_string().starts_with(&format!(
            "Tag \"scheduler.task\" on service \"{class}\" cannot resolve the name of the command to run"
        )),
        "{error}"
    );
}

#[test]
fn testCommandWithoutAResolvableNameIsRejected() {
    assert_name_is_rejected("SchedulableCommandNamedInConfigure");
}

#[test]
fn testInvokableCommandWithoutANameIsRejected() {
    assert_name_is_rejected("UnnamedSchedulableCommand");
}
