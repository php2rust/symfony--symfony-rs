//! Port of Symfony\Component\Uid\Command\GenerateUlidCommand.php:
//! `ulid:generate`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/uid Command/GenerateUlidCommand.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::Value;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_option::{Shortcut, VALUE_REQUIRED};
use symfony_console::output::output::OutputInterface;

use super::{FORMATS, Result, date_message, error, int_of, string_of};
use crate::abstract_uid::AbstractUid as _;
use crate::factory::UlidFactory;

/// `GenerateUlidCommand`.
#[derive(Debug, Clone, Copy, Default)]
pub struct GenerateUlidCommand {
    factory: UlidFactory,
}

impl GenerateUlidCommand {
    /// `new GenerateUlidCommand($factory)`.
    ///
    /// # Errors
    ///
    /// A definition the console refuses.
    pub fn command(factory: UlidFactory) -> Result<Command> {
        Command::with_handler(Self { factory }, None)
    }
}

impl CommandHandler for GenerateUlidCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Uid\\Command\\GenerateUlidCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "ulid:generate",
            Some("Generate a ULID"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.add_option(
            "time",
            Shortcut::None,
            Some(VALUE_REQUIRED),
            "The ULID timestamp: a parsable date/time string",
            Value::Null,
            SuggestedValues::None,
        )?;
        command.add_option(
            "count",
            Shortcut::One("c"),
            Some(VALUE_REQUIRED),
            "The number of ULID to generate",
            Value::Int(1),
            SuggestedValues::None,
        )?;
        command.add_option(
            "format",
            Shortcut::One("f"),
            Some(VALUE_REQUIRED),
            &format!("The ULID output format (\"{}\")", FORMATS.join("\", \"")),
            Value::string("base32"),
            SuggestedValues::None,
        )?;
        command.set_help(concat!(
            "The <info>%command.name%</info> command generates a ULID.\n",
            "\n",
            "    <info>%command.invocation%</info>\n",
            "\n",
            "To specify the timestamp:\n",
            "\n",
            "    <info>%command.invocation% --time=\"2021-02-16 14:09:08\"</info>\n",
            "\n",
            "To generate several ULIDs:\n",
            "\n",
            "    <info>%command.invocation% --count=10</info>\n",
            "\n",
            "To output a specific format:\n",
            "\n",
            "    <info>%command.invocation% --format=rfc4122</info>",
        ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let time = match string_of(&input.get_option("time")?) {
            None => None,
            Some(text) => match DateTimeImmutable::new(&text, None) {
                Ok(time) => Some(time),
                Err(e) => {
                    return error(
                        input,
                        output,
                        &format!("Invalid timestamp \"{text}\": {}", date_message(&e)),
                    );
                }
            },
        };

        let format = string_of(&input.get_option("format")?).unwrap_or_default();
        if !FORMATS.contains(&format.as_str()) {
            return error(
                input,
                output,
                &format!(
                    "Invalid format \"{format}\", supported formats are \"{}\".",
                    FORMATS.join("\", \"")
                ),
            );
        }

        let count = int_of(&input.get_option("count")?);
        for _ in 0..count {
            let ulid = match self.factory.create(time.as_ref()) {
                Ok(ulid) => ulid,
                Err(e) => return error(input, output, e.message()),
            };
            let text = match format.as_str() {
                "base58" => ulid.to_base58(),
                "rfc4122" => ulid.to_rfc4122(),
                _ => ulid.to_base32(),
            };
            output.writeln(&text)?;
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
            suggestions.suggest_values(&FORMATS.map(Value::string));
        }
        Ok(())
    }
}
