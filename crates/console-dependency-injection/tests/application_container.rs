//! `ApplicationTest`'s tests of an application with a container
//! (`new Application($name, $version, $container)`), in this crate because
//! they build a symfony-dependency-injection container. A compiled
//! `ContainerBuilder` is the Symfony container
//! ([`SymfonyContainer`]); PHPUnit's stub of a PSR-11 container is a
//! `psr_container::ContainerInterface` ([`PsrContainer`]). The fixture
//! classes are class metadata with constructors.
//!
//! Upstream: symfony/console Tests/ApplicationTest.php

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_console_dependency_injection::AddConsoleCommandPass;
use php2rs_rustfony_console_dependency_injection::application_container::SymfonyContainer;
use symfony_console::application::{
    Application, ApplicationContainer, PsrContainer, SharedCommand,
};
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::exception::ConsoleError;
use symfony_console::input::input::Input;
use symfony_console::output::output::OutputInterface;
use symfony_console::tester::application_tester::{ApplicationTester, RunOptions};
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::compiler::{Pass, PassType};

type R = Result<(), ConsoleError>;

const COMMAND: &str = "Symfony\\Component\\Console\\Command\\Command";
const FACTORY_COMMAND_LOADER: &str =
    "Symfony\\Component\\Console\\CommandLoader\\FactoryCommandLoader";
const EVENT_DISPATCHER: &str = "Symfony\\Component\\EventDispatcher\\EventDispatcher";
const LAZY_TEST_COMMAND: &str = "Symfony\\Component\\Console\\Tests\\LazyTestCommand";

/// `FooCommand` (Tests/Fixtures/FooCommand.php).
struct FooCommand;

impl CommandHandler for FooCommand {
    fn class(&self) -> &'static str {
        "FooCommand"
    }

    fn configure(&mut self, command: &mut Command) -> R {
        command.set_name("foo:bar")?;
        command.set_description("The foo:bar command");
        command.set_aliases(["afoobar"])?;
        Ok(())
    }
}

fn foo_command() -> SharedCommand {
    SharedCommand::new(Command::with_handler(FooCommand, None).unwrap())
}

/// `LazyTestCommand` (ApplicationTest.php).
struct LazyTestCommand;

impl CommandHandler for LazyTestCommand {
    fn class(&self) -> &'static str {
        LAZY_TEST_COMMAND
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        _input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64, ConsoleError> {
        output.writeln("lazy-command called")?;
        Ok(0)
    }
}

/// The classes the tests' containers create.
fn registry() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    php2rs_rustfony_console_dependency_injection::register_classes(&mut registry);
    symfony_event_dispatcher::dependency_injection::register_classes(&mut registry);
    symfony_dependency_injection::service_locator::register_classes(&mut registry);
    symfony_dependency_injection::closure::register_classes(&mut registry);
    registry.add_class(
        ClassMetadata::class("FooCommand")
            .with_parent(COMMAND)
            .with_constructor(|_| Ok(foo_command().to_value())),
    );
    registry.add_class(
        ClassMetadata::class(LAZY_TEST_COMMAND)
            .with_parent(COMMAND)
            .with_constructor(|_| {
                Ok(
                    SharedCommand::new(Command::with_handler(LazyTestCommand, None).unwrap())
                        .to_value(),
                )
            }),
    );
    Arc::new(registry)
}

fn container_builder() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(registry());
    container
}

/// `$container->compile()`, then the container as an application's.
fn compiled(mut container: ContainerBuilder) -> Arc<Mutex<ContainerBuilder>> {
    container.compile(false).unwrap();
    let shared = Arc::new(Mutex::new(container));
    // The container's closures (lazy commands) resolve through it.
    shared.lock().unwrap().set_shared(Arc::downgrade(&shared));
    shared
}

#[test]
fn testGetLongVersionWithContainer() {
    let mut container = container_builder();
    container
        .set_parameter("kernel.environment", "prod")
        .unwrap();
    container.set_parameter("kernel.debug", false).unwrap();
    let container = compiled(container);

    let application = SymfonyContainer::application("foo", "bar", container);
    assert!(application.get_long_version().contains("env:"));
    assert!(application.get_long_version().contains("prod"));
}

#[test]
fn testRunLazyCommandService() -> R {
    let mut container = container_builder();
    container
        .add_compiler_pass(
            Pass::new(AddConsoleCommandPass::new()),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();
    container
        .register("lazy-command", Some(LAZY_TEST_COMMAND))
        .unwrap()
        .add_tag("console.command", php_array!["command" => "lazy:command"])
        .add_tag("console.command", php_array!["command" => "lazy:alias"])
        .add_tag("console.command", php_array!["command" => "lazy:alias2"]);
    let container = compiled(container);

    let mut application = Application::default();
    // `$container` stays alive while the application runs: the command
    // loader's closures resolve through it.
    let container = SymfonyContainer(container);
    let loader = container.get("console.command_loader")?;
    application.set_command_loader(
        php2rs_rustfony_console_dependency_injection::command_loader::command_loader_of(&loader)
            .expect("a command loader"),
    );
    application.set_auto_exit(false);

    let mut tester = ApplicationTester::new(application);

    for name in ["lazy:command", "lazy:alias", "lazy:alias2"] {
        let _exit_code = tester.run(php_array!["command" => name], RunOptions::default())?;
        assert_eq!("lazy-command called\n", tester.get_display(true)?);
    }

    let command = tester.application().get("lazy:command")?;
    assert_eq!(
        vec!["lazy:alias".to_owned(), "lazy:alias2".to_owned()],
        command.lock().get_aliases().to_vec()
    );
    Ok(())
}

#[test]
fn testContainerWiresCommandLoader() -> R {
    let mut container = container_builder();
    container
        .register("console.command_loader", Some(FACTORY_COMMAND_LOADER))
        .unwrap()
        .set_public(true)
        .set_arguments(php_array![0 => Value::Array(php_array![
            "test:cmd" => Closure::object(|_| {
                Ok(SharedCommand::new(Command::new(Some("test:cmd"), None).unwrap()).to_value())
            }),
        ])]);
    let container = compiled(container);

    let mut application = SymfonyContainer::application("foo", "bar", container);
    assert!(application.has("test:cmd")?);
    Ok(())
}

#[test]
fn testContainerWiresEagerCommands() -> R {
    let mut container = container_builder();
    container
        .register("my.command", Some("FooCommand"))
        .unwrap()
        .set_public(true);
    container
        .set_parameter("console.command.ids", php_array![0 => "my.command"])
        .unwrap();
    let container = compiled(container);

    let mut application = SymfonyContainer::application("foo", "bar", container);
    assert!(application.has("foo:bar")?);
    Ok(())
}

#[test]
fn testContainerWiresEventDispatcher() -> R {
    let mut container = container_builder();
    container
        .register("event_dispatcher", Some(EVENT_DISPATCHER))
        .unwrap()
        .set_public(true);
    let container = compiled(container);

    let mut application = SymfonyContainer::application("foo", "bar", container);
    application.all(None)?; // triggers init

    assert!(application.get_dispatcher().is_some());
    Ok(())
}

/// PHPUnit's stub of a PSR-11 container: `has()` and `get()` answer
/// from `services`.
struct PsrStub {
    services: Vec<(&'static str, Value)>,
}

impl psr_container::ContainerInterface for PsrStub {
    fn get(&self, id: &[u8]) -> Result<Value, psr_container::Throwable> {
        Ok(self
            .services
            .iter()
            .find(|(name, _)| name.as_bytes() == id)
            .map(|(_, value)| value.clone())
            .expect("a stubbed service"))
    }

    fn has(&self, id: &[u8]) -> bool {
        self.services.iter().any(|(name, _)| name.as_bytes() == id)
    }
}

#[test]
fn testPsrContainerSkipsLazyCommands() -> R {
    let foo_command = foo_command();

    let container = PsrStub {
        services: vec![
            (
                "console.command.ids",
                Value::Array(php_array![0 => "my.command"]),
            ),
            (
                "console.lazy_command.ids",
                Value::Array(php_array!["my.command" => true]),
            ),
            ("my.command", foo_command.to_value()),
        ],
    };

    let mut application =
        Application::with_container("foo", "bar", Arc::new(PsrContainer(Arc::new(container))));
    assert!(!application.has("foo:bar")?);
    Ok(())
}

#[test]
fn testPsrContainerWiresEagerCommands() -> R {
    let foo_command = foo_command();

    let container = PsrStub {
        services: vec![
            (
                "console.command.ids",
                Value::Array(php_array![0 => "my.command"]),
            ),
            ("my.command", foo_command.to_value()),
        ],
    };

    let mut application =
        Application::with_container("foo", "bar", Arc::new(PsrContainer(Arc::new(container))));
    assert!(application.has("foo:bar")?);
    Ok(())
}
