//! `ConsoleBundleTest`: a kernel with `ConsoleBundle` booted, and an
//! application over its container, with upstream's names and assertions.
//!
//! `TestConsoleKernel` is an [`AbstractKernel`] over a Rust subclass that
//! registers `ConsoleBundle` (and the `ServicesBundle` it requires) and,
//! in `build()`, `ConsoleBundleTestCommand` tagged `console.command`. The
//! class registry stands in for the autoloader: this crate's classes,
//! event-dispatcher's, the DI run-time classes and the fixture command
//! (a `Command` subclass with `#[AsCommand(name: 'test:hello')]`). Each
//! test has its own project directory (upstream's share one and remove it
//! after each test).
//!
//! Upstream: symfony/console Tests/ConsoleBundleTest.php

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_console_dependency_injection::application_container::SymfonyContainer;
use php2rs_rustfony_console_dependency_injection::{CONSOLE_BUNDLE, ConsoleBundle};
use rstest::rstest;
use symfony_console::application::{Application, SharedCommand};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::attribute::reflection::reflection_member::Parameter;
use symfony_console::command::command::{
    Code, Command, CommandHandler, SUCCESS, register_code_resolver,
};
use symfony_console::command::invokable_command::{Function, OUTPUT_INTERFACE};
use symfony_console::exception::ConsoleError;
use symfony_console::input::input::Input;
use symfony_console::output::output::OutputInterface;
use symfony_console::tester::application_tester::{ApplicationTester, RunOptions};
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{
    AbstractKernel, BundleClasses, BundleInterface, KernelInterface, KernelSubclass,
    SERVICES_BUNDLE, ServicesBundle,
};
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_dependency_injection::{Error, ErrorKind, InvalidBehavior};

type R = std::result::Result<(), ConsoleError>;

const COMMAND: &str = "Symfony\\Component\\Console\\Command\\Command";
const AS_COMMAND: &str = "Symfony\\Component\\Console\\Attribute\\AsCommand";
const TEST_COMMAND: &str = "Symfony\\Component\\Console\\Tests\\ConsoleBundleTestCommand";
const TEST_SERVICE: &str = "Symfony\\Component\\Console\\Tests\\ConsoleBundleTestService";
const METHOD_COMMANDS: &str = "Symfony\\Component\\Console\\Tests\\ConsoleBundleTestMethodCommands";
const INVOKABLE_COMMAND: &str =
    "Symfony\\Component\\Console\\Tests\\ConsoleBundleTestInvokableCommand";
const METHOD_INVOKABLE_COMMAND: &str =
    "Symfony\\Component\\Console\\Tests\\ConsoleBundleTestMethodInvokableCommand";
const LOADER_INTERFACE: &str = "Symfony\\Component\\Config\\Loader\\LoaderInterface";
const CONTRACTS_EVENT_DISPATCHER_INTERFACE: &str =
    "Symfony\\Contracts\\EventDispatcher\\EventDispatcherInterface";

/// `$this->varDir`, removed when dropped (`tearDown()`).
struct VarDir(PathBuf);

impl VarDir {
    fn new(test: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sf_console_bundle_test_{test}_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        Self(dir)
    }

    fn path(&self) -> String {
        self.0.to_string_lossy().replace('\\', "/")
    }
}

impl Drop for VarDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `ConsoleBundleTestCommand`.
struct ConsoleBundleTestCommand;

impl CommandHandler for ConsoleBundleTestCommand {
    fn class(&self) -> &'static str {
        TEST_COMMAND
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "test:hello",
            Some("A test command"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        _input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> std::result::Result<i64, ConsoleError> {
        output.write("Hello!")?;
        Ok(SUCCESS)
    }
}

/// `#[AsCommand($name, aliases: [$alias], hidden: $hidden)]`.
fn as_command(name: &str, alias: Option<&str>, hidden: bool) -> AttributeMetadata {
    let aliases = PhpArray::list(alias.map(Value::from));
    AttributeMetadata {
        class: AS_COMMAND.to_owned(),
        arguments: php_array![
            "name" => name,
            "aliases" => Value::Array(aliases),
            "hidden" => hidden,
        ],
    }
}

/// The service, and the commands whose methods write its greeting.
fn greeting_classes(r: &mut ClassRegistry) {
    let object = |class: &'static str| {
        ClassMetadata::class(class)
            .with_constructor(move |_| Ok(ServiceObject::new(class).into_value()))
    };
    r.add_class(ClassMetadata::class(TEST_SERVICE).with_constructor(|_| {
        let greet = |_: &ServiceObject, _: &[Value]| Ok(Value::from("Hello service!"));
        Ok(ServiceObject::new(TEST_SERVICE)
            .method("greet", greet)
            .into_value())
    }));
    let method = |name: &str| {
        MethodMetadata::public(name)
            .with_parameters(vec![
                ParameterMetadata::new("output", Some(OUTPUT_INTERFACE)),
                ParameterMetadata::new("service", Some(TEST_SERVICE)),
            ])
            .with_return_type("int")
    };

    let mut create = method("create");
    create.attributes = vec![as_command("create", Some("add"), false)];
    let mut commands = object(METHOD_COMMANDS).with_method(create);
    commands.attributes = vec![as_command("test:users", None, false)];
    r.add_class(commands);

    let mut invokable = object(INVOKABLE_COMMAND).with_method(method("__invoke"));
    invokable.attributes = vec![as_command("test:greet", Some("test:hi"), true)];
    r.add_class(invokable);

    let mut invoke = method("__invoke");
    invoke.attributes = vec![as_command(
        "test:method-greet",
        Some("test:method-hi"),
        true,
    )];
    r.add_class(object(METHOD_INVOKABLE_COMMAND).with_method(invoke));
}

/// The code of the greeting commands, and what reflection reads of it.
fn greeting_code(callable: &Value) -> Option<Code> {
    let callable = Closure::from_value(callable)?.callable()?.clone();
    let this = match &callable {
        Value::Array(pair) => pair.values().next()?.clone(),
        _ => callable,
    };
    let class = this.as_object()?.class().to_owned();
    let hidden = |name, alias| AsCommand::with(name, None, &[alias], true, None, &[]);
    let (method, on_class, on_method) = match class.as_str() {
        METHOD_COMMANDS => (
            "create",
            Some(AsCommand::new("test:users")),
            Some(AsCommand::with("create", None, &["add"], false, None, &[])),
        ),
        INVOKABLE_COMMAND => ("__invoke", Some(hidden("test:greet", "test:hi")), None),
        METHOD_INVOKABLE_COMMAND => (
            "__invoke",
            None,
            Some(hidden("test:method-greet", "test:method-hi")),
        ),
        _ => return None,
    };
    let parameters = vec![
        Parameter::new("output").typed(OUTPUT_INTERFACE),
        Parameter::new("service").typed(TEST_SERVICE),
    ];
    let mut function = Function::method(&class, method, parameters, |invocation| {
        let greeting = invocation
            .value(1)
            .as_object()
            .and_then(|service| service.call_method("greet", &[]))
            .expect("greet()")
            .map_err(ConsoleError::Thrown)?;
        let greeting = greeting.to_php_string().expect("a string");
        invocation.output.write(&greeting.to_string_lossy())?;
        Ok(Value::Int(SUCCESS))
    })
    .bound_to(this.clone())
    .with_callable(this);
    function.class_attribute = on_class;
    function.method_attribute = on_method;
    Some(function.into())
}

fn registry() -> Arc<ClassRegistry> {
    static REGISTRY: OnceLock<Arc<ClassRegistry>> = OnceLock::new();
    REGISTRY
        .get_or_init(|| {
            let mut r = ClassRegistry::new();
            php2rs_rustfony_console_dependency_injection::register_classes(&mut r);
            symfony_event_dispatcher::dependency_injection::register_classes(&mut r);
            symfony_dependency_injection::service_locator::register_classes(&mut r);
            symfony_dependency_injection::closure::register_classes(&mut r);
            symfony_dependency_injection::services_resetter::register_classes(&mut r);
            symfony_dependency_injection::kernel::file_locator::register_classes(&mut r);
            symfony_dependency_injection::config::run_time::register_classes(&mut r);
            symfony_dependency_injection::parameter_bag::container_bag_object::register_classes(
                &mut r,
            );
            // symfony/config is installed
            r.add_class(ClassMetadata::interface(LOADER_INTERFACE));
            let mut command = ClassMetadata::class(TEST_COMMAND)
                .with_parent(COMMAND)
                .with_constructor(|_| {
                    let command =
                        Command::with_handler(ConsoleBundleTestCommand, None).map_err(|e| {
                            Error::new(ErrorKind::Other(e.class().to_owned()), e.message())
                        })?;
                    Ok(SharedCommand::new(command).to_value())
                });
            command.attributes = vec![AttributeMetadata {
                class: AS_COMMAND.to_owned(),
                arguments: php_array!["name" => "test:hello", "description" => "A test command"],
            }];
            r.add_class(command);
            greeting_classes(&mut r);
            Arc::new(r)
        })
        .clone()
}

fn bundle_classes() -> &'static BundleClasses {
    static CLASSES: OnceLock<BundleClasses> = OnceLock::new();
    CLASSES.get_or_init(|| {
        BundleClasses::new()
            .with(SERVICES_BUNDLE, Vec::new(), || {
                Arc::new(ServicesBundle::bundle())
            })
            .with(CONSOLE_BUNDLE, ConsoleBundle::required_bundles(), || {
                Arc::new(ConsoleBundle::bundle())
            })
    })
}

/// `TestConsoleKernel`.
struct TestConsoleKernel {
    dir: String,
    manual_tags: bool,
}

impl KernelSubclass for TestConsoleKernel {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Console\\Tests\\TestConsoleKernel"
    }

    fn get_project_dir(&self, _kernel: &AbstractKernel<Self>) -> Result<String> {
        Ok(self.dir.clone())
    }

    fn register_bundles(
        &self,
        _kernel: &AbstractKernel<Self>,
    ) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(vec![Arc::new(ConsoleBundle::bundle())])
    }

    fn build(
        &self,
        _kernel: &AbstractKernel<Self>,
        container: &mut ContainerBuilder,
    ) -> Result<()> {
        container
            .register(TEST_COMMAND, Some(TEST_COMMAND))?
            .add_tag("console.command", PhpArray::new());

        container.register(TEST_SERVICE, Some(TEST_SERVICE))?;

        for (class, tag) in [
            (METHOD_COMMANDS, php_array!["method" => "create"]),
            (INVOKABLE_COMMAND, PhpArray::new()),
        ] {
            let definition = container.register(class, Some(class))?;
            definition
                .set_autowired(true)
                .set_autoconfigured(!self.manual_tags);

            if self.manual_tags {
                definition
                    .add_tag("console.command", tag)
                    .add_tag("console.command.service_arguments", PhpArray::new());
            }
        }

        if self.manual_tags {
            container
                .register(METHOD_INVOKABLE_COMMAND, Some(METHOD_INVOKABLE_COMMAND))?
                .set_autowired(true)
                .add_tag("console.command", php_array!["method" => "__invoke"])
                .add_tag("console.command.service_arguments", PhpArray::new());
        }
        Ok(())
    }

    fn bundle_classes(&self) -> &BundleClasses {
        bundle_classes()
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(registry())
    }
}

/// `$this->createKernel()`, booted.
fn booted_kernel(var_dir: &VarDir) -> Arc<AbstractKernel<TestConsoleKernel>> {
    create_kernel(var_dir, false)
}

/// `$this->createKernel($manualTags)`, booted.
fn create_kernel(var_dir: &VarDir, manual_tags: bool) -> Arc<AbstractKernel<TestConsoleKernel>> {
    register_code_resolver(greeting_code);
    let kernel = AbstractKernel::new(
        "test",
        true,
        TestConsoleKernel {
            dir: var_dir.path(),
            manual_tags,
        },
    )
    .unwrap();
    kernel.boot().unwrap();
    kernel
}

/// `new Application('test', '1.0', $kernel->getContainer())`, with
/// `setAutoExit(false)`.
fn application(kernel: &AbstractKernel<TestConsoleKernel>) -> Application {
    let mut app = SymfonyContainer::application("test", "1.0", kernel.container().unwrap());
    app.set_auto_exit(false);
    app
}

#[test]
fn testCommandsAreDiscovered() -> R {
    let var_dir = VarDir::new("commands_are_discovered");
    let kernel = booted_kernel(&var_dir);
    let mut app = application(&kernel);

    assert!(app.has("test:hello")?);
    Ok(())
}

#[test]
fn testEventDispatcherIsRegistered() {
    let var_dir = VarDir::new("event_dispatcher_is_registered");
    let kernel = booted_kernel(&var_dir);
    let container = kernel.container().unwrap();

    assert!(container.has("event_dispatcher"));
    let dispatcher = container
        .get("event_dispatcher", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    assert!(
        dispatcher
            .as_object()
            .unwrap()
            .instance_of(CONTRACTS_EVENT_DISPATCHER_INTERFACE)
    );
}

#[test]
fn testArgumentResolverIsRegistered() {
    let var_dir = VarDir::new("argument_resolver_is_registered");
    let kernel = booted_kernel(&var_dir);

    assert!(kernel.container().unwrap().has("console.argument_resolver"));
}

#[test]
fn testCommandLoaderIsRegistered() {
    let var_dir = VarDir::new("command_loader_is_registered");
    let kernel = booted_kernel(&var_dir);

    assert!(kernel.container().unwrap().has("console.command_loader"));
}

#[test]
fn testApplicationWiresServicesFromContainer() -> R {
    let var_dir = VarDir::new("application_wires_services");
    let kernel = booted_kernel(&var_dir);
    let mut app = application(&kernel);

    app.all(None)?;

    assert!(app.get_dispatcher().is_some());
    assert!(app.get_argument_resolver().is_some());
    Ok(())
}

#[test]
fn testCommandCanBeRun() -> R {
    let var_dir = VarDir::new("command_can_be_run");
    let kernel = booted_kernel(&var_dir);
    let app = application(&kernel);

    let mut tester = ApplicationTester::new(app);
    tester.run(php_array!["command" => "test:hello"], RunOptions::default())?;

    assert_eq!(0, tester.get_status_code()?);
    assert!(tester.get_display(false)?.contains("Hello!"));
    Ok(())
}

#[rstest]
#[case::method_command("test:users:create", false)]
#[case::alias_of_a_method_command("test:users:add", false)]
#[case::hidden_command("test:greet", false)]
#[case::alias_of_a_hidden_command("test:hi", false)]
#[case::manually_tagged_method_command("test:users:create", true)]
#[case::alias_of_a_manually_tagged_method_command("test:users:add", true)]
#[case::manually_tagged_hidden_command("test:greet", true)]
#[case::alias_of_a_manually_tagged_hidden_command("test:hi", true)]
#[case::manually_tagged_invokable_method_command("test:method-greet", true)]
#[case::alias_of_a_manually_tagged_invokable_method_command("test:method-hi", true)]
fn testServiceArgumentsAreResolved(#[case] command_name: &str, #[case] manual_tags: bool) -> R {
    let directory = format!("{}_{manual_tags}", command_name.replace(':', "_"));
    let var_dir = VarDir::new(&directory);
    let kernel = create_kernel(&var_dir, manual_tags);

    let mut tester = ApplicationTester::new(application(&kernel));
    tester.run(php_array!["command" => command_name], RunOptions::default())?;

    assert_eq!("Hello service!", tester.get_display(false)?);
    assert_eq!(0, tester.get_status_code()?);
    Ok(())
}
