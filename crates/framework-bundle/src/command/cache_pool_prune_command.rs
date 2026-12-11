//! Port of Symfony\Bundle\FrameworkBundle\Command\CachePoolPruneCommand.php:
//! `cache:pool:prune`, which deletes the expired items of the pruneable
//! pools.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Command/CachePoolPruneCommand.php

use php_value::{PhpArray, Value};
use symfony_console::application::SharedCommand;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::exception::Result;
use symfony_console::input::input::Input;
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};

use super::{argument, call_method, constructor_error, iterable_entries};

/// `CachePoolPruneCommand::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\CachePoolPruneCommand";

/// `Command::SUCCESS`.
const SUCCESS: i64 = 0;

/// `Command::FAILURE`.
const FAILURE: i64 = 1;

/// `final class CachePoolPruneCommand extends Command`.
pub struct CachePoolPruneCommand {
    /// `iterable<mixed, PruneableInterface>`: a `RewindableGenerator` or
    /// an array, read when the command runs.
    pools: Value,
}

impl CachePoolPruneCommand {
    /// `new CachePoolPruneCommand($pools)`.
    pub fn command(pools: Value) -> Result<Command> {
        Command::with_handler(Self { pools }, None)
    }
}

impl CommandHandler for CachePoolPruneCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "cache:pool:prune",
            Some("Prune cache pools"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.set_help(concat!(
            "The <info>%command.name%</info> command deletes all expired items from all pruneable pools.\n",
            "\n",
            "    %command.full_name%",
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
        let mut exit_code = SUCCESS;

        for (name, pool) in iterable_entries(&self.pools)? {
            io.comment(&[&format!("Pruning cache pool: <info>{name}</info>")])?;

            if !call_method(&pool, "prune", &[])?.is_truthy() {
                io.error(&[&format!("Cache pool \"{name}\" could not be pruned.")])?;
                exit_code = FAILURE;
            }
        }

        if SUCCESS == exit_code {
            io.success(&["Successfully pruned cache pool(s)."])?;
        }

        Ok(exit_code)
    }
}

/// The constructor of `CachePoolPruneCommand` for a container's class
/// registry: `new CachePoolPruneCommand($pools)`, the command as a PHP
/// object. The metadata the registry already has (recorded from PHP) is
/// kept.
pub fn register_classes(registry: &mut ClassRegistry) {
    let class = registry
        .class(CLASS)
        .map_or_else(|| ClassMetadata::class(CLASS), |c| (*c).clone())
        .with_constructor(|arguments: &PhpArray| {
            let pools = argument(arguments, 0, "pools").unwrap_or_default();
            let command =
                CachePoolPruneCommand::command(pools).map_err(|e| constructor_error(&e))?;
            Ok(SharedCommand::new(command).to_value())
        });
    registry.add_implementation(class);
}
