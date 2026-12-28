//! Port of Symfony\Bundle\FrameworkBundle\Command\ContainerLintCommand.php:
//! `lint:container`, which compiles the container again with
//! `CheckTypeDeclarationsPass` to make sure that the injected values match
//! the type declarations of the services' classes.
//!
//! A Rust `ContainerBuilder` has no serialized form, so the `.ser` file
//! that `ContainerBuilderDebugDumpPass` writes next to the XML dump does
//! not exist. When upstream reads it (a debug kernel whose dump is
//! fresh), the command builds the container again and runs on it the
//! passes that run before the dump pass (the merge pass, the
//! before-optimization, optimization and before-removing passes). Then,
//! as the dump pass does, it makes a new `ContainerBuilder` of the
//! parameter bag, the definitions and the aliases, and gives it what the
//! pass serializes (its env placeholders as `%env(NAME)%`, its parameters
//! escaped in a new `EnvPlaceholderParameterBag`). That builder is not
//! compiled and has the default passes, as the unserialized one.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Command/ContainerLintCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, clock};
use symfony_console::application::{ApplicationHandle, SharedCommand};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_option::{InputOption, Shortcut, VALUE_NONE};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::{
    CheckAliasValidityPass, CheckTypeDeclarationsPass, Compiler, Pass, PassType,
    ResolveFactoryClassPass, ResolveParameterPlaceHoldersPass, ResolveTaggedIteratorArgumentPass,
};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::exception::ErrorKind;
use symfony_dependency_injection::loader::{SharedContainer, lock, shared};
use symfony_http_kernel::kernel::KernelInterface;

use super::build_debug_container_trait::{as_serialized_dump, is_dump_fresh};
use super::{application_kernel, argument, constructor_error, di_error, text};

/// `ContainerLintCommand::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\ContainerLintCommand";

/// `Kernel::class`.
const KERNEL_CLASS: &str = "Symfony\\Component\\HttpKernel\\Kernel";

/// `final class ContainerLintCommand extends Command`.
#[derive(Default)]
pub struct ContainerLintCommand {
    container: Option<SharedContainer>,
    application: Option<ApplicationHandle>,
}

impl std::fmt::Debug for ContainerLintCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ContainerLintCommand")
            .field("built", &self.container.is_some())
            .finish_non_exhaustive()
    }
}

/// How `getContainerBuilder()` failed: its `RuntimeException`, which
/// `execute()` shows, or another error.
enum BuildError {
    Runtime(String),
    Other(ConsoleError),
}

impl From<ConsoleError> for BuildError {
    fn from(error: ConsoleError) -> Self {
        Self::Other(error)
    }
}

impl ContainerLintCommand {
    /// `new ContainerLintCommand($name)`.
    pub fn command(name: Option<&str>) -> Result<Command> {
        Command::with_handler(Self::default(), name)
    }

    /// `$this->getApplication()->getKernel()`.
    fn kernel(&self) -> Result<Arc<dyn KernelInterface>> {
        application_kernel(self.application.as_ref())
    }

    /// `getContainerBuilder($resolveEnvVars)`.
    fn get_container_builder(
        &mut self,
        resolve_env_vars: bool,
    ) -> std::result::Result<SharedContainer, BuildError> {
        if let Some(container) = &self.container {
            return Ok(container.clone());
        }

        let kernel = self.kernel()?;
        let dumped = is_dump_fresh(kernel.as_ref())?;

        let Some(mut container) = build_container(kernel.as_ref())? else {
            return Err(BuildError::Runtime(format!(
                "This command does not support the application kernel: \"{}\" does not extend \"{KERNEL_CLASS}\".",
                kernel_type(kernel.as_ref())
            )));
        };

        if dumped {
            let dump = unserialized_dump(&mut lock(&container)).map_err(|e| di_error(&e))?;
            container = shared(dump);
        }
        {
            let mut builder = lock(&container);
            if dumped {
                // the XML dump doesn't keep the services matched by tagged iterators,
                // resolving them again keeps the removing passes from dropping them
                let config = builder.get_compiler_pass_config();
                if resolve_env_vars {
                    config.set_optimization_passes(vec![
                        Pass::new(ResolveParameterPlaceHoldersPass::default()),
                        Pass::new(ResolveFactoryClassPass::new()),
                        Pass::new(ResolveTaggedIteratorArgumentPass::new()),
                    ]);
                } else {
                    config.set_optimization_passes(vec![
                        Pass::new(ResolveFactoryClassPass::new()),
                        Pass::new(ResolveTaggedIteratorArgumentPass::new()),
                    ]);
                }
                config.set_before_optimization_passes(Vec::new());
                config.set_before_removing_passes(Vec::new());

                if !resolve_env_vars {
                    builder.get_parameter_bag_mut().set_resolved(true);
                }
            }

            builder
                .set_parameter("container.build_hash", "lint_container")
                .map_err(|e| di_error(&e))?;
            builder
                .set_parameter("container.build_id", "lint_container")
                .map_err(|e| di_error(&e))?;
            builder
                .set_parameter("container.runtime_mode", "web=0")
                .map_err(|e| di_error(&e))?;

            builder
                .add_compiler_pass(
                    Pass::new(CheckAliasValidityPass),
                    PassType::BeforeRemoving,
                    -100,
                )
                .map_err(|e| di_error(&e))?;
            builder
                .add_compiler_pass(
                    Pass::new(CheckTypeDeclarationsPass::new(true, Vec::new())),
                    PassType::AfterRemoving,
                    -100,
                )
                .map_err(|e| di_error(&e))?;
        }

        self.container = Some(container.clone());
        Ok(container)
    }
}

/// `$this->initializeBundles(); return $this->buildContainer();` through a
/// closure bound to the kernel: `None` for a kernel that does not extend
/// `Kernel`.
fn build_container(kernel: &dyn KernelInterface) -> Result<Option<SharedContainer>> {
    let Some(initialized) = kernel.initialize_bundles() else {
        return Ok(None);
    };
    initialized.map_err(|e| di_error(&e))?;
    kernel
        .build_container()
        .transpose()
        .map_err(|e| di_error(&e))
}

/// `get_debug_type($kernel)`: the class of the container's `kernel`
/// service, the kernel itself.
fn kernel_type(kernel: &dyn KernelInterface) -> String {
    kernel
        .get_container()
        .ok()
        .and_then(|container| {
            container
                .get("kernel", InvalidBehavior::Null)
                .ok()
                .flatten()
        })
        .map_or_else(
            || "Symfony\\Component\\HttpKernel\\KernelInterface".to_owned(),
            |kernel| kernel.debug_type(),
        )
}

/// The builder `unserialize()` gives (see the module documentation):
/// the passes up to the before-removing ones run on the kernel's
/// builder, then the dump pass's `new ContainerBuilder($bag)` with its
/// definitions and aliases, given what the pass serializes.
fn unserialized_dump(
    container: &mut ContainerBuilder,
) -> symfony_dependency_injection::Result<ContainerBuilder> {
    let config = container.get_compiler_pass_config();
    let mut passes = vec![config.get_merge_pass()];
    passes.extend(config.get_before_optimization_passes());
    passes.extend(config.get_optimization_passes());
    passes.extend(config.get_before_removing_passes());
    let result = Compiler::run(&passes, container);
    container
        .get_compiler()
        .get_service_reference_graph_mut()
        .clear();
    result?;

    let mut dump = ContainerBuilder::with_parameter_bag(container.get_parameter_bag().clone());
    dump.set_class_registry(container.class_registry());
    dump.set_env_var_resolver(container.env_var_resolver());
    dump.set_definitions(
        container
            .get_definitions()
            .iter()
            .map(|(id, definition)| (id.to_string(), definition.clone())),
    )?;
    dump.set_aliases(
        container
            .get_aliases()
            .iter()
            .map(|(id, alias)| (id.to_string(), alias.clone())),
    )?;
    as_serialized_dump(&mut dump)?;
    Ok(dump)
}

impl CommandHandler for ContainerLintCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "lint:container",
            Some("Ensure that arguments injected into services match type declarations"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn set_application(&mut self, application: Option<&ApplicationHandle>) {
        self.application = application.cloned();
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.set_help(
            "This command parses service definitions and ensures that injected values match the type declarations of each services' class.",
        );
        command.set_definition_items(vec![
            InputOption::new(
                "resolve-env-vars",
                Shortcut::None,
                Some(VALUE_NONE),
                "Resolve environment variables and fail if one is missing.",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
        ])?;
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let resolve_env_vars = input.get_option("resolve-env-vars")?.is_truthy();

        let container = match self.get_container_builder(resolve_env_vars) {
            Ok(container) => container,
            Err(BuildError::Runtime(message)) => {
                let mut error_io = SymfonyStyle::new(input, output)?.get_error_style()?;
                error_io.error(&[&message])?;

                return Ok(2);
            }
            Err(BuildError::Other(error)) => return Err(error),
        };

        let compiled = {
            let mut container = lock(&container);
            container
                .set_parameter("container.build_time", clock::time())
                .map_err(|e| di_error(&e))?;
            container.compile(resolve_env_vars)
        };
        if let Err(e) = compiled {
            if e.is(&ErrorKind::InvalidArgument) {
                let mut error_io = SymfonyStyle::new(input, output)?.get_error_style()?;
                error_io.error(&[&e.message()])?;

                return Ok(1);
            }
            return Err(di_error(&e));
        }

        let mut io = SymfonyStyle::new(input, output)?;
        io.success(&[
            "The container was linted successfully: all services are injected with values that are compatible with their type declarations.",
        ])?;

        Ok(0)
    }
}

/// The constructor of `ContainerLintCommand` for a container's class
/// registry: `new ContainerLintCommand($name)`, the command as a PHP
/// object. The metadata the registry already has (recorded from PHP) is
/// kept.
pub fn register_classes(registry: &mut ClassRegistry) {
    let class = registry
        .class(CLASS)
        .map_or_else(|| ClassMetadata::class(CLASS), |c| (*c).clone())
        .with_constructor(|arguments: &PhpArray| {
            let name = argument(arguments, 0, "name")
                .filter(|name| !name.is_null())
                .map(|name| text(&name));
            let command = ContainerLintCommand::command(name.as_deref())
                .map_err(|e| constructor_error(&e))?;
            Ok(SharedCommand::new(command).to_value())
        });
    registry.add_implementation(class);
}
