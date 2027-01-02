//! Port of Tests/DependencyInjection/AddScheduleMessengerPassTest.php.
//!
//! The fixture classes are class metadata (`#[AsCommand]` as attribute
//! arguments).
//!
//! Upstream: symfony/scheduler Tests/DependencyInjection/AddScheduleMessengerPassTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_scheduler::dependency_injection::AddScheduleMessengerPass;
use rstest::rstest;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata,
};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, Error, Reference};

const NS: &str = "Symfony\\Component\\Scheduler\\Tests\\DependencyInjection\\";
const STAMP_INTERFACE: &str = "Symfony\\Component\\Messenger\\Stamp\\StampInterface";
const ENVELOPE: &str = "Symfony\\Component\\Messenger\\Envelope";
const REDISPATCH_MESSAGE: &str = "Symfony\\Component\\Messenger\\Message\\RedispatchMessage";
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
    registry.add_class(
        with_as_command("SchedulableCommand", php_array!["name" => "schedulable"])
            .with_method(MethodMetadata::public("__invoke")),
    );
    registry.add_class(with_as_command(
        "SchedulableCommandWithAlias",
        php_array![
            "name" => "schedulable-with-alias",
            "aliases" => php_array!["schedulable-alias"]
        ],
    ));
    registry.add_class(ClassMetadata::class(&ns("MultiCommandSchedulableCommand")));
    registry.add_class(
        ClassMetadata::class(&ns("MixedCommandAndPlainSchedulableCommand"))
            .with_method(MethodMetadata::public("plainTask")),
    );
    registry.add_class(ClassMetadata::interface(STAMP_INTERFACE));
    registry.add_class(ClassMetadata::class(&ns("NotAStamp")));
    registry.add_class(ClassMetadata::class(&ns("NotATask")));
    registry.add_class(
        ClassMetadata::class(&ns("MagicCallTask")).with_method(MethodMetadata::public("__call")),
    );
    for class in ["SomeStamp", "StampWithArguments", "AbstractStamp"] {
        registry.add_class(
            ClassMetadata::class(&ns(class))
                .with_interfaces(&[STAMP_INTERFACE])
                .with_abstract(class == "AbstractStamp"),
        );
    }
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
    with(every_hour(), "arguments", php_array!["--option1" => "first", "--option2" => "second", "--option3" => Value::Null]),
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
            "--option3" => Value::Null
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
        error.to_string().contains(&format!(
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

fn process(container: &mut ContainerBuilder) -> Result<(), Error> {
    AddScheduleMessengerPass::new().process(container)
}

/// The number of method calls of a schedule provider.
fn call_count(container: &ContainerBuilder, provider: &str) -> usize {
    let provider = container.get_definition(provider).unwrap();
    provider.method_calls().len()
}

/// A container where `SchedulableCommand` has a task with `attributes`,
/// in the environment `env`.
fn container_with_task(env: Option<&str>, attributes: PhpArray) -> ContainerBuilder {
    let mut container = container();
    if let Some(env) = env {
        container.set_parameter("kernel.environment", env).unwrap();
    }
    let class = ns("SchedulableCommand");
    let definition = Definition::with_class(&class);
    definition.add_tag("console.command", PhpArray::new());
    definition.add_tag("scheduler.task", attributes);
    container.set_definition(&class, definition).unwrap();
    container
}

#[test]
fn testTaskIsScheduledWhenEnvironmentMatches() {
    let env = php_array!["prod", "staging"];
    let mut container = container_with_task(Some("prod"), with(every_hour(), "env", env));

    process(&mut container).unwrap();

    assert!(container.has_definition("scheduler.provider.default"));
    assert_eq!(1, call_count(&container, "scheduler.provider.default"));
}

#[test]
fn testTaskIsScheduledWhenEnvironmentMatchesWithStringEnv() {
    let mut container = container_with_task(Some("prod"), with(every_hour(), "env", "prod"));

    process(&mut container).unwrap();

    assert!(container.has_definition("scheduler.provider.default"));
}

#[test]
fn testTaskIsNotScheduledWhenEnvironmentDoesNotMatch() {
    let env = php_array!["prod", "staging"];
    let mut container = container_with_task(Some("dev"), with(every_hour(), "env", env));

    process(&mut container).unwrap();

    assert_eq!(0, call_count(&container, "scheduler.provider.default"));
}

#[test]
fn testScheduleAndItsReceiverSurviveWhenEveryTaskIsFilteredOut() {
    let attributes = with(with(every_hour(), "schedule", "nightly"), "env", "prod");
    let mut container = container_with_task(Some("dev"), attributes);

    process(&mut container).unwrap();

    // the worker command must keep working in every environment
    assert!(container.has_definition("messenger.transport.scheduler_nightly"));
    assert_eq!(0, call_count(&container, "scheduler.provider.nightly"));
}

#[test]
fn testUnknownEnvironmentIsReported() {
    let mut container = container_with_task(Some("dev"), with(every_hour(), "env", "porduction"));
    container
        .set_parameter(".container.known_envs", php_array!["dev", "test", "prod"])
        .unwrap();

    process(&mut container).unwrap();

    let log = container.get_compiler().get_log().join("\n");
    assert!(
        log.contains("is restricted to environment(s) \"porduction\""),
        "{log}"
    );
}

#[test]
fn testUnknownEnvironmentIsNotReportedWhenNoEnvironmentIsKnown() {
    let mut container = container_with_task(Some("dev"), with(every_hour(), "env", "staging"));

    process(&mut container).unwrap();

    assert_eq!(0, container.get_compiler().get_log().len());
}

#[test]
fn testTaskWithEmptyEnvIsScheduledInAnyEnvironment() {
    let attributes = with(every_hour(), "env", PhpArray::new());
    let mut container = container_with_task(Some("dev"), attributes);

    process(&mut container).unwrap();

    assert!(container.has_definition("scheduler.provider.default"));
}

#[test]
fn testTaskWithEnvIsScheduledWhenKernelEnvironmentIsUnknown() {
    let mut container = container_with_task(None, with(every_hour(), "env", "prod"));

    process(&mut container).unwrap();

    assert!(container.has_definition("scheduler.provider.default"));
}

/// `container()` with services that have no class.
fn container_with(services: &[&str]) -> ContainerBuilder {
    let mut container = container();
    for id in services {
        container.register(id, None).unwrap();
    }
    container
}

/// Registers `SchedulableCommand` as a service with an hourly task.
fn register_task(container: &mut ContainerBuilder, id: &str) -> Definition {
    let task = container
        .register(id, Some(&ns("SchedulableCommand")))
        .unwrap();
    task.add_tag("scheduler.task", every_hour());
    task
}

/// `['stateful' => true, 'cache_pool' => null, ...]`.
fn stateful_schedule(name: &str) -> PhpArray {
    let schedule = php_array![
        "stateful" => true,
        "cache_pool" => Value::Null,
        "lock_factory" => Value::Null,
        "process_only_last_missed_run" => false
    ];
    php_array![name => schedule]
}

#[test]
fn testSchedulerServicesAreDroppedWhenMessengerIsMissing() {
    let services = [
        "scheduler.messenger_transport_factory",
        "scheduler.event_listener",
        "console.command.scheduler_debug",
        "cache.scheduler",
    ];
    let mut container = container_with(&services);

    process(&mut container).unwrap();

    for id in services {
        assert!(!container.has_definition(id), "{id}");
    }
}

#[test]
fn testTheCachePoolIsDroppedWithoutAnApplicationPool() {
    let mut container = container_with(&[
        "scheduler.messenger_transport_factory",
        "messenger.transport_factory",
        "cache.scheduler",
    ]);

    process(&mut container).unwrap();

    assert!(!container.has_definition("cache.scheduler"));

    let mut container = container_with(&[
        "scheduler.messenger_transport_factory",
        "messenger.transport_factory",
        "cache.app",
        "cache.scheduler",
    ]);

    process(&mut container).unwrap();

    assert!(container.has_definition("cache.scheduler"));
}

#[test]
fn testStatefulScheduleIsNotLockedWithoutALockFactory() {
    let mut container = container_with(&[
        "scheduler.messenger_transport_factory",
        "messenger.transport_factory",
        "cache.app",
        "cache.scheduler",
    ]);
    register_task(&mut container, "app.task");
    container
        .set_parameter(".scheduler.schedules", stateful_schedule("default"))
        .unwrap();

    process(&mut container).unwrap();

    let provider = container
        .get_definition("scheduler.provider.default")
        .unwrap();
    let calls = provider.method_calls();
    let calls: Vec<&PhpArray> = calls.values().filter_map(Value::as_array).collect();

    let names: Vec<_> = calls
        .iter()
        .map(|call| call.get(&Key::Int(0)).cloned().unwrap())
        .collect();
    assert_eq!(vec![Value::from("add"), Value::from("stateful")], names);
    let arguments = calls[1]
        .get(&Key::Int(1))
        .and_then(Value::as_array)
        .unwrap();
    assert_eq!(1, arguments.len());
    assert_eq!(
        "cache.scheduler",
        Reference::from_value(arguments.get(&Key::Int(0)).unwrap())
            .unwrap()
            .to_string()
    );
}

#[test]
fn testConfiguringAnUnknownScheduleIsReported() {
    let mut container = container_with(&[
        "scheduler.messenger_transport_factory",
        "messenger.transport_factory",
    ]);
    register_task(&mut container, "app.task");
    container
        .set_parameter(".scheduler.schedules", stateful_schedule("unknown"))
        .unwrap();

    process(&mut container).unwrap();

    let log = container.get_compiler().get_log().join("\n");
    assert!(
        log.contains("Schedule \"unknown\" is configured but no task or schedule provider uses it; check for a typo (known schedules: \"default\")."),
        "{log}"
    );
    assert!(!container.has_definition("scheduler.provider.unknown"));
    assert!(!container.has_definition("messenger.transport.scheduler_unknown"));
}

#[test]
fn testMissingMessengerIsReportedWhenATaskIsDeclared() {
    let mut container = container_with(&["scheduler.messenger_transport_factory"]);
    register_task(&mut container, &ns("SchedulableCommand"))
        .add_tag("console.command", PhpArray::new());

    let error = process(&mut container).unwrap_err();

    assert!(
        error.to_string().contains(
            "Scheduler support cannot be enabled as the Messenger component is not enabled."
        ),
        "{error}"
    );
}

/// `messageOfTaskWithTags($taskAttributes, $tags)`.
fn message_of_task(attributes: &PhpArray, tags: &[&str]) -> Result<Definition, Error> {
    let mut container = container();

    let definition = Definition::with_class(&ns("SchedulableCommand"));
    for tag in tags {
        definition.add_tag(tag, PhpArray::new());
    }
    let mut task = every_hour();
    task.union(attributes);
    definition.add_tag("scheduler.task", task);
    container.set_definition("some.task", definition).unwrap();

    process(&mut container)?;

    Ok(message(&tasks(&container)[0]))
}

fn message_with_stamps(stamps: impl Into<Value>) -> Result<Definition, Error> {
    message_of_task(
        &with(PhpArray::new(), "stamps", stamps),
        &["console.command"],
    )
}

fn inner(message: &Definition) -> Definition {
    Definition::from_value(&message.argument(0).unwrap()).unwrap()
}

/// `$message->getArgument(1)`: the stamps of an envelope.
fn stamps(message: &Definition) -> Vec<Definition> {
    let stamps = message.argument(1).unwrap();
    let stamps = stamps.as_array().unwrap();
    stamps
        .values()
        .map(|stamp| Definition::from_value(stamp).unwrap())
        .collect()
}

#[test]
fn testStampsWrapTheMessageInAnEnvelope() {
    let message = message_with_stamps(php_array![ns("SomeStamp")]).unwrap();

    assert_eq!(Some(ENVELOPE), message.class().as_deref());
    assert_eq!(
        Some(RUN_COMMAND_MESSAGE),
        inner(&message).class().as_deref()
    );
    let classes: Vec<_> = stamps(&message).iter().map(Definition::class).collect();
    assert_eq!(vec![Some(ns("SomeStamp"))], classes);
}

#[test]
fn testStampsWrapAServiceCallMessageToo() {
    let attributes = php_array!["stamps" => php_array![ns("SomeStamp")]];
    let message = message_of_task(&attributes, &[]).unwrap();

    assert_eq!(Some(ENVELOPE), message.class().as_deref());
    assert_eq!(
        Some(SERVICE_CALL_MESSAGE),
        inner(&message).class().as_deref()
    );
}

#[test]
fn testStampsCanBeGivenAsASingleClassName() {
    let stamps = stamps(&message_with_stamps(ns("SomeStamp")).unwrap());

    assert_eq!(1, stamps.len());
    assert_eq!(Some(ns("SomeStamp")), stamps[0].class());
}

#[test]
fn testStampCanCarryConstructorArguments() {
    let mut classes = php_array![ns("SomeStamp")];
    let arguments = php_array!["batch", 5];
    classes.insert(
        ns("StampWithArguments").as_str(),
        Value::from(arguments.clone()),
    );
    let stamps = stamps(&message_with_stamps(classes).unwrap());

    assert_eq!(PhpArray::new(), stamps[0].arguments());
    assert_eq!(Some(ns("StampWithArguments")), stamps[1].class());
    assert_eq!(arguments, stamps[1].arguments());
}

#[test]
fn testStampsRideInsideTheRedispatchMessageWhenTransportsAreSet() {
    let attributes = php_array![
        "stamps" => php_array![ns("SomeStamp")],
        "transports" => "async"
    ];
    let message = message_of_task(&attributes, &["console.command"]).unwrap();

    assert_eq!(Some(REDISPATCH_MESSAGE), message.class().as_deref());
    assert_eq!(Some(ENVELOPE), inner(&message).class().as_deref());
    assert_eq!(Value::from("async"), message.argument(1).unwrap());
}

#[test]
fn testTaskWithoutStampsKeepsItsMessageUnwrapped() {
    let message = message_with_stamps(PhpArray::new()).unwrap();

    assert_eq!(Some(RUN_COMMAND_MESSAGE), message.class().as_deref());
}

#[track_caller]
fn assert_invalid_argument(error: &Error, message: &str) {
    assert_eq!(
        "Symfony\\Component\\DependencyInjection\\Exception\\InvalidArgumentException",
        error.class()
    );
    assert!(error.to_string().contains(message), "{error}");
}

#[test]
fn testStampInstanceIsRejected() {
    let stamp = Value::new_object(GenericObject::new(ns("SomeStamp"), PhpArray::new()));

    assert_invalid_argument(
        &message_with_stamps(php_array![stamp]).unwrap_err(),
        &format!(
            "must list stamp classes, not instances: pass \"{}::class\" instead",
            ns("SomeStamp")
        ),
    );
}

/// A class that is not an instantiable stamp.
#[track_caller]
fn assert_stamp_is_rejected(class: &str) {
    let class = ns(class);
    assert_invalid_argument(
        &message_with_stamps(php_array![class.as_str()]).unwrap_err(),
        &format!(
            "must list instantiable classes implementing \"{STAMP_INTERFACE}\", got \"{class}\"."
        ),
    );
}

#[test]
fn testClassThatDoesNotImplementStampInterfaceIsRejected() {
    assert_stamp_is_rejected("NotAStamp");
}

#[test]
fn testStampThatCannotBeInstantiatedIsRejected() {
    assert_stamp_is_rejected("AbstractStamp");
}

/// A container where the service `some.task` of `class` has a task.
fn container_with_service(class: &str, attributes: PhpArray) -> ContainerBuilder {
    let mut container = container();
    container
        .register("some.task", Some(&ns(class)))
        .unwrap()
        .add_tag("scheduler.task", attributes);
    container
}

#[test]
fn testTaskOnAClassWithoutInvokeIsRejected() {
    let mut container = container_with_service("NotATask", every_hour());

    assert_invalid_argument(
        &process(&mut container).unwrap_err(),
        &format!(
            "Invalid task service \"some.task\": class \"{}\" has no \"__invoke()\" method, and the task sets no \"method\" option. To dispatch a message on a schedule, return a \"RecurringMessage\" from a schedule provider instead.",
            ns("NotATask")
        ),
    );
}

#[test]
fn testTaskMethodThatDoesNotExistIsRejected() {
    let attributes = with(every_hour(), "method", "missing");
    let mut container = container_with_service("SchedulableCommand", attributes);

    assert_invalid_argument(
        &process(&mut container).unwrap_err(),
        &format!(
            "Invalid task service \"some.task\": method \"{}::missing()\" does not exist.",
            ns("SchedulableCommand")
        ),
    );
}

#[test]
fn testTaskMethodCanBeHandledByMagicCall() {
    let attributes = with(every_hour(), "method", "anything");
    let mut container = container_with_service("MagicCallTask", attributes);

    process(&mut container).unwrap();

    let message = message(&tasks(&container)[0]);

    assert_eq!(Some(SERVICE_CALL_MESSAGE), message.class().as_deref());
    assert_eq!(Value::from("anything"), message.argument(1).unwrap());
}
