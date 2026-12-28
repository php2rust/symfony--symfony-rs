//! Port of Symfony\Component\Messenger\Command\StopWorkersCommand.php:
//! `messenger:stop-workers`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Command/StopWorkersCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler, FAILURE, SUCCESS};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::IS_ARRAY;
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;

use super::consume_messages_command::lossy;
use super::{Result, console_error};
use crate::event_listener::RestartSignalPool;
use crate::exception::ExceptionClass;
use crate::worker_restarter::WorkerRestarter;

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
        command.add_argument(
            "receivers",
            Some(IS_ARRAY),
            "Names of the receivers/transports whose workers to stop, all workers when omitted",
            Value::Null,
            SuggestedValues::None,
        )?.set_help(concat!(
            "The <info>%command.name%</info> command sends a signal to stop any <info>messenger:consume</info> processes that are running.\n",
            "\n",
            "    <info>%command.invocation%</info>\n",
            "\n",
            "Pass the names of some receivers/transports to only stop the workers that consume them:\n",
            "\n",
            "    <info>%command.invocation% scheduler_default</info>\n",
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
        let receivers: Vec<String> = match input.get_argument("receivers")? {
            Value::Array(names) => names.values().map(lossy).collect(),
            _ => Vec::new(),
        };
        let mut io = SymfonyStyle::new(input, output)?;

        let restarter = WorkerRestarter::new(Arc::clone(&self.restart_signal_cache_pool));
        if let Err(e) = restarter.invoke(&receivers) {
            if !e.is_a(ExceptionClass::Runtime.fqcn()) {
                return Err(console_error(e));
            }
            io.get_error_style()?
                .error(&[&e.message().to_string_lossy()])?;

            return Ok(FAILURE);
        }

        if receivers.is_empty() {
            io.success(&["Signal successfully sent to stop any running workers."])?;
        } else {
            io.success(&[&format!(
                "Signal successfully sent to stop the workers that consume \"{}\".",
                receivers.join("\", \"")
            )])?;
        }

        Ok(SUCCESS)
    }
}
