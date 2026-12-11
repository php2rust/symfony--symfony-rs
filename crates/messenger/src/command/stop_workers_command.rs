//! Port of Symfony\Component\Messenger\Command\StopWorkersCommand.php:
//! `messenger:stop-workers`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Command/StopWorkersCommand.php

use std::sync::Arc;

use php_value::{Value, clock};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler, FAILURE, SUCCESS};
use symfony_console::input::input::Input;
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;

use super::{Result, console_error};
use crate::event_listener::{RestartSignalPool, StopWorkerOnRestartSignalListener};

/// `StopWorkersCommand`.
pub struct StopWorkersCommand {
    restart_signal_cache_pool: Arc<dyn RestartSignalPool>,
}

impl StopWorkersCommand {
    /// `new StopWorkersCommand($restartSignalCachePool)`.
    ///
    /// # Errors
    ///
    /// What configuring the command throws.
    pub fn command(restart_signal_cache_pool: Arc<dyn RestartSignalPool>) -> Result<Command> {
        Command::with_handler(
            Self {
                restart_signal_cache_pool,
            },
            None,
        )
    }
}

impl CommandHandler for StopWorkersCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Messenger\\Command\\StopWorkersCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "messenger:stop-workers",
            Some("Stop workers after their current message"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.set_definition_items(Vec::new())?.set_help(concat!(
            "The <info>%command.name%</info> command sends a signal to stop any <info>messenger:consume</info> processes that are running.\n",
            "\n",
            "    <info>php %command.full_name%</info>\n",
            "\n",
            "Each worker command will finish the message they are currently processing\n",
            "and then exit. Worker commands are *not* automatically restarted: that\n",
            "should be handled by a process control system.",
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

        let saved = self
            .restart_signal_cache_pool
            .set_and_save(
                StopWorkerOnRestartSignalListener::RESTART_REQUESTED_TIMESTAMP_KEY,
                Value::Float(clock::microtime()),
            )
            .map_err(console_error)?;
        if !saved {
            io.get_error_style()?
                .error(&["Failed to send the signal to stop the running workers."])?;

            return Ok(FAILURE);
        }

        io.success(&["Signal successfully sent to stop any running workers."])?;

        Ok(SUCCESS)
    }
}
