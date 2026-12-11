//! Port of Symfony\Bundle\FrameworkBundle\Command\CachePoolClearCommand.php:
//! `cache:pool:clear`, which clears the given cache pools or calls the
//! given cache clearers.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Command/CachePoolClearCommand.php

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_console::application::{ApplicationHandle, SharedCommand};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{IS_ARRAY, InputArgument, OPTIONAL};
use symfony_console::input::input_option::{Shortcut, VALUE_IS_ARRAY, VALUE_NONE, VALUE_REQUIRED};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_http_kernel::cache_clearer::Psr6CacheClearer;
use symfony_http_kernel::services::arc_of;

use super::{
    application_kernel, argument, call_method, constructor_error, di_error, instance_of,
    pool_clearer, pool_names, strings, text,
};

/// `CachePoolClearCommand::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\CachePoolClearCommand";

/// `Psr\Cache\CacheItemPoolInterface`.
const CACHE_ITEM_POOL_INTERFACE: &str = "Psr\\Cache\\CacheItemPoolInterface";

/// `final class CachePoolClearCommand extends Command`.
pub struct CachePoolClearCommand {
    pool_clearer: Arc<Psr6CacheClearer>,
    pool_names: Option<Vec<String>>,
    application: Option<ApplicationHandle>,
}

/// A pool to clear: by name through the pool clearer, or the pool.
enum Pool {
    Named,
    Object(Value),
}

/// `$array[$key] = $value`: a new key goes last, a known one keeps its
/// place.
fn assign<T>(entries: &mut Vec<(String, T)>, key: &str, value: T) {
    match entries.iter_mut().find(|(k, _)| k == key) {
        Some(entry) => entry.1 = value,
        None => entries.push((key.to_owned(), value)),
    }
}

impl CachePoolClearCommand {
    /// `new CachePoolClearCommand($poolClearer, $poolNames)`.
    pub fn command(
        pool_clearer: Arc<Psr6CacheClearer>,
        pool_names: Option<Vec<String>>,
    ) -> Result<Command> {
        Command::with_handler(
            Self {
                pool_clearer,
                pool_names,
                application: None,
            },
            None,
        )
    }
}

impl CommandHandler for CachePoolClearCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "cache:pool:clear",
            Some("Clear cache pools"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.set_definition_items(vec![
            InputArgument::new(
                "pools",
                Some(IS_ARRAY | OPTIONAL),
                "A list of cache pools or cache pool clearers",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
        ])?;
        command.add_option(
            "all",
            Shortcut::None,
            Some(VALUE_NONE),
            "Clear all cache pools",
            Value::Null,
            SuggestedValues::None,
        )?;
        command.add_option(
            "exclude",
            Shortcut::None,
            Some(VALUE_IS_ARRAY | VALUE_REQUIRED),
            "A list of cache pools or cache pool clearers to exclude",
            Value::Null,
            SuggestedValues::None,
        )?;
        command.set_help(concat!(
            "The <info>%command.name%</info> command clears the given cache pools or cache pool clearers.\n",
            "\n",
            "    %command.full_name% <cache pool or clearer 1> [...<cache pool or clearer N>]",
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
        let mut io = SymfonyStyle::new(input, output)?;
        let kernel = application_kernel(self.application.as_ref())?;
        let mut pools: Vec<(String, Pool)> = Vec::new();
        let mut clearers: Vec<(String, Arc<Psr6CacheClearer>)> = Vec::new();

        let mut pool_names = strings(&input.get_argument("pools")?);
        let excluded_pool_names = strings(&input.get_option("exclude")?);
        let clear_all = input.get_option("all")?.is_truthy();
        if clear_all {
            let Some(names) = self.pool_names.as_ref().filter(|names| !names.is_empty()) else {
                return Err(ConsoleError::InvalidArgument(
                    "Could not clear all cache pools, try specifying a specific pool or cache clearer."
                        .to_owned(),
                ));
            };

            if excluded_pool_names.is_empty() {
                io.comment(&["Clearing all cache pools..."])?;
            }

            pool_names.clone_from(names);
        } else if pool_names.is_empty() {
            return Err(ConsoleError::InvalidArgument(
                "Either specify at least one pool name, or provide the --all option to clear all pools."
                    .to_owned(),
            ));
        }

        pool_names.retain(|name| !excluded_pool_names.contains(name));

        for id in &pool_names {
            if self.pool_clearer.has_pool(id) {
                assign(&mut pools, id, Pool::Named);
                continue;
            }
            let container = kernel.get_container().map_err(|e| di_error(&e))?;
            if clear_all && !container.has(id) {
                continue;
            }
            let pool = container
                .get(id, InvalidBehavior::Exception)
                .map_err(|e| di_error(&e))?
                .unwrap_or_default();

            if instance_of(&pool, CACHE_ITEM_POOL_INTERFACE) {
                assign(&mut pools, id, Pool::Object(pool));
            } else if let Some(clearer) = arc_of::<Psr6CacheClearer>(&pool) {
                assign(&mut clearers, id, clearer);
            } else {
                return Err(ConsoleError::InvalidArgument(format!(
                    "\"{id}\" is not a cache pool nor a cache clearer."
                )));
            }
        }

        for (id, clearer) in &clearers {
            io.comment(&[&format!("Calling cache clearer: <info>{id}</info>")])?;
            let container = kernel.get_container().map_err(|e| di_error(&e))?;
            let cache_dir = container
                .get_parameter("kernel.cache_dir")
                .map_err(|e| di_error(&e))?;
            clearer
                .clear(&text(&cache_dir))
                .map_err(ConsoleError::Thrown)?;
        }

        let mut failure = false;
        for (id, pool) in &pools {
            io.comment(&[&format!("Clearing cache pool: <info>{id}</info>")])?;

            let cleared = match pool {
                Pool::Object(pool) => call_method(pool, "clear", &[])?,
                Pool::Named => self
                    .pool_clearer
                    .clear_pool(id)
                    .map_err(ConsoleError::Thrown)?,
            };
            if !cleared.is_truthy() {
                io.warning(&[&format!("Cache pool \"{id}\" could not be cleared.")])?;
                failure = true;
            }
        }

        if failure {
            return Ok(1);
        }

        io.success(&["Cache was successfully cleared."])?;

        Ok(0)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if let Some(names) = &self.pool_names
            && input.must_suggest_argument_values_for("pools")
        {
            let values: Vec<Value> = names.iter().map(|n| Value::from(n.as_str())).collect();
            suggestions.suggest_values(&values);
        }
        Ok(())
    }
}

/// The constructor of `CachePoolClearCommand` for a container's class
/// registry: `new CachePoolClearCommand($poolClearer, $poolNames)`, the
/// command as a PHP object. The metadata the registry already has
/// (recorded from PHP) is kept.
pub fn register_classes(registry: &mut ClassRegistry) {
    let class = registry
        .class(CLASS)
        .map_or_else(|| ClassMetadata::class(CLASS), |c| (*c).clone())
        .with_constructor(|arguments: &PhpArray| {
            let command = (|| {
                let clearer = argument(arguments, 0, "poolClearer").unwrap_or_default();
                let names = argument(arguments, 1, "poolNames");
                CachePoolClearCommand::command(
                    pool_clearer(CLASS, &clearer)?,
                    pool_names(CLASS, 2, names.as_ref())?,
                )
            })()
            .map_err(|e| constructor_error(&e))?;
            Ok(SharedCommand::new(command).to_value())
        });
    registry.add_implementation(class);
}
