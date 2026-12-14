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

use php_value::php_array;
use symfony_console::application::{Application, SharedCommand};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler, SUCCESS};
use symfony_console::exception::ConsoleError;
use symfony_console::input::input::Input;
use symfony_console::output::output::OutputInterface;
use symfony_console::tester::application_tester::{ApplicationTester, RunOptions};
use symfony_console_dependency_injection::application_container::SymfonyContainer;
use symfony_console_dependency_injection::{CONSOLE_BUNDLE, ConsoleBundle};
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry,
};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{
    AbstractKernel, BundleClasses, BundleInterface, KernelInterface, KernelSubclass,
    SERVICES_BUNDLE, ServicesBundle,
};
use symfony_dependency_injection::{Error, ErrorKind, InvalidBehavior};

type R = std::result::Result<(), ConsoleError>;

const COMMAND: &str = "Symfony\\Component\\Console\\Command\\Command";
const AS_COMMAND: &str = "Symfony\\Component\\Console\\Attribute\\AsCommand";
const TEST_COMMAND: &str = "Symfony\\Component\\Console\\Tests\\ConsoleBundleTestCommand";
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

fn registry() -> Arc<ClassRegistry> {
    static REGISTRY: OnceLock<Arc<ClassRegistry>> = OnceLock::new();
    REGISTRY
        .get_or_init(|| {
            let mut r = ClassRegistry::new();
            symfony_console_dependency_injection::register_classes(&mut r);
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
            .add_tag("console.command", php_value::PhpArray::new());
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
    let kernel = AbstractKernel::new(
        "test",
        true,
        TestConsoleKernel {
            dir: var_dir.path(),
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
