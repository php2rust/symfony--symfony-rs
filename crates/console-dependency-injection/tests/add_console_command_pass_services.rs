//! The `AddConsoleCommandPassTest` tests that get commands from the
//! container the pass filled (`console.command_loader`, `LazyCommand`,
//! the `.command` services of invokable and method commands), with
//! upstream's names and assertions.
//!
//! The fixture classes are class metadata with constructors: a subclass
//! of `Command` makes a command whose handler has the class's
//! `#[AsCommand]`; another class makes a service object, and a registered
//! code resolver turns `Closure::fromCallable()` of it (or of `[$service,
//! $method]`) into the command's code, as PHP's reflection would.
//!
//! Upstream: symfony/console Tests/DependencyInjection/AddConsoleCommandPassTest.php

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_console_dependency_injection::AddConsoleCommandPass;
use php2rs_rustfony_console_dependency_injection::command_loader::command_loader_of;
use symfony_console::application::{Application, SharedCommand};
use symfony_console::attribute::argument::Argument;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::attribute::reflection::reflection_member::Parameter;
use symfony_console::command::command::{
    Code, Command, CommandHandler, SUCCESS, register_code_resolver,
};
use symfony_console::command::invokable_command::{Arg, Function, OUTPUT_INTERFACE};
use symfony_console::command_chain::CommandChain;
use symfony_console::command_loader::command_loader_interface::CommandLoaderInterface;
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::{CompletionSuggestions, Suggestion};
use symfony_console::exception::ConsoleError;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_option::{InputOption, Shortcut, VALUE_REQUIRED};
use symfony_console::output::output::BufferedOutput;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata,
};
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::compiler::{CompilerPassInterface, Pass, PassType};
use symfony_dependency_injection::container_interface::ContainerInterface;
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_dependency_injection::{ContainerBuilder, Definition, InvalidBehavior};

type R = Result<(), ConsoleError>;

const AS_COMMAND: &str = "Symfony\\Component\\Console\\Attribute\\AsCommand";
const COMMAND: &str = "Symfony\\Component\\Console\\Command\\Command";
const SIGNALABLE_COMMAND_INTERFACE: &str =
    "Symfony\\Component\\Console\\Command\\SignalableCommandInterface";
const NS: &str = "Symfony\\Component\\Console\\Tests\\DependencyInjection\\";
const METHOD_BASED_TEST_COMMAND: &str =
    "Symfony\\Component\\Console\\Tests\\Fixtures\\MethodBasedTestCommand";

fn ns(class: &str) -> String {
    format!("{NS}{class}")
}

/// `#[AsCommand(...)]` as attribute metadata.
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

/// `DescribedCommand::$initCounter`.
static INIT_COUNTER: AtomicUsize = AtomicUsize::new(0);

/// A subclass of `Command` with `#[AsCommand]` and nothing else.
struct AttributedCommand {
    class: String,
    attribute: AsCommand,
}

impl CommandHandler for AttributedCommand {
    fn class(&self) -> &str {
        &self.class
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(self.attribute.clone())
    }
}

/// `new $class()` of a `Command` subclass with `attribute`.
fn command_class(
    class: &str,
    arguments: PhpArray,
    attribute: fn() -> AsCommand,
    on_construct: fn(),
) -> ClassMetadata {
    let name = class.to_owned();
    with_attribute(
        ClassMetadata::class(class)
            .with_parent(COMMAND)
            .with_constructor(move |_| {
                on_construct();
                let command = Command::with_handler(
                    AttributedCommand {
                        class: name.clone(),
                        attribute: attribute(),
                    },
                    None,
                )
                .map_err(|e| {
                    symfony_dependency_injection::Error::new(
                        symfony_dependency_injection::ErrorKind::Other(e.class().to_owned()),
                        e.message(),
                    )
                })?;
                Ok(SharedCommand::new(command).to_value())
            }),
        arguments,
    )
}

/// `new $class()` of an invokable class (or a class of method commands):
/// a service object, `$interfaces` included.
fn service_class(class: ClassMetadata, interfaces: &'static [&'static str]) -> ClassMetadata {
    let name = class.name.clone();
    class.with_constructor(move |_| {
        let mut object = ServiceObject::new(name.as_str());
        for interface in interfaces {
            object = object.implements(*interface);
        }
        if interfaces.contains(&SIGNALABLE_COMMAND_INTERFACE) {
            object = object
                .method("getSubscribedSignals", |_, _| {
                    Ok(Value::Array(php_array![0 => 15]))
                })
                .method("handleSignal", |_, _| Ok(Value::Bool(false)));
        }
        Ok(object.into_value())
    })
}

/// The test file's fixture classes.
fn registry() -> Arc<ClassRegistry> {
    let mut r = ClassRegistry::new();
    php2rs_rustfony_console_dependency_injection::register_classes(&mut r);
    symfony_dependency_injection::service_locator::register_classes(&mut r);
    symfony_dependency_injection::closure::register_classes(&mut r);
    r.add_class(ClassMetadata::interface(SIGNALABLE_COMMAND_INTERFACE));

    r.add_class(command_class(
        &ns("DescribedCommand"),
        php_array!["name" => "|cmdname|cmdalias", "description" => "Just testing"],
        || {
            AsCommand::with(
                "|cmdname|cmdalias",
                Some("Just testing"),
                &[],
                false,
                None,
                &[],
            )
        },
        || {
            INIT_COUNTER.fetch_add(1, Ordering::SeqCst);
        },
    ));
    r.add_class(command_class(
        &ns("EscapedDefaultsFromPhpCommand"),
        php_array![
            "name" => "%cmd%|%cmdalias%",
            "description" => "Creates a 80% discount",
            "help" => "The %command.name% help content.",
        ],
        || {
            AsCommand::with(
                "%cmd%|%cmdalias%",
                Some("Creates a 80% discount"),
                &[],
                false,
                Some("The %command.name% help content."),
                &[],
            )
        },
        || {},
    ));
    r.add_class(command_class(
        &ns("CommandWithUsages"),
        php_array![
            "name" => "with-usages",
            "description" => "Just testing",
            "usages" => Value::Array(php_array![0 => "usage1"]),
        ],
        || {
            AsCommand::with(
                "with-usages",
                Some("Just testing"),
                &[],
                false,
                None,
                &["usage1"],
            )
        },
        || {},
    ));

    invokable_classes(&mut r);
    method_command_classes(&mut r);
    Arc::new(r)
}

/// The invokable fixture classes.
fn invokable_classes(r: &mut ClassRegistry) {
    let invokable = |class: &str, arguments: PhpArray| {
        with_attribute(ClassMetadata::class(&ns(class)), arguments)
            .with_method(method("__invoke", None))
    };
    r.add_class(service_class(
        invokable(
            "InvokableCommand",
            php_array![
                "name" => "invokable",
                "description" => "Just testing",
                "help" => "The %command.name% help content.",
            ],
        ),
        &[],
    ));
    r.add_class(service_class(
        invokable(
            "InvokableCommandWithUsages",
            php_array![
                "name" => "invokable-usages",
                "description" => "Just testing",
                "help" => "The %command.name% help content.",
                "usages" => Value::Array(php_array![0 => "usage1", 1 => "usage2"]),
            ],
        ),
        &[],
    ));
    r.add_class(service_class(
        invokable(
            "DescriptionWithPercentageSignsCommand",
            php_array![
                "name" => "description-percentage-signs",
                "description" => "Just testing %percentage-signs%",
            ],
        ),
        &[],
    ));
    r.add_class(service_class(
        invokable(
            "InvokableSignalableCommand",
            php_array![
                "name" => "invokable-signalable",
                "description" => "Just testing",
                "help" => "The %command.name% help content.",
            ],
        )
        .with_interfaces(&[SIGNALABLE_COMMAND_INTERFACE]),
        &[SIGNALABLE_COMMAND_INTERFACE],
    ));
}

/// `new InputOption('context', 'c', InputOption::VALUE_REQUIRED, ...)`.
fn context_option(description: &str, default: Value, suggested: Vec<Value>) -> InputOption {
    InputOption::new(
        "context",
        Shortcut::One("c"),
        Some(VALUE_REQUIRED),
        description,
        default,
        SuggestedValues::list(suggested),
    )
    .unwrap()
}

/// The fixture classes of method commands.
fn method_command_classes(r: &mut ClassRegistry) {
    r.add_class(service_class(
        with_attribute(
            ClassMetadata::class(&ns("GroupedCommands")),
            php_array![
                "name" => "group",
                "description" => "A group without code of its own",
                "options" => Value::Array(PhpArray::list([Value::new_object(context_option(
                    "The context",
                    Value::from("default"),
                    vec![Value::from("a"), Value::new_object(Suggestion::new("b", "B"))],
                ))])),
            ],
        )
        .with_method(method(
            "one",
            Some(php_array!["name" => "one", "aliases" => Value::Array(php_array![0 => "1"]), "hidden" => true]),
        ))
        .with_method(method(
            "two",
            Some(php_array!["name" => "sub:two", "description" => "Sub two"]),
        ))
        .with_method(method("three", None)),
        &[],
    ));
    r.add_class(service_class(
        with_attribute(
            ClassMetadata::class(&ns("DockerCommands")),
            php_array![
                "name" => "docker",
                "description" => "Manage containers",
                "options" => Value::Array(PhpArray::list([Value::new_object(context_option(
                    "",
                    Value::Null,
                    Vec::new(),
                ))])),
            ],
        )
        .with_method(method("up", Some(php_array!["name" => "compose:up"]))),
        &[],
    ));
    r.add_class(command_class(
        &ns("ExplicitGroupCommand"),
        php_array!["name" => "group", "description" => "An explicit command"],
        || AsCommand::with("group", Some("An explicit command"), &[], false, None, &[]),
        || {},
    ));
    r.add_class(service_class(
        with_attribute(
            ClassMetadata::class(&ns("HiddenGroupCommands")),
            php_array!["name" => "hidden-group", "hidden" => true],
        )
        .with_method(method("one", Some(php_array!["name" => "one"])))
        .with_method(method(
            "two",
            Some(php_array!["name" => "two", "hidden" => true]),
        )),
        &[],
    ));
    r.add_class(service_class(
        with_attribute(
            ClassMetadata::class(METHOD_BASED_TEST_COMMAND),
            php_array![0 => "app:cmd0"],
        )
        .with_method(method("__invoke", None))
        .with_method(method("cmd1", Some(php_array![0 => "cmd1"])))
        .with_method(method("cmd2", Some(php_array![0 => "cmd2"]))),
        &[],
    ));
}

/// The service and method of `Closure::fromCallable($service)` or
/// `Closure::fromCallable([$service, $method])`.
fn callable_of(callable: &Value) -> Option<(Value, String)> {
    let callable = Closure::from_value(callable)?.callable()?.clone();
    match &callable {
        Value::Object(_) => Some((callable, "__invoke".to_owned())),
        Value::Array(pair) => {
            let mut values = pair.values();
            let service = values.next()?.clone();
            let method = values.next()?.to_php_string()?;
            Some((service, method.to_string_lossy().into_owned()))
        }
        _ => None,
    }
}

/// What PHP's reflection reads of the fixtures' methods: their
/// parameters, `#[AsCommand]` and what they do.
fn fixture_code(callable: &Value) -> Option<Code> {
    let (this, method_name) = callable_of(callable)?;
    let class = this.as_object()?.class().to_owned();
    let short = class.rsplit('\\').next().unwrap_or_default().to_owned();
    let (parameters, class_attribute, method_attribute) = reflection(&short, &method_name)?;

    let written = if method_name == "__invoke" {
        "cmd0".to_owned()
    } else {
        method_name.clone()
    };
    // The invokable fixtures return void; the method commands an int.
    let writes = short == "MethodBasedTestCommand";
    let returns_int = writes || short.ends_with("Commands");
    let mut function = Function::method(&class, &method_name, parameters, move |invocation| {
        if let Some(Arg::CommandChain(chain)) = invocation.arguments.first() {
            let context = chain
                .get_input("docker")
                .expect("the input of docker")
                .get_option("context")?;
            let context = context.to_php_string().expect("a string");
            invocation.output.write(&context.to_string_lossy())?;
        }
        if writes {
            invocation.output.write(&written)?;
        }
        Ok(if returns_int {
            Value::Int(SUCCESS)
        } else {
            Value::Null
        })
    })
    .bound_to(this.clone())
    .with_callable(this);
    function.class_attribute = class_attribute;
    function.method_attribute = method_attribute;
    Some(function.into())
}

/// What PHP's reflection reads of a fixture method: its parameters, and
/// `#[AsCommand]` on its class and on itself.
type Reflection = (Vec<Parameter>, Option<AsCommand>, Option<AsCommand>);

/// An invokable fixture: no parameters, `#[AsCommand]` on its class.
fn invokable(
    name: &str,
    description: Option<&str>,
    help: Option<&str>,
    usages: &[&str],
) -> Reflection {
    (
        Vec::new(),
        Some(AsCommand::with(name, description, &[], false, help, usages)),
        None,
    )
}

fn reflection(short: &str, method_name: &str) -> Option<Reflection> {
    let output = || Parameter::new("o").typed(OUTPUT_INTERFACE);
    Some(match (short, method_name) {
        ("InvokableCommand", "__invoke") => invokable(
            "invokable",
            Some("Just testing"),
            Some("The %command.name% help content."),
            &[],
        ),
        ("InvokableCommandWithUsages", "__invoke") => invokable(
            "invokable-usages",
            Some("Just testing"),
            Some("The %command.name% help content."),
            &["usage1", "usage2"],
        ),
        ("DescriptionWithPercentageSignsCommand", "__invoke") => invokable(
            "description-percentage-signs",
            Some("Just testing %percentage-signs%"),
            None,
            &[],
        ),
        ("InvokableSignalableCommand", "__invoke") => invokable(
            "invokable-signalable",
            Some("Just testing"),
            Some("The %command.name% help content."),
            &[],
        ),
        ("GroupedCommands", "one" | "two" | "three") => (
            Vec::new(),
            Some(AsCommand::with(
                "group",
                Some("A group without code of its own"),
                &[],
                false,
                None,
                &[],
            )),
            match method_name {
                "one" => Some(AsCommand::with("one", None, &["1"], true, None, &[])),
                "two" => Some(AsCommand::with(
                    "sub:two",
                    Some("Sub two"),
                    &[],
                    false,
                    None,
                    &[],
                )),
                _ => None,
            },
        ),
        ("DockerCommands", "up") => (
            vec![
                Parameter::new("chain").typed(CommandChain::CLASS),
                Parameter::new("output").typed(OUTPUT_INTERFACE),
            ],
            Some(AsCommand::with(
                "docker",
                Some("Manage containers"),
                &[],
                false,
                None,
                &[],
            )),
            Some(AsCommand::new("compose:up")),
        ),
        ("HiddenGroupCommands", "one" | "two") => (
            Vec::new(),
            Some(AsCommand::with("hidden-group", None, &[], true, None, &[])),
            Some(AsCommand::with(
                method_name,
                None,
                &[],
                method_name == "two",
                None,
                &[],
            )),
        ),
        ("MethodBasedTestCommand", "__invoke" | "cmd1" | "cmd2") => (
            if method_name == "cmd1" {
                vec![
                    output(),
                    Parameter::new("name")
                        .typed("?string")
                        .optional(Value::Null)
                        .with(Argument::default()),
                ]
            } else {
                vec![output()]
            },
            Some(AsCommand::new("app:cmd0")),
            (method_name != "__invoke").then(|| AsCommand::new(method_name)),
        ),
        _ => return None,
    })
}

fn container() -> ContainerBuilder {
    register_code_resolver(fixture_code);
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

/// The container as a shared builder (its service closures resolve
/// through it).
fn shared(container: ContainerBuilder) -> Arc<Mutex<ContainerBuilder>> {
    let shared = Arc::new(Mutex::new(container));
    shared.lock().unwrap().set_shared(Arc::downgrade(&shared));
    shared
}

fn compiled(mut container: ContainerBuilder) -> Arc<Mutex<ContainerBuilder>> {
    container.compile(false).unwrap();
    shared(container)
}

/// `$container->get('console.command_loader')`.
fn loader(container: &Mutex<ContainerBuilder>) -> Arc<dyn CommandLoaderInterface> {
    let value = ContainerInterface::get(
        container,
        "console.command_loader",
        InvalidBehavior::Exception,
    )
    .unwrap()
    .unwrap();
    command_loader_of(&value).expect("a command loader")
}

#[test]
fn testProcessFallsBackToDefaultDescription() -> R {
    let mut container = container();
    container
        .register("with-defaults", Some(&ns("DescribedCommand")))
        .unwrap()
        .add_tag("console.command", PhpArray::new());

    let mut pass = AddConsoleCommandPass::new();
    pass.process(&mut container).unwrap();

    let container = shared(container);
    let init_counter = INIT_COUNTER.load(Ordering::SeqCst);
    let command = loader(&container).get("cmdname")?;

    assert!(command.is_lazy());
    assert_eq!(vec!["cmdalias".to_owned()], command.aliases());
    assert_eq!("Just testing", command.description());
    assert!(command.is_hidden());
    assert!(command.is_enabled()?);
    assert_eq!(init_counter, INIT_COUNTER.load(Ordering::SeqCst));

    assert_eq!("", command.lock().get_help());
    assert_eq!(1 + init_counter, INIT_COUNTER.load(Ordering::SeqCst));
    Ok(())
}

#[test]
fn testEscapesDefaultFromPhp() -> R {
    let mut container = container();
    container
        .register("to-escape", Some(&ns("EscapedDefaultsFromPhpCommand")))
        .unwrap()
        .add_tag("console.command", PhpArray::new());

    let mut pass = AddConsoleCommandPass::new();
    pass.process(&mut container).unwrap();

    let container = shared(container);
    let command = loader(&container).get("%%cmd%%")?;

    assert!(command.is_lazy());
    assert_eq!(Some("%cmd%".to_owned()), command.name());
    assert_eq!(vec!["%cmdalias%".to_owned()], command.aliases());
    assert_eq!("Creates a 80% discount", command.description());
    assert_eq!(
        "The %command.name% help content.",
        command.lock().get_help()
    );
    Ok(())
}

#[test]
fn testProcessInvokableCommand() -> R {
    let mut container = container();
    add_pass(&mut container);

    let definition = Definition::new(Some(&ns("InvokableCommand")), PhpArray::new());
    definition.add_tag(
        "console.command",
        php_array![
            "command" => "invokable",
            "description" => "The command description",
            "usages" => Value::Array(php_array![0 => "usage1", 1 => "usage2"]),
            "help" => "The %command.name% command help content.",
        ],
    );
    container
        .set_definition("invokable_command", definition)
        .unwrap();

    let container = compiled(container);
    let command = loader(&container).get("invokable")?;

    assert!(container.lock().unwrap().has("invokable_command.command"));
    assert_eq!("The command description", command.description());
    let command = command.lock();
    assert_eq!(
        "The %command.name% command help content.",
        command.get_help()
    );
    assert_eq!(2, command.get_usages().len());
    assert!(command.get_usages()[0].contains("usage1"));
    Ok(())
}

#[test]
fn testProcessCommandSubclassAddsTheUsagesOfItsAttributeOnce() -> R {
    let mut container = container();
    add_pass(&mut container);
    container
        .register("command_with_usages", Some(&ns("CommandWithUsages")))
        .unwrap()
        .add_tag(
            "console.command",
            php_array!["command" => "with-usages", "description" => "Just testing"],
        );

    let container = compiled(container);
    let command = loader(&container).get("with-usages")?;

    assert_eq!(
        vec!["with-usages usage1".to_owned()],
        command.lock().get_usages().to_vec()
    );
    Ok(())
}

#[test]
fn testProcessInvokableCommandReadsHelpAndUsagesFromItsAttribute() -> R {
    let mut container = container();
    add_pass(&mut container);
    container
        .register("invokable_command", Some(&ns("InvokableCommandWithUsages")))
        .unwrap()
        .add_tag(
            "console.command",
            php_array!["command" => "invokable-usages", "description" => "Just testing"],
        );

    let container = compiled(container);
    let command = loader(&container).get("invokable-usages")?;

    let command = command.lock();
    assert_eq!("The %command.name% help content.", command.get_help());
    assert_eq!(
        vec![
            "invokable-usages usage1".to_owned(),
            "invokable-usages usage2".to_owned()
        ],
        command.get_usages().to_vec()
    );
    Ok(())
}

#[test]
fn testProcessInvokableSignalableCommand() -> R {
    let mut container = container();
    add_pass(&mut container);

    let definition = Definition::new(Some(&ns("InvokableSignalableCommand")), PhpArray::new());
    definition.add_tag(
        "console.command",
        php_array![
            "command" => "invokable-signalable",
            "description" => "The command description",
            "help" => "The %command.name% command help content.",
        ],
    );
    container
        .set_definition("invokable_signalable_command", definition)
        .unwrap();

    let container = compiled(container);
    let command = loader(&container).get("invokable-signalable")?;

    assert!(
        container
            .lock()
            .unwrap()
            .has("invokable_signalable_command.command")
    );
    assert_eq!("The command description", command.description());
    assert_eq!(
        "The %command.name% command help content.",
        command.lock().get_help()
    );
    assert_eq!(
        vec![15],
        command.get_command()?.lock().get_subscribed_signals()?
    );
    Ok(())
}

#[test]
fn testProcessCommandWithDescriptionWithpercentageSigns() -> R {
    let mut container = container();
    container
        .register(
            "description_with_percentage_signs_command",
            Some(&ns("DescriptionWithPercentageSignsCommand")),
        )
        .unwrap()
        .add_tag("console.command", PhpArray::new());
    let mut pass = AddConsoleCommandPass::new();
    pass.process(&mut container).unwrap();

    let container = shared(container);
    let command = loader(&container).get("description-percentage-signs")?;

    assert!(
        container
            .lock()
            .unwrap()
            .has("description_with_percentage_signs_command.command")
    );
    assert_eq!("Just testing %percentage-signs%", command.description());
    Ok(())
}

/// A definition of `class` tagged `console.command` once and once per
/// method (`$tags`: the method and the tag's other attributes).
fn method_commands(class: &str, tags: &[PhpArray]) -> Definition {
    let definition = Definition::new(Some(class), PhpArray::new());
    definition.add_tag("console.command", PhpArray::new());
    for tag in tags {
        definition.add_tag("console.command", tag.clone());
    }
    definition
}

#[test]
fn testProcessMultiCommandSameClass() -> R {
    let mut container = container();

    let definition = method_commands(
        METHOD_BASED_TEST_COMMAND,
        &[
            php_array!["method" => "cmd1"],
            php_array!["method" => "cmd2"],
        ],
    );
    container
        .set_definition(METHOD_BASED_TEST_COMMAND, definition)
        .unwrap();

    AddConsoleCommandPass::new()
        .process(&mut container)
        .unwrap();
    let container = compiled(container);

    let loader = loader(&container);

    assert_eq!(
        vec![
            "app:cmd0".to_owned(),
            "app:cmd0:cmd1".to_owned(),
            "app:cmd0:cmd2".to_owned()
        ],
        loader.get_names()?
    );

    for (name, display) in [
        ("app:cmd0", "cmd0"),
        ("app:cmd0:cmd1", "cmd1"),
        ("app:cmd0:cmd2", "cmd2"),
    ] {
        let mut command_tester = CommandTester::new(loader.get(name)?);
        assert_eq!(
            SUCCESS,
            command_tester.execute(PhpArray::new(), ExecuteOptions::default())?
        );
        assert_eq!(display, command_tester.get_display(false)?);
    }
    Ok(())
}

#[test]
fn testProcessPrefixesMethodCommandsWithTheClassLevelName() -> R {
    let mut container = container();

    let class = ns("GroupedCommands");
    let definition = method_commands(
        &class,
        &[
            php_array!["method" => "one"],
            php_array!["method" => "two"],
            php_array!["method" => "three", "command" => "tagged|t"],
        ],
    );
    container.set_definition(&class, definition).unwrap();

    AddConsoleCommandPass::new()
        .process(&mut container)
        .unwrap();
    let container = compiled(container);

    let loader = loader(&container);

    assert_eq!(
        vec![
            "group:one".to_owned(),
            "group:1".to_owned(),
            "group:sub:two".to_owned(),
            "group:tagged".to_owned(),
            "group:t".to_owned(),
            "group".to_owned()
        ],
        loader.get_names()?
    );
    assert!(
        container.lock().unwrap().has(&format!("{class}.command")),
        "A class-level attribute without __invoke() registers the group command."
    );
    assert!(loader.get("group:one")?.is_hidden());
    assert_eq!(
        vec!["group:1".to_owned()],
        loader.get("group:one")?.aliases()
    );
    assert_eq!("Sub two", loader.get("group:sub:two")?.description());

    // PhpDumper's part of the test has no counterpart: the pass gives the
    // container scalars and definitions, never the InputOption
    let group = loader.get("group")?;
    assert_eq!("A group without code of its own", group.description());
    let definition = group.lock().get_definition().clone();
    let option = definition.get_option("context")?;
    assert_eq!(Some("c"), option.get_shortcut());
    assert!(option.is_value_required());
    assert_eq!(&Value::from("default"), option.get_default());
    let mut suggestions = CompletionSuggestions::default();
    option.complete(&CompletionInput::from_tokens(vec![], 0), &mut suggestions)?;
    let suggestions = suggestions.get_value_suggestions();
    let values: Vec<&str> = suggestions.iter().map(Suggestion::get_value).collect();
    assert_eq!(vec!["a", "b"], values);
    assert_eq!("B", suggestions[1].get_description());
    Ok(())
}

#[test]
fn testProcessedGroupRunsAsACommandTree() -> R {
    let mut container = container();

    let class = ns("DockerCommands");
    container
        .set_definition(
            &class,
            method_commands(&class, &[php_array!["method" => "up"]]),
        )
        .unwrap();

    AddConsoleCommandPass::new()
        .process(&mut container)
        .unwrap();
    let container = compiled(container);

    let mut application = Application::default();
    application.set_auto_exit(false);
    application.set_command_loader(loader(&container));

    let mut output = BufferedOutput::new(None, false, None);
    let mut input = Input::argv(&["cli.php", "docker", "-c", "prod", "compose", "up"], None)?;
    assert_eq!(0, application.run(&mut input, &mut output)?);
    assert_eq!("prod", output.fetch());

    let mut input = Input::argv(&["cli.php", "docker"], None)?;
    assert_eq!(1, application.run(&mut input, &mut output)?);
    let display = output.fetch();
    assert!(display.contains("docker:compose:up"), "{display}");
    Ok(())
}

/// `groupRegistrationOrderProvider`: the group first, then the explicit
/// command first.
#[test]
fn testACommandRegisteredUnderTheGroupNameKeepsIt() -> R {
    for group_first in [true, false] {
        let mut container = container();

        let group = method_commands(&ns("GroupedCommands"), &[php_array!["method" => "one"]]);
        let explicit = method_commands(&ns("ExplicitGroupCommand"), &[]);

        let mut services = [("group_service", group), ("explicit_service", explicit)];
        if !group_first {
            services.reverse();
        }
        for (id, definition) in services {
            container.set_definition(id, definition).unwrap();
        }

        AddConsoleCommandPass::new()
            .process(&mut container)
            .unwrap();
        let container = compiled(container);

        let loader = loader(&container);

        assert_eq!("An explicit command", loader.get("group")?.description());
        assert!(loader.has("group:one")?);
    }
    Ok(())
}

#[test]
fn testProcessHidesTheMethodCommandsOfAHiddenClassLevelName() -> R {
    let mut container = container();

    let class = ns("HiddenGroupCommands");
    let definition = method_commands(
        &class,
        &[php_array!["method" => "one"], php_array!["method" => "two"]],
    );
    container.set_definition(&class, definition).unwrap();

    AddConsoleCommandPass::new()
        .process(&mut container)
        .unwrap();
    let container = compiled(container);

    let loader = loader(&container);

    assert_eq!(
        vec![
            "hidden-group:one".to_owned(),
            "hidden-group:two".to_owned(),
            "hidden-group".to_owned()
        ],
        loader.get_names()?
    );
    assert!(loader.get("hidden-group")?.is_hidden());
    assert!(loader.get("hidden-group:one")?.is_hidden());
    assert!(loader.get("hidden-group:two")?.is_hidden());
    Ok(())
}
