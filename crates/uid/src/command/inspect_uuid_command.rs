//! Port of Symfony\Component\Uid\Command\InspectUuidCommand.php:
//! `uuid:inspect`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/uid Command/InspectUuidCommand.php

use php2rs_compatibility_tools::value::Value;
use symfony_console::ConsoleError;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::REQUIRED;
use symfony_console::output::output::OutputInterface;

use super::inspect_ulid_command::{row, separator, table};
use super::{Result, error, string_of};
use crate::abstract_uid::AbstractUid as _;
use crate::uuid::{Uuid, UuidClass};

/// `InspectUuidCommand`.
#[derive(Debug, Clone, Copy, Default)]
pub struct InspectUuidCommand;

impl InspectUuidCommand {
    /// `new InspectUuidCommand()`.
    ///
    /// # Errors
    ///
    /// A definition the console refuses.
    pub fn command() -> Result<Command> {
        Command::with_handler(Self, None)
    }
}

impl CommandHandler for InspectUuidCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Uid\\Command\\InspectUuidCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "uuid:inspect",
            Some("Inspect a UUID"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.add_argument(
            "uuid",
            Some(REQUIRED),
            "The UUID to inspect",
            Value::Null,
            SuggestedValues::None,
        )?;
        command.set_help(concat!(
            "The <info>%command.name%</info> displays information about a UUID.\n",
            "\n",
            "    <info>%command.invocation% a7613e0a-5986-11eb-a861-2bf05af69e52</info>\n",
            "    <info>%command.invocation% MfnmaUvvQ1h8B14vTwt6dX</info>\n",
            "    <info>%command.invocation% 57C4Z0MPC627NTGR9BY1DFD7JJ</info>",
        ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let text = string_of(&input.get_argument("uuid")?).unwrap_or_default();
        let uuid = match Uuid::from_string(text.as_bytes()) {
            Ok(uuid) => uuid,
            Err(e) => return error(input, output, e.message()),
        };

        // `new NilUuid() == $uuid`: same class and same value
        let version = match uuid.class() {
            UuidClass::Nil => "nil".to_owned(),
            UuidClass::Max => "max".to_owned(),
            _ => {
                let digit = &uuid.to_rfc4122()[14..15];
                u32::from_str_radix(digit, 16).unwrap_or(0).to_string()
            }
        };

        let mut rows = vec![
            row("Version", &version),
            row("toRfc4122 (canonical)", &uuid.to_string()),
            row("toBase58", &uuid.to_base58()),
            row("toBase32", &uuid.to_base32()),
            row("toHex", &uuid.to_hex()),
        ];
        if let Some(date) = uuid.get_date_time() {
            let date = date.map_err(|e| ConsoleError::Runtime(e.message().to_owned()))?;
            rows.push(separator()?);
            rows.push(row("Time", &date.format("Y-m-d H:i:s.u \\U\\T\\C")));
        }
        table(input, output, rows)?;
        Ok(0)
    }
}
