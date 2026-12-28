//! Port of Symfony\Bundle\FrameworkBundle\Command\CacheWarmupCommand.php:
//! `cache:warmup`, which warms up the cache with the kernel's
//! `cache_warmer` (a `CacheWarmerAggregate`).
//!
//! Not ported: `Preloader::append()` of the files to preload, as the
//! container is not dumped here, so the `.preload.php` file it appends
//! to never exists (upstream skips it then too).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Command/CacheWarmupCommand.php

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::value::{Object, Thrown};
use php2rs_compatibility_tools::value::{PhpArray, Value};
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
use symfony_dependency_injection::{Error, ErrorKind};
use symfony_http_kernel::cache_warmer::{CACHE_WARMER_AGGREGATE, CacheWarmerAggregate};

use crate::console::application::{console_error, kernel_of};

/// `CacheWarmupCommand::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\CacheWarmupCommand";

/// `class CacheWarmupCommand extends Command`.
pub struct CacheWarmupCommand {
    /// The `CacheWarmerAggregate`.
    cache_warmer: Object,
    application: Option<ApplicationHandle>,
}

impl CacheWarmupCommand {
    /// `new CacheWarmupCommand($cacheWarmer)`: `cache_warmer` must hold a
    /// `CacheWarmerAggregate`.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` for another value.
    pub fn command(cache_warmer: &Value) -> Result<Command> {
        let cache_warmer = match cache_warmer {
            Value::Object(o) if o.downcast_ref::<CacheWarmerAggregate>().is_some() => o.clone(),
            other => {
                return Err(ConsoleError::Thrown(Thrown::new(
                    "TypeError",
                    format!(
                        "{CLASS}::__construct(): Argument #1 ($cacheWarmer) must be of type {CACHE_WARMER_AGGREGATE}, {} given",
                        other.value_name()
                    ),
                    0,
                )));
            }
        };
        Command::with_handler(
            Self {
                cache_warmer,
                application: None,
            },
            None,
        )
    }

    fn aggregate(&self) -> Option<&CacheWarmerAggregate> {
        self.cache_warmer.downcast_ref::<CacheWarmerAggregate>()
    }
}

/// `var_export($bool, true)`.
const fn var_export(value: bool) -> &'static str {
    if value { "true" } else { "false" }
}

fn thrown(thrown: Thrown) -> ConsoleError {
    ConsoleError::Thrown(thrown)
}

impl CommandHandler for CacheWarmupCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "cache:warmup",
            Some("Warm up an empty cache"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.set_definition_items(vec![
            InputOption::new(
                "no-optional-warmers",
                Shortcut::None,
                Some(VALUE_NONE),
                "Skip optional cache warmers (faster)",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
        ])?;
        command.set_help(concat!(
            "The <info>%command.name%</info> command warms up the cache.\n",
            "\n",
            "Before running this command, the cache must be empty.\n",
        ));
        Ok(())
    }

    fn set_application(&mut self, application: Option<&ApplicationHandle>) {
        self.application = application.cloned();
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let no_optional_warmers = input.get_option("no-optional-warmers")?.is_truthy();
        let mut io = SymfonyStyle::new(input, output)?;

        let application = self
            .application
            .as_ref()
            .map(ApplicationHandle::application);
        let Some(kernel) = application.as_ref().and_then(kernel_of) else {
            return Err(thrown(Thrown::new(
                "Error",
                "Call to undefined method Symfony\\Component\\Console\\Application::getKernel()",
                0,
            )));
        };
        let environment = kernel.get_environment();
        let debug = var_export(kernel.is_debug());
        io.comment(&[&format!(
            "Warming up the cache for the <info>{environment}</info> environment with debug <info>{debug}</info>"
        )])?;

        let Some(cache_warmer) = self.aggregate() else {
            return Err(thrown(Thrown::new(
                "TypeError",
                format!("the cache warmer must be a {CACHE_WARMER_AGGREGATE}"),
                0,
            )));
        };
        if !no_optional_warmers {
            cache_warmer.enable_optional_warmers();
        }
        let container = kernel.get_container().map_err(|e| console_error(&e))?;
        let parameter = |name: &str| {
            container
                .get_parameter(name)
                .map(|v| v.to_php_string().map(|s| s.to_string_lossy().into_owned()))
                .map_err(|e| console_error(&e))
        };
        let cache_dir = parameter("kernel.cache_dir")?.unwrap_or_default();

        if let Some(preload) = kernel.warm_up(&cache_dir, None) {
            preload.map_err(|e| console_error(&e))?;
        }

        let build_dir = parameter("kernel.build_dir")?;

        cache_warmer
            .warm_up(&cache_dir, build_dir.as_deref(), None)
            .map_err(thrown)?;

        io.success(&[&format!(
            "Cache for the \"{environment}\" environment (debug={debug}) was successfully warmed."
        )])?;

        Ok(0)
    }
}

/// The constructor of `CacheWarmupCommand` for a container's class
/// registry: `new CacheWarmupCommand($cacheWarmer)`, the command as a PHP
/// object. The metadata the registry already has (recorded from PHP) is
/// kept.
pub fn register_classes(registry: &mut ClassRegistry) {
    let class = registry
        .class(CLASS)
        .map_or_else(|| ClassMetadata::class(CLASS), |c| (*c).clone())
        .with_constructor(|arguments: &PhpArray| {
            let cache_warmer = arguments
                .get(&Key::Int(0))
                .or_else(|| arguments.get(&Key::from("cacheWarmer")))
                .cloned()
                .unwrap_or_default();
            let command = CacheWarmupCommand::command(&cache_warmer)
                .map_err(|e| Error::new(ErrorKind::Other(e.class().to_owned()), e.message()))?;
            Ok(SharedCommand::new(command).to_value())
        });
    registry.add_implementation(class);
}
