//! Port of Symfony\Component\Messenger\Command\SetupTransportsCommand.php:
//! `messenger:setup-transports`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Command/SetupTransportsCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Thrown, Value};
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
use crate::inbox::InboxInterface;
use crate::transport::{SetupableTransportInterface, TransportInterface};

/// `SetupTransportsCommand`.
pub struct SetupTransportsCommand {
    transport_locator: Arc<dyn ContainerInterface<dyn TransportInterface>>,
    transport_names: Vec<String>,
    inbox_locator: Option<InboxLocator>,
}

/// `$inboxLocator`: the inboxes, by name of the transport they record the
/// messages of.
pub type InboxLocator = Arc<dyn ContainerInterface<dyn InboxInterface>>;

impl SetupTransportsCommand {
    /// `new SetupTransportsCommand($transportLocator, $transportNames,
    /// $inboxLocator)`.
    ///
    /// # Errors
    ///
    /// What configuring the command throws.
    pub fn command(
        transport_locator: Arc<dyn ContainerInterface<dyn TransportInterface>>,
        transport_names: Vec<String>,
        inbox_locator: Option<InboxLocator>,
    ) -> Result<Command> {
        Command::with_handler(
            Self {
                transport_locator,
                transport_names,
                inbox_locator,
            },
            None,
        )
    }
}

/// Sets up a transport or an inbox, which `what` names.
fn set_up(
    setupable: &dyn SetupableTransportInterface,
    what: &str,
    io: &mut SymfonyStyle<'_>,
) -> Result<()> {
    match setupable.setup() {
        Ok(()) => io.success(&[&format!("The {what} was set up successfully.")]),
        Err(e) if e.is_a("Exception") => {
            let mut error = Thrown::new(
                "RuntimeException",
                format!(
                    "An error occurred while setting up the {what}: {}",
                    e.message().to_string_lossy()
                ),
                0,
            );
            error.previous = Some(Box::new(thrown(&e)));
            Err(ConsoleError::Thrown(error))
        }
        Err(e) => Err(ConsoleError::Thrown(thrown(&e))),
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
                "    <info>%command.invocation%</info>\n",
                "\n",
                "Or a specific transport only:\n",
                "\n",
                "    <info>%command.invocation% <transport></info>",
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
            match transport.as_setupable() {
                Some(setupable) => {
                    set_up(
                        setupable,
                        &format!("\"{transport_name}\" transport"),
                        &mut io,
                    )?;
                }
                None => io.note(&[&format!(
                    "The \"{transport_name}\" transport does not support setup."
                )])?,
            }

            if let Some(inbox) = self
                .inbox_locator
                .as_ref()
                .and_then(|locator| locator.get(transport_name))
                && let Some(setupable) = inbox.as_setupable()
            {
                set_up(
                    setupable,
                    &format!("inbox of the \"{transport_name}\" transport"),
                    &mut io,
                )?;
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
