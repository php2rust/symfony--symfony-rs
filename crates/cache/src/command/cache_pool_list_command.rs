//! Port of Symfony\Component\Cache\Command\CachePoolListCommand.php:
//! `cache:pool:list`, which lists the cache pools.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Command/CachePoolListCommand.php

use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_console::application::SharedCommand;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::helper::table::Row;
use symfony_console::helper::table_cell::Cell;
use symfony_console::input::input::Input;
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};

use super::{argument, constructor_error, strings};

/// `CachePoolListCommand::class`.
pub const CLASS: &str = "Symfony\\Component\\Cache\\Command\\CachePoolListCommand";

/// `final class CachePoolListCommand extends Command`.
pub struct CachePoolListCommand {
    pool_names: Vec<String>,
}

impl CachePoolListCommand {
    /// `new CachePoolListCommand($poolNames)`.
    pub fn command(pool_names: Vec<String>) -> Result<Command> {
        Command::with_handler(Self { pool_names }, None)
    }
}

impl CommandHandler for CachePoolListCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "cache:pool:list",
            Some("List available cache pools"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command
            .set_help("The <info>%command.name%</info> command lists all available cache pools.");
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let mut io = SymfonyStyle::new(input, output)?;

        io.table(
            vec![Cell::from("Pool name")],
            self.pool_names
                .iter()
                .map(|pool| Row::cells([Cell::from(pool.as_str())]))
                .collect(),
        )?;

        Ok(0)
    }
}

/// The constructor of `CachePoolListCommand` for a container's class
/// registry: `new CachePoolListCommand($poolNames)`, the command as a PHP
/// object. The metadata the registry already has (recorded from PHP) is
/// kept.
pub fn register_classes(registry: &mut ClassRegistry) {
    let class = registry
        .class(CLASS)
        .map_or_else(|| ClassMetadata::class(CLASS), |c| (*c).clone())
        .with_constructor(|arguments: &PhpArray| {
            let command = match argument(arguments, 0, "poolNames") {
                Some(names @ Value::Array(_)) => CachePoolListCommand::command(strings(&names)),
                other => Err(ConsoleError::Thrown(Thrown::new(
                    "TypeError",
                    format!(
                        "{CLASS}::__construct(): Argument #1 ($poolNames) must be of type array, {} given",
                        other.unwrap_or_default().value_name()
                    ),
                    0,
                ))),
            }
            .map_err(|e| constructor_error(&e))?;
            Ok(SharedCommand::new(command).to_value())
        });
    registry.add_implementation(class);
}
