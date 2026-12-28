//! Port of Symfony\Component\Mailer\Command\MailerTestCommand.php:
//! `mailer:test`, a console command to test Mailer transports.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Command/MailerTestCommand.php

use php2rs_compatibility_tools::value::Value;
use symfony_console::ConsoleError;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler, SUCCESS};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::REQUIRED;
use symfony_console::input::input_option::{Shortcut, VALUE_REQUIRED};
use symfony_console::output::output::OutputInterface;
use symfony_mime::Email;
use symfony_mime::part::Body;

use crate::SharedMessage;
use crate::transport::SharedTransport;

type Result<T, E = ConsoleError> = std::result::Result<T, E>;

/// `final class MailerTestCommand`.
pub struct MailerTestCommand {
    transport: SharedTransport,
}

impl MailerTestCommand {
    /// `Symfony\Component\Mailer\Command\MailerTestCommand`.
    pub const CLASS: &'static str = "Symfony\\Component\\Mailer\\Command\\MailerTestCommand";

    /// `new MailerTestCommand($transport)`.
    pub fn command(transport: SharedTransport) -> Result<Command> {
        Command::with_handler(Self { transport }, None)
    }
}

/// A mime exception thrown out of the command.
#[expect(clippy::needless_pass_by_value, reason = "used as map_err(mime_error)")]
fn mime_error(error: symfony_mime::Error) -> ConsoleError {
    ConsoleError::Other {
        class: error.class_name().to_owned(),
        message: error.message().to_owned(),
    }
}

/// A mailer exception thrown out of the command.
#[expect(
    clippy::needless_pass_by_value,
    reason = "used as map_err(mailer_error)"
)]
fn mailer_error(error: crate::Error) -> ConsoleError {
    ConsoleError::Other {
        class: error.class().name().to_owned(),
        message: error.message().to_owned(),
    }
}

/// The string of an input value (`(string) $value`).
fn bytes(value: &Value) -> Vec<u8> {
    value
        .to_php_string()
        .map_or_default(|text| text.as_bytes().to_vec())
}

impl CommandHandler for MailerTestCommand {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "mailer:test",
            Some("Test Mailer transports by sending an email"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command
            .add_argument(
                "to",
                Some(REQUIRED),
                "The recipient of the message",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "from",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                "The sender of the message",
                Value::from("from@example.org"),
                SuggestedValues::None,
            )?
            .add_option(
                "subject",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                "The subject of the message",
                Value::from("Testing transport"),
                SuggestedValues::None,
            )?
            .add_option(
                "body",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                "The body of the message",
                Value::from("Testing body"),
                SuggestedValues::None,
            )?
            .add_option(
                "transport",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                "The transport to be used",
                Value::Null,
                SuggestedValues::None,
            )?
            .set_help(concat!(
                "The <info>%command.name%</info> command tests a Mailer transport by sending a simple email message:\n",
                "\n",
                "<info>%command.invocation% to@example.com</info>\n",
                "\n",
                "You can also specify a specific transport:\n",
                "\n",
                "    <info>%command.invocation% to@example.com --transport=transport_name</info>\n",
                "\n",
                "Note that this command bypasses the Messenger bus if configured.\n",
            ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        _output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let mut message = Email::new(None, None);
        message
            .to([bytes(&input.get_argument("to")?)])
            .map_err(mime_error)?
            .from([bytes(&input.get_option("from")?)])
            .map_err(mime_error)?
            .subject(bytes(&input.get_option("subject")?))
            .map_err(mime_error)?
            .text(Some(Body::from(bytes(&input.get_option("body")?))), "utf-8")
            .map_err(mime_error)?;
        let transport = input.get_option("transport")?;
        if transport.is_truthy() {
            message
                .get_headers_mut()
                .add_text_header("X-Transport", bytes(&transport))
                .map_err(mime_error)?;
        }

        self.transport
            .send(&SharedMessage::new(message), None)
            .map_err(mailer_error)?;

        Ok(SUCCESS)
    }
}
