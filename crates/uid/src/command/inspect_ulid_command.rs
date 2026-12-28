//! Port of Symfony\Component\Uid\Command\InspectUlidCommand.php:
//! `ulid:inspect`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/uid Command/InspectUlidCommand.php

use php2rs_compatibility_tools::value::Value;
use symfony_console::ConsoleError;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::helper::table::{Arr, Row};
use symfony_console::helper::table_cell::{Cell, TableCell};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::REQUIRED;
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;

use super::{Result, error, string_of};
use crate::abstract_uid::AbstractUid as _;
use crate::ulid::Ulid;

/// A table row of two texts.
pub(super) fn row(label: &str, value: &str) -> Row {
    Row::Cells(Arr::list(vec![
        Cell::Value(Value::string(label)),
        Cell::Value(Value::string(value)),
    ]))
}

/// `new TableSeparator()`.
pub(super) fn separator() -> Result<Row> {
    Ok(Row::Separator(TableCell::separator(&[])?))
}

/// `new SymfonyStyle($input, $output instanceof ConsoleOutputInterface ?
/// $output->getErrorOutput() : $output)->table(['Label', 'Value'], $rows)`.
pub(super) fn table(input: &Input, output: &mut dyn OutputInterface, rows: Vec<Row>) -> Result<()> {
    let has_error_output = output.get_error_output().is_some();
    let target: &mut dyn OutputInterface = if has_error_output {
        output
            .get_error_output()
            .ok_or_else(|| ConsoleError::Logic("no error output".to_owned()))?
    } else {
        output
    };
    SymfonyStyle::new(input, target)?.table(
        vec![
            Cell::Value(Value::string("Label")),
            Cell::Value(Value::string("Value")),
        ],
        rows,
    )
}

/// `InspectUlidCommand`.
#[derive(Debug, Clone, Copy, Default)]
pub struct InspectUlidCommand;

impl InspectUlidCommand {
    /// `new InspectUlidCommand()`.
    ///
    /// # Errors
    ///
    /// A definition the console refuses.
    pub fn command() -> Result<Command> {
        Command::with_handler(Self, None)
    }
}

impl CommandHandler for InspectUlidCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Uid\\Command\\InspectUlidCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "ulid:inspect",
            Some("Inspect a ULID"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.add_argument(
            "ulid",
            Some(REQUIRED),
            "The ULID to inspect",
            Value::Null,
            SuggestedValues::None,
        )?;
        command.set_help(concat!(
            "The <info>%command.name%</info> displays information about a ULID.\n",
            "\n",
            "    <info>%command.invocation% 01EWAKBCMWQ2C94EXNN60ZBS0Q</info>\n",
            "    <info>%command.invocation% 1BVdfLn3ERmbjYBLCdaaLW</info>\n",
            "    <info>%command.invocation% 01771535-b29c-b898-923b-b5a981f5e417</info>",
        ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let text = string_of(&input.get_argument("ulid")?).unwrap_or_default();
        let ulid = match Ulid::from_string(text.as_bytes()) {
            Ok(ulid) => ulid,
            Err(e) => return error(input, output, e.message()),
        };
        let time = ulid
            .get_date_time()
            .map_err(|e| ConsoleError::Runtime(e.message().to_owned()))?
            .format("Y-m-d H:i:s.v \\U\\T\\C");

        let rows = vec![
            row("toBase32 (canonical)", &ulid.to_string()),
            row("toBase58", &ulid.to_base58()),
            row("toRfc4122", &ulid.to_rfc4122()),
            row("toHex", &ulid.to_hex()),
            separator()?,
            row("Time", &time),
        ];
        table(input, output, rows)?;
        Ok(0)
    }
}
