//! Port of Symfony\Component\Messenger\Command\StatsCommand.php:
//! `messenger:stats`.
//!
//! Transport names are bytes, as in PHP; the transport locator is asked
//! for a name as UTF-8 (invalid bytes replaced), since its ids are
//! strings.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Command/StatsCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::json::{
    JSON_INVALID_UTF8_SUBSTITUTE, JSON_PRETTY_PRINT, encode,
};
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_console::ConsoleError;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::formatter::output_formatter::OutputFormatter;
use symfony_console::helper::table::Row;
use symfony_console::helper::table_cell::Cell;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{IS_ARRAY, OPTIONAL};
use symfony_console::input::input_option::{Shortcut, VALUE_REQUIRED};
use symfony_console::output::output::{OUTPUT_RAW, OutputInterface};
use symfony_console::style::symfony_style::{StyleWithErrorStyle, SymfonyStyle};

use super::{Result, console_error};
use crate::container::ContainerInterface;
use crate::exception::{ExceptionClass, MessengerException};
use crate::transport::TransportInterface;

/// `StatsCommand`.
pub struct StatsCommand {
    transport_locator: Arc<dyn ContainerInterface<dyn TransportInterface>>,
    transport_names: Vec<PhpString>,
}

impl StatsCommand {
    /// `new StatsCommand($transportLocator, $transportNames)`.
    ///
    /// # Errors
    ///
    /// What configuring the command throws.
    pub fn command(
        transport_locator: Arc<dyn ContainerInterface<dyn TransportInterface>>,
        transport_names: Vec<PhpString>,
    ) -> Result<Command> {
        Command::with_handler(
            Self {
                transport_locator,
                transport_names,
            },
            None,
        )
    }

    /// `getAvailableFormatOptions()`.
    const fn get_available_format_options() -> [&'static str; 2] {
        ["txt", "json"]
    }
}

/// `formatSupportsWarnings($format)`.
fn format_supports_warnings(format: &str) -> bool {
    format == "txt"
}

fn lossy(name: &PhpString) -> String {
    name.to_string_lossy().into_owned()
}

/// `outputText($io, $errorIo, $outputTable, $uncountableTransports)`.
fn output_text(
    styles: &mut StyleWithErrorStyle<'_>,
    output_table: &[(PhpString, i64)],
    uncountable_transports: &[PhpString],
) -> Result<()> {
    let rows = output_table
        .iter()
        .map(|(name, count)| {
            Row::cells([
                Cell::from(OutputFormatter::escape(&lossy(name))),
                Cell::Value(Value::Int(*count)),
            ])
        })
        .collect();
    styles
        .io()
        .table(vec![Cell::from("Transport"), Cell::from("Count")], rows)?;

    if !uncountable_transports.is_empty() {
        let names: Vec<String> = uncountable_transports.iter().map(lossy).collect();
        styles.error_io().note(&[&format!(
            "Unable to get message count for the following transports: \"{}\".",
            names.join("\", \"")
        )])?;
    }
    Ok(())
}

/// `outputJson($io, $outputTable, $uncountableTransports)`.
fn output_json(
    styles: &mut StyleWithErrorStyle<'_>,
    output_table: Vec<(PhpString, i64)>,
    uncountable_transports: Vec<PhpString>,
) -> Result<()> {
    let mut transports = PhpArray::new();
    for (transport_name, count) in output_table {
        let mut entry = PhpArray::new();
        entry.insert("count", Value::Int(count));
        transports.insert(transport_name, Value::Array(entry));
    }
    let mut data = PhpArray::new();
    data.insert("transports", Value::Array(transports));
    if !uncountable_transports.is_empty() {
        data.insert(
            "uncountable_transports",
            Value::Array(PhpArray::list(
                uncountable_transports.into_iter().map(Value::String),
            )),
        );
    }

    let json = encode(
        &Value::Array(data),
        JSON_PRETTY_PRINT | JSON_INVALID_UTF8_SUBSTITUTE,
        512,
    )
    .ok()
    .and_then(|encoded| encoded.json)
    .ok_or_else(|| ConsoleError::Runtime("json_encode() failed.".to_owned()))?;
    styles.io().writeln_all(&[json], OUTPUT_RAW)
}

impl CommandHandler for StatsCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Messenger\\Command\\StatsCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "messenger:stats",
            Some("Show the message count for one or more transports"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command
            .add_argument(
                "transport_names",
                Some(IS_ARRAY | OPTIONAL),
                "List of transports' names",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "format",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                &format!(
                    "The output format (\"{}\")",
                    Self::get_available_format_options().join("\", \"")
                ),
                Value::from("txt"),
                SuggestedValues::None,
            )?
            .set_help(concat!(
                "The <info>%command.name%</info> command counts the messages for all the transports:\n",
                "\n",
                "    <info>%command.invocation%</info>\n",
                "\n",
                "Or specific transports only:\n",
                "\n",
                "    <info>%command.invocation% <transportNames></info>\n",
                "\n",
                "The <info>--format</info> option specifies the format of the command output:\n",
                "\n",
                "  <info>%command.invocation% --format=json</info>\n",
            ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let format = input.get_option("format")?;
        let argument = input.get_argument("transport_names")?;
        let mut styles = SymfonyStyle::with_error_style(input, output)?;

        let format = match &format {
            Value::String(format)
                if Self::get_available_format_options()
                    .iter()
                    .any(|f| f.as_bytes() == format.as_bytes()) =>
            {
                format.to_string_lossy().into_owned()
            }
            _ => {
                return Err(console_error(
                    MessengerException::new(
                        ExceptionClass::InvalidArgument,
                        "Invalid output format.",
                    )
                    .into(),
                ));
            }
        };

        let transport_names = match &argument {
            Value::Array(names) if argument.is_truthy() => names
                .iter()
                .filter_map(|(_, name)| name.to_php_string())
                .collect(),
            _ => self.transport_names.clone(),
        };

        let mut output_table: Vec<(PhpString, i64)> = Vec::new();
        let mut uncountable_transports: Vec<PhpString> = Vec::new();
        for transport_name in transport_names {
            let id = lossy(&transport_name);
            if !self.transport_locator.has(&id) {
                if format_supports_warnings(&format) {
                    styles
                        .error_io()
                        .warning(&[&format!("The \"{id}\" transport does not exist.")])?;
                }

                continue;
            }
            let transport = self
                .transport_locator
                .get(&id)
                .ok_or_else(|| super::not_found(&id))?;
            let Some(countable) = transport.as_message_count_aware() else {
                uncountable_transports.push(transport_name);

                continue;
            };
            let count = countable.get_message_count().map_err(console_error)?;
            output_table.push((transport_name, count));
        }

        if format == "txt" {
            output_text(&mut styles, &output_table, &uncountable_transports)?;
        } else {
            output_json(&mut styles, output_table, uncountable_transports)?;
        }

        Ok(0)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if input.must_suggest_option_values_for("format") {
            suggestions.suggest_values(&Self::get_available_format_options().map(Value::from));
        }
        Ok(())
    }
}
