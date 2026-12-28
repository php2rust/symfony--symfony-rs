//! Port of Symfony\Component\Cache\Command\CachePoolDeleteCommand.php:
//! `cache:pool:delete`, which deletes an item from a cache pool.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Command/CachePoolDeleteCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_console::application::SharedCommand;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{InputArgument, REQUIRED};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_http_kernel::cache_clearer::Psr6CacheClearer;

use super::{argument, call_method, constructor_error, pool_clearer, pool_names, text};

/// `CachePoolDeleteCommand::class`.
pub const CLASS: &str = "Symfony\\Component\\Cache\\Command\\CachePoolDeleteCommand";

/// `final class CachePoolDeleteCommand extends Command`.
pub struct CachePoolDeleteCommand {
    pool_clearer: Arc<Psr6CacheClearer>,
    pool_names: Option<Vec<String>>,
}

impl CachePoolDeleteCommand {
    /// `new CachePoolDeleteCommand($poolClearer, $poolNames)`.
    pub fn command(
        pool_clearer: Arc<Psr6CacheClearer>,
        pool_names: Option<Vec<String>>,
    ) -> Result<Command> {
        Command::with_handler(
            Self {
                pool_clearer,
                pool_names,
            },
            None,
        )
    }
}

impl CommandHandler for CachePoolDeleteCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "cache:pool:delete",
            Some("Delete an item from a cache pool"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.set_definition_items(vec![
            InputArgument::new(
                "pool",
                Some(REQUIRED),
                "The cache pool from which to delete an item",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
            InputArgument::new(
                "key",
                Some(REQUIRED),
                "The cache key to delete from the pool",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
        ])?;
        command.set_help(concat!(
            "The <info>%command.name%</info> deletes an item from a given cache pool.\n",
            "\n",
            "    %command.invocation% <pool> <key>",
        ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let mut io = SymfonyStyle::new(input, output)?;
        let pool = text(&input.get_argument("pool")?);
        let key = input.get_argument("key")?;
        let key_text = text(&key);
        let cache_pool = self
            .pool_clearer
            .get_pool(&pool)
            .map_err(ConsoleError::Thrown)?;

        if !call_method(&cache_pool, "hasItem", std::slice::from_ref(&key))?.is_truthy() {
            io.note(&[&format!(
                "Cache item \"{key_text}\" does not exist in cache pool \"{pool}\"."
            )])?;

            return Ok(0);
        }

        if !call_method(&cache_pool, "deleteItem", &[key])?.is_truthy() {
            return Err(ConsoleError::Thrown(Thrown::new(
                "Exception",
                format!("Cache item \"{key_text}\" could not be deleted."),
                0,
            )));
        }

        io.success(&[&format!(
            "Cache item \"{key_text}\" was successfully deleted."
        )])?;

        Ok(0)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if let Some(names) = &self.pool_names
            && input.must_suggest_argument_values_for("pool")
        {
            let values: Vec<Value> = names.iter().map(|n| Value::from(n.as_str())).collect();
            suggestions.suggest_values(&values);
        }
        Ok(())
    }
}

/// The constructor of `CachePoolDeleteCommand` for a container's class
/// registry: `new CachePoolDeleteCommand($poolClearer, $poolNames)`, the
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
                CachePoolDeleteCommand::command(
                    pool_clearer(CLASS, 1, &clearer)?,
                    pool_names(CLASS, 2, names.as_ref())?,
                )
            })()
            .map_err(|e| constructor_error(&e))?;
            Ok(SharedCommand::new(command).to_value())
        });
    registry.add_implementation(class);
}
