//! Port of Symfony\Bundle\FrameworkBundle\Command\SessionClearCommand.php:
//! `session:clear`, which clears all session data.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Command/SessionClearCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_option::{Shortcut, VALUE_NONE};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_http_foundation::session::storage::handler::{SessionHandlerInterface, thrown};
use symfony_http_foundation::session_object::SessionHandlerObject;

use super::{argument, argument_type_error};

/// `SessionClearCommand::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\SessionClearCommand";

/// `ClearableSessionHandlerInterface::class`.
const CLEARABLE_SESSION_HANDLER_INTERFACE: &str = "Symfony\\Component\\HttpFoundation\\Session\\Storage\\Handler\\ClearableSessionHandlerInterface";

/// `final class SessionClearCommand extends Command`.
#[derive(Debug)]
pub struct SessionClearCommand {
    session_handler: Arc<dyn SessionHandlerInterface>,
}

impl SessionClearCommand {
    /// `new SessionClearCommand($sessionHandler)`.
    pub fn command(session_handler: Arc<dyn SessionHandlerInterface>) -> Result<Command> {
        Command::with_handler(Self { session_handler }, None)
    }
}

/// `\LogicException` and its child classes.
fn is_logic_exception(class: &str) -> bool {
    matches!(
        class,
        "LogicException"
            | "BadFunctionCallException"
            | "BadMethodCallException"
            | "DomainException"
            | "InvalidArgumentException"
            | "LengthException"
            | "OutOfRangeException"
    )
}

impl CommandHandler for SessionClearCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "session:clear",
            Some("Clear all session data"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.add_option(
            "force",
            Shortcut::None,
            Some(VALUE_NONE),
            "Do not ask for confirmation",
            Value::Null,
            SuggestedValues::None,
        )?;
        command.set_help(concat!(
            "The <info>%command.name%</info> command clears all session data from the storage.\n",
            "\n",
            "    %command.invocation%\n",
            "\n",
            "This will clear all active sessions. Use the <info>--force</info> option to skip confirmation:\n",
            "\n",
            "    %command.invocation% --force",
        ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let ask = input.is_interactive() && !input.get_option("force")?.is_truthy();
        let mut io = SymfonyStyle::new(input, output)?;

        let Some(clearable) = self.session_handler.as_clearable() else {
            io.error(&[&format!(
                "The session handler \"{}\" does not support clearing sessions. It must implement \"{CLEARABLE_SESSION_HANDLER_INTERFACE}\".",
                self.session_handler.class()
            )])?;

            return Ok(1);
        };

        if ask
            && !io.confirm(
                "This will clear all active sessions, including e.g. carts of anonymous users. Do you want to continue?",
                false,
            )?
        {
            return Ok(0);
        }

        if let Err(e) = clearable.clear() {
            let e = thrown(&e);
            if !is_logic_exception(&e.class) {
                return Err(ConsoleError::Thrown(e));
            }
            io.error(&[&e.message.to_string_lossy()])?;

            return Ok(1);
        }

        io.success(&["All sessions have been cleared."])?;

        Ok(0)
    }
}

/// The constructor of the command for a container's class registry.
pub fn register_classes(registry: &mut ClassRegistry) {
    super::add_command(registry, CLASS, |arguments| {
        let handler = argument(arguments, 0, "sessionHandler").unwrap_or_default();
        let handler = SessionHandlerObject::handler(&handler).ok_or_else(|| {
            argument_type_error(
                CLASS,
                1,
                "sessionHandler",
                "SessionHandlerInterface",
                &handler,
            )
        })?;
        SessionClearCommand::command(handler)
    });
}
