//! Port of Symfony\Bundle\FrameworkBundle\Console\Application.php: the
//! console application of a kernel. It boots the kernel, takes its
//! command loader and its eager commands, and dispatches the console
//! events through the kernel's `event_dispatcher` service.
//!
//! The subclass is an `ApplicationSubclass` set on the base application,
//! so the base application's own calls (`doRun()`, `find()`, `all()`
//! from the `list` command, `getLongVersion()`) go through it, as PHP's
//! late binding does. An [`Application`] gives the base application
//! (`Deref`, [`Application::into_base`]), which an `ApplicationTester`
//! runs.
//!
//! The version is `Kernel::MAJOR_VERSION.'.'.Kernel::MINOR_VERSION`:
//! there is no Composer, so no `InstalledVersions`. A bundle's deprecated
//! `registerCommands()` override is the bundle's `register_commands()`
//! hook; the deprecation is triggered once the override returned (PHP
//! triggers it just before the call). The console argument resolver is
//! the container's `console.argument_resolver` when it has one. With
//! `--profile`, a debug kernel with the profiler runs the command in a
//! `TraceableCommand` whose `CliRequest` is on the `.virtual_request_stack`
//! (`$_SERVER` is the process's environment, `argv` and `argc`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Console/Application.php

use std::ops::{Deref, DerefMut};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_console::application::{
    Application as BaseApplication, ApplicationSubclass, SharedCommand,
};
use symfony_console::command::traceable_command::TraceableCommand;
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_option::{self, InputOption, Shortcut};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_console_dependency_injection::command_loader::command_loader_of;
use symfony_console_dependency_injection::services::ArgumentResolverObject;
use symfony_dependency_injection::container_interface::{ContainerInterface, InvalidBehavior};
use symfony_deprecation_contracts::trigger_deprecation;
use symfony_event_dispatcher::dependency_injection::dispatcher_of;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_kernel::console::CliRequest;
use symfony_http_kernel::debug::services::StopwatchObject;
use symfony_http_kernel::exception::to_thrown;
use symfony_http_kernel::kernel::{KernelInterface, MAJOR_VERSION, MINOR_VERSION};

/// `Symfony\Bundle\FrameworkBundle\Console\Application`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Console\\Application";

/// `Symfony\Component\HttpKernel\Bundle\Bundle`.
const BUNDLE: &str = "Symfony\\Component\\HttpKernel\\Bundle\\Bundle";

const SET_DISPATCHER: &str = "Symfony\\Component\\Console\\Application::setDispatcher(): Argument #1 ($dispatcher) must be of type ?Symfony\\Contracts\\EventDispatcher\\EventDispatcherInterface";
const SET_ARGUMENT_RESOLVER: &str = "Symfony\\Component\\Console\\Application::setArgumentResolver(): Argument #1 ($argumentResolver) must be of type Symfony\\Component\\Console\\ArgumentResolver\\ArgumentResolverInterface";
const SET_COMMAND_LOADER: &str = "Symfony\\Component\\Console\\Application::setCommandLoader(): Argument #1 ($commandLoader) must be of type Symfony\\Component\\Console\\CommandLoader\\CommandLoaderInterface";
const ADD_COMMAND: &str = "Symfony\\Component\\Console\\Application::addCommand(): Argument #1 ($command) must be of type Symfony\\Component\\Console\\Command\\Command|callable";

/// A dependency-injection exception as the console's (class, message,
/// code and previous exceptions).
pub(crate) fn console_error(error: &symfony_dependency_injection::Error) -> ConsoleError {
    ConsoleError::thrown_at(
        &error.class(),
        &error.message(),
        error.code(),
        error.previous().map(console_error),
        None,
    )
}

fn type_error(message: &str, value: &Value) -> ConsoleError {
    ConsoleError::Thrown(Thrown::new(
        "TypeError",
        format!("{message}, {} given", value.value_name()),
        0,
    ))
}

/// `Application`: the base application with this class's overrides.
pub struct Application {
    base: BaseApplication,
    subclass: Arc<FrameworkApplication>,
}

/// `$application->getKernel()` for an application that is this class's
/// instance; `None` for another application.
pub fn kernel_of(application: &BaseApplication) -> Option<Arc<dyn KernelInterface>> {
    let subclass = application.subclass()?;
    subclass
        .as_any()
        .downcast_ref::<FrameworkApplication>()
        .map(|framework| Arc::clone(&framework.kernel))
}

/// The overrides and the state of the subclass.
struct FrameworkApplication {
    kernel: Arc<dyn KernelInterface>,
    commands_registered: AtomicBool,
}

impl Application {
    /// `new Application($kernel)`.
    ///
    /// # Errors
    ///
    /// None in practice: the options it adds are valid.
    pub fn new(kernel: Arc<dyn KernelInterface>) -> Result<Self> {
        let version = format!("{MAJOR_VERSION}.{MINOR_VERSION}");
        let mut base = BaseApplication::new("Symfony", &version);

        let environment = kernel.get_environment();
        base.with_definition(|input_definition| {
            input_definition.add_option(InputOption::new(
                "--env",
                Shortcut::One("-e"),
                Some(input_option::VALUE_REQUIRED),
                "The Environment name.",
                Value::from(environment.as_str()),
                SuggestedValues::None,
            )?)?;
            input_definition.add_option(InputOption::new(
                "--no-debug",
                Shortcut::None,
                Some(input_option::VALUE_NONE),
                "Switch off debug mode.",
                Value::Null,
                SuggestedValues::None,
            )?)?;
            input_definition.add_option(InputOption::new(
                "--profile",
                Shortcut::None,
                Some(input_option::VALUE_NONE),
                "Enables profiling (requires debug).",
                Value::Null,
                SuggestedValues::None,
            )?)
        })?;

        let subclass = Arc::new(FrameworkApplication {
            kernel,
            commands_registered: AtomicBool::new(false),
        });
        base.set_subclass(Arc::clone(&subclass) as Arc<dyn ApplicationSubclass>);
        Ok(Self { base, subclass })
    }

    /// `getKernel()`: the kernel associated with this console.
    pub fn get_kernel(&self) -> Arc<dyn KernelInterface> {
        Arc::clone(&self.subclass.kernel)
    }

    /// `getContainer()`: boots the kernel and gives its container.
    ///
    /// # Errors
    ///
    /// What booting the kernel throws.
    pub fn get_container(&self) -> Result<Arc<dyn ContainerInterface>> {
        let kernel = &self.subclass.kernel;
        kernel.boot().map_err(|e| console_error(&e))?;
        kernel.get_container().map_err(|e| console_error(&e))
    }

    /// `reset()`: resets the services through `services_resetter`.
    ///
    /// # Errors
    ///
    /// What the container or the resetter throws.
    pub fn reset(&mut self) -> Result<()> {
        let container = self
            .subclass
            .kernel
            .get_container()
            .map_err(|e| console_error(&e))?;
        if container.has("services_resetter") {
            let resetter = container
                .get("services_resetter", InvalidBehavior::Exception)
                .map_err(|e| console_error(&e))?
                .unwrap_or(Value::Null);
            symfony_dependency_injection::service_object::call_method(&resetter, "reset", &[])
                .map_err(|e| console_error(&e))?;
        }
        Ok(())
    }

    /// The base application, which a tester runs.
    pub fn into_base(self) -> BaseApplication {
        self.base
    }
}

impl From<Application> for BaseApplication {
    fn from(application: Application) -> Self {
        application.into_base()
    }
}

impl Deref for Application {
    type Target = BaseApplication;

    fn deref(&self) -> &BaseApplication {
        &self.base
    }
}

impl DerefMut for Application {
    fn deref_mut(&mut self) -> &mut BaseApplication {
        &mut self.base
    }
}

impl FrameworkApplication {
    fn container(&self) -> Result<Arc<dyn ContainerInterface>> {
        self.kernel.get_container().map_err(|e| console_error(&e))
    }

    /// `registerCommands()`.
    fn register_commands(&self, application: &mut BaseApplication) -> Result<()> {
        if self.commands_registered.swap(true, Ordering::SeqCst) {
            return Ok(());
        }

        self.kernel.boot().map_err(|e| console_error(&e))?;

        let container = self.container()?;

        let command_bundles: Vec<_> = if container.has_parameter("console.command.bundles") {
            let names = parameter(&*container, "console.command.bundles")?;
            names
                .as_array()
                .into_iter()
                .flat_map(php2rs_compatibility_tools::value::PhpArray::values)
                .map(|name| {
                    let name = name.to_php_string().unwrap_or_default();
                    self.kernel
                        .get_bundle(&name.to_string_lossy())
                        .map_err(|e| console_error(&e))
                })
                .collect::<Result<_>>()?
        } else {
            let bundles = self.kernel.get_bundles();
            bundles.into_iter().map(|(_, bundle)| bundle).collect()
        };

        // A `Bundle` whose class overrides `registerCommands()` answers the
        // hook.
        for bundle in command_bundles {
            let Some(result) = bundle.register_commands(application) else {
                continue;
            };
            trigger_deprecation(
                b"symfony/framework-bundle",
                b"8.1",
                format!(
                    "Overriding the \"{BUNDLE}::registerCommands()\" method in \"{}\" is deprecated, use the \"#[AsCommand]\" attribute or the \"console.command\" service tag instead.",
                    bundle.class()
                )
                .as_bytes(),
            );
            if let Err(e) = result {
                return Err(ConsoleError::thrown_at(
                    "RuntimeException",
                    &format!(
                        "\"{}::registerCommands()\" failed: register your commands as services tagged \"console.command\" (or with the #[AsCommand] attribute) instead of overriding this method.",
                        bundle.class()
                    ),
                    0,
                    Some(ConsoleError::Thrown(e)),
                    None,
                ));
            }
        }

        if container.has("console.command_loader") {
            let loader = get(&*container, "console.command_loader")?;
            let Some(command_loader) = command_loader_of(&loader) else {
                return Err(type_error(SET_COMMAND_LOADER, &loader));
            };
            application.set_command_loader(command_loader);
        }

        if container.has_parameter("console.command.ids") {
            let lazy_command_ids = if container.has_parameter("console.lazy_command.ids") {
                parameter(&*container, "console.lazy_command.ids")?
            } else {
                Value::Array(php2rs_compatibility_tools::value::PhpArray::new())
            };
            let command_ids = parameter(&*container, "console.command.ids")?;
            let ids: Vec<Value> = command_ids
                .as_array()
                .map_or_else(Vec::new, |ids| ids.values().cloned().collect());
            for id in ids {
                let id = id
                    .to_php_string()
                    .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
                let is_lazy = lazy_command_ids.as_array().is_some_and(|lazy| {
                    lazy.get(&php2rs_compatibility_tools::value::array::Key::from(
                        id.as_str(),
                    ))
                    .is_some()
                });
                if !is_lazy {
                    let added = get(&*container, &id).and_then(|command| {
                        let Some(command) = SharedCommand::from_value(&command) else {
                            return Err(type_error(ADD_COMMAND, &command));
                        };
                        application.add_command(command)
                    });
                    if let Err(e) = added {
                        return Err(ConsoleError::thrown_at(
                            "RuntimeException",
                            &format!(
                                "Eagerly loading command \"{id}\" failed: declare its name at compile time with the #[AsCommand] attribute (or the \"command\" attribute of the \"console.command\" tag) so it can be loaded lazily."
                            ),
                            0,
                            Some(e),
                            None,
                        ));
                    }
                }
            }
        }
        Ok(())
    }

    /// The `--profile` warning, on the error output when there is one.
    fn profile_warning(
        input: &Input,
        output: &mut dyn OutputInterface,
        message: &str,
    ) -> Result<()> {
        match output.get_error_output() {
            Some(error_output) => SymfonyStyle::new(input, error_output)?.warning(&[message]),
            None => SymfonyStyle::new(input, output)?.warning(&[message]),
        }
    }
}

/// `$container->get($id)`.
fn get(container: &dyn ContainerInterface, id: &str) -> Result<Value> {
    Ok(container
        .get(id, InvalidBehavior::Exception)
        .map_err(|e| console_error(&e))?
        .unwrap_or(Value::Null))
}

/// `$container->getParameter($name)`.
fn parameter(container: &dyn ContainerInterface, name: &str) -> Result<Value> {
    container.get_parameter(name).map_err(|e| console_error(&e))
}

impl FrameworkApplication {
    /// The profiled run of `doRunCommand()`: the command in a
    /// `TraceableCommand`, run while its `CliRequest` is on the
    /// `.virtual_request_stack`.
    fn run_profiled(
        application: &mut BaseApplication,
        container: &dyn ContainerInterface,
        command: &SharedCommand,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let stopwatch_value = get(container, "debug.stopwatch")?;
        let Some(stopwatch) = StopwatchObject::of(&stopwatch_value) else {
            return Err(ConsoleError::Thrown(Thrown::new(
                "TypeError",
                format!(
                    "Symfony\\Component\\Console\\Command\\TraceableCommand::__construct(): Argument #2 ($stopwatch) must be of type Symfony\\Component\\Stopwatch\\Stopwatch, {} given",
                    stopwatch_value.debug_type()
                ),
                0,
            )));
        };
        let command = TraceableCommand::new(command, stopwatch)?;

        let stack_value = get(container, ".virtual_request_stack")?;
        let request_stack = RequestStackObject::stack(&stack_value);
        let request = CliRequest::new(command.clone(), server())
            .map_err(|e| ConsoleError::Thrown(to_thrown(&e)))?;
        if let Some(stack) = &request_stack {
            stack.push(request.request().clone());
        }

        let result = application.parent_do_run_command(command.shared(), input, output);

        if let Some(stack) = &request_stack {
            stack.pop();
        }
        request.forget();

        result
    }
}

/// `$_SERVER` of the process: its environment, `argv` and `argc`.
fn server() -> PhpArray {
    let mut server = PhpArray::new();
    for (name, value) in std::env::vars_os() {
        server.insert(
            Key::from(name.to_string_lossy().as_ref()),
            Value::from(value.to_string_lossy().as_ref()),
        );
    }
    let argv: Vec<Value> = std::env::args_os()
        .map(|arg| Value::from(arg.to_string_lossy().as_ref()))
        .collect();
    let count = i64::try_from(argv.len()).unwrap_or(i64::MAX);
    server.insert("argv", Value::Array(PhpArray::list(argv)));
    server.insert("argc", Value::Int(count));
    server
}

impl ApplicationSubclass for FrameworkApplication {
    fn do_run(
        &self,
        application: &mut BaseApplication,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        self.register_commands(application)?;

        let container = self.container()?;
        let dispatcher = get(&*container, "event_dispatcher")?;
        let Some(event_dispatcher) = dispatcher_of(&dispatcher) else {
            return Err(type_error(SET_DISPATCHER, &dispatcher));
        };
        application.set_dispatcher(event_dispatcher);

        if container.has("console.argument_resolver") {
            let resolver = get(&*container, "console.argument_resolver")?;
            let Some(argument_resolver) = ArgumentResolverObject::of(&resolver) else {
                return Err(type_error(SET_ARGUMENT_RESOLVER, &resolver));
            };
            application.set_argument_resolver(argument_resolver);
        }

        application.parent_do_run(input, output)
    }

    fn do_run_command(
        &self,
        application: &mut BaseApplication,
        command: &SharedCommand,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        if input.has_parameter_option(&["--profile"], false) {
            let container = self.container()?;

            if !self.kernel.is_debug() {
                Self::profile_warning(
                    input,
                    output,
                    "Debug mode should be enabled when the \"--profile\" option is used.",
                )?;
            } else if !container.has("debug.stopwatch") {
                Self::profile_warning(
                    input,
                    output,
                    "The \"--profile\" option needs the Stopwatch component. Try running \"composer require symfony/stopwatch\".",
                )?;
            } else if !container.has(".virtual_request_stack") {
                Self::profile_warning(
                    input,
                    output,
                    "The \"--profile\" option needs the profiler integration. Try enabling the \"framework.profiler\" option.",
                )?;
            } else {
                return Self::run_profiled(application, &*container, command, input, output);
            }
        }

        application.parent_do_run_command(command, input, output)
    }

    fn find(&self, application: &mut BaseApplication, name: &str) -> Result<SharedCommand> {
        self.register_commands(application)?;

        application.parent_find(name)
    }

    fn get(&self, application: &mut BaseApplication, name: &str) -> Result<SharedCommand> {
        self.register_commands(application)?;

        application.parent_get(name)
    }

    fn all(
        &self,
        application: &mut BaseApplication,
        namespace: Option<&str>,
    ) -> Result<Vec<(String, SharedCommand)>> {
        self.register_commands(application)?;

        application.parent_all(namespace)
    }

    fn get_long_version(&self, application: &BaseApplication) -> String {
        format!(
            "{} (env: <comment>{}</>, debug: <comment>{}</>)",
            application.parent_get_long_version(),
            self.kernel.get_environment(),
            if self.kernel.is_debug() {
                "true"
            } else {
                "false"
            },
        )
    }

    fn add_command(
        &self,
        application: &mut BaseApplication,
        command: SharedCommand,
    ) -> Result<Option<SharedCommand>> {
        self.register_commands(application)?;

        application.parent_add_command(command)
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn kernel(&self) -> Option<Box<dyn std::any::Any + Send>> {
        Some(Box::new(Arc::clone(&self.kernel)))
    }
}
