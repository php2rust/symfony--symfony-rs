//! Port of Symfony\Component\Messenger\Command\SetupTransportsCommand.php:
//! `messenger:setup-transports`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Command/SetupTransportsCommand.php

use std::sync::Arc;

use php_value::{Thrown, Value};
use symfony_console::ConsoleError;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::OPTIONAL;
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;

use super::{Result, not_found, thrown};
use crate::container::ContainerInterface;
use crate::transport::TransportInterface;

/// `SetupTransportsCommand`.
pub struct SetupTransportsCommand {
    transport_locator: Arc<dyn ContainerInterface<dyn TransportInterface>>,
    transport_names: Vec<String>,
}

impl SetupTransportsCommand {
    /// `new SetupTransportsCommand($transportLocator, $transportNames)`.
    ///
    /// # Errors
    ///
    /// What configuring the command throws.
    pub fn command(
        transport_locator: Arc<dyn ContainerInterface<dyn TransportInterface>>,
        transport_names: Vec<String>,
    ) -> Result<Command> {
        Command::with_handler(
            Self {
                transport_locator,
                transport_names,
            },
            None,
        )
    }
}

impl CommandHandler for SetupTransportsCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Messenger\\Command\\SetupTransportsCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "messenger:setup-transports",
            Some("Prepare the required infrastructure for the transport"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command
            .add_argument(
                "transport",
                Some(OPTIONAL),
                "Name of the transport to setup",
                Value::Null,
                SuggestedValues::None,
            )?
            .set_help(concat!(
                "The <info>%command.name%</info> command setups the transports:\n",
                "\n",
                "    <info>php %command.full_name%</info>\n",
                "\n",
                "Or a specific transport only:\n",
                "\n",
                "    <info>php %command.full_name% <transport></info>",
            ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let transport = input.get_argument("transport")?;
        let mut io = SymfonyStyle::new(input, output)?;

        // do we want to set up only one transport?
        let transport_names = if transport.is_truthy() {
            let transport = transport
                .to_php_string()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
            if !self.transport_locator.has(&transport) {
                return Err(ConsoleError::Thrown(Thrown::new(
                    "RuntimeException",
                    format!("The \"{transport}\" transport does not exist."),
                    0,
                )));
            }
            vec![transport]
        } else {
            self.transport_names.clone()
        };

        for transport_name in &transport_names {
            let transport = self
                .transport_locator
                .get(transport_name)
                .ok_or_else(|| not_found(transport_name))?;
            let Some(setupable) = transport.as_setupable() else {
                io.note(&[&format!(
                    "The \"{transport_name}\" transport does not support setup."
                )])?;
                continue;
            };

            match setupable.setup() {
                Ok(()) => io.success(&[&format!(
                    "The \"{transport_name}\" transport was set up successfully."
                )])?,
                Err(e) if e.is_a("Exception") => {
                    let mut error = Thrown::new(
                        "RuntimeException",
                        format!(
                            "An error occurred while setting up the \"{transport_name}\" transport: {}",
                            e.message().to_string_lossy()
                        ),
                        0,
                    );
                    error.previous = Some(Box::new(thrown(&e)));
                    return Err(ConsoleError::Thrown(error));
                }
                Err(e) => return Err(ConsoleError::Thrown(thrown(&e))),
            }
        }

        Ok(0)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if input.must_suggest_argument_values_for("transport") {
            suggestions.suggest_values(
                &self
                    .transport_names
                    .iter()
                    .map(|name| Value::from(name.as_str()))
                    .collect::<Vec<_>>(),
            );
        }
        Ok(())
    }
}
