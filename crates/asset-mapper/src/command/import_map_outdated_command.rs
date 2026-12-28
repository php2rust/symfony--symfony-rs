//! Port of Symfony\Component\AssetMapper\Command\ImportMapOutdatedCommand.php:
//! `importmap:outdated`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Command/ImportMapOutdatedCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::json::{
    JSON_INVALID_UTF8_SUBSTITUTE, JSON_PRETTY_PRINT, JSON_UNESCAPED_SLASHES,
};
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler, FAILURE, SUCCESS};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::formatter::output_formatter::OutputFormatter;
use symfony_console::helper::table::Row;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{IS_ARRAY, OPTIONAL};
use symfony_console::input::input_option::{Shortcut, VALUE_REQUIRED};
use symfony_console::output::output::{OUTPUT_NORMAL, OUTPUT_RAW, OutputInterface};
use symfony_console::style::symfony_style::SymfonyStyle;

use super::{Result, console_error, json_encode, strings, text};
use crate::import_map::{PackageUpdateInfo, UpdateChecker};

/// `COLOR_MAPPING`.
fn color(latest_status: &str) -> &'static str {
    match latest_status {
        "update-possible" => "yellow",
        "semver-safe-update" => "red",
        _ => "default",
    }
}

/// `final class ImportMapOutdatedCommand`.
pub struct ImportMapOutdatedCommand {
    update_checker: Arc<dyn UpdateChecker>,
}

impl ImportMapOutdatedCommand {
    /// `new ImportMapOutdatedCommand($updateChecker)`.
    pub fn command(update_checker: Arc<dyn UpdateChecker>) -> Result<Command> {
        Command::with_handler(Self { update_checker }, None)
    }

    /// `getAvailableFormatOptions()`.
    fn get_available_format_options() -> [&'static str; 2] {
        ["txt", "json"]
    }
}

/// A row of `$displayData`.
struct Datum {
    name: Vec<u8>,
    current: Vec<u8>,
    latest: Option<Vec<u8>>,
    withheld: Option<Vec<u8>>,
    latest_status: &'static str,
}

fn bytes_value(bytes: &[u8]) -> Value {
    Value::from(PhpString::from(bytes.to_vec()))
}

impl CommandHandler for ImportMapOutdatedCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\AssetMapper\\Command\\ImportMapOutdatedCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "importmap:outdated",
            Some("List outdated JavaScript packages and their latest versions"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command
            .add_argument(
                "packages",
                Some(IS_ARRAY | OPTIONAL),
                "A list of packages to check",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "format",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                &format!(
                    "The output format (\"{}\")",
                    Self::get_available_format_options().join(", ")
                ),
                Value::from("txt"),
                SuggestedValues::None,
            )?
            .set_help(concat!(
                "The <info>%command.name%</info> command will list the latest updates available for the 3rd party packages in <comment>importmap.php</comment>.\n",
                "Versions showing in <fg=red>red</> are semver compatible versions and you should upgrading.\n",
                "Versions showing in <fg=yellow>yellow</> are major updates that include backward compatibility breaks according to semver.\n",
                "\n",
                "   <info>%command.invocation%</info>\n",
                "\n",
                "Or specific packages only:\n",
                "\n",
                "   <info>%command.invocation% <packages></info>\n",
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
        let packages = strings(&input.get_argument("packages")?);
        let json = input.get_option("format")? == Value::from("json");
        let mut io = SymfonyStyle::new(input, output)?;
        let packages: Vec<&[u8]> = packages.iter().map(Vec::as_slice).collect();
        let withheld_column = self.update_checker.get_minimum_release_age() > 0;
        let packages_update_infos: Vec<(Vec<u8>, PackageUpdateInfo)> = self
            .update_checker
            .get_available_updates(&packages)
            .map_err(console_error)?
            .into_iter()
            .filter(|(_, info)| info.has_update() || info.withheld_version.is_some())
            .collect();
        let has_available_updates = packages_update_infos
            .iter()
            .any(|(_, info)| info.has_update());
        if packages_update_infos.is_empty() {
            io.writeln_all(
                &[if json { "[]" } else { "No updates found." }],
                OUTPUT_NORMAL,
            )?;
            return Ok(SUCCESS);
        }

        let display_data: Vec<Datum> = packages_update_infos
            .into_iter()
            .map(|(import_name, info)| Datum {
                name: import_name,
                latest_status: if !info.has_update() {
                    "withheld"
                } else if info.update_type.as_deref()
                    == Some(PackageUpdateInfo::UPDATE_TYPE_MAJOR.as_bytes())
                {
                    "update-possible"
                } else {
                    "semver-safe-update"
                },
                current: info.current_version,
                latest: info.latest_version,
                withheld: info.withheld_version,
            })
            .collect();

        if json {
            let list = PhpArray::list(display_data.iter().map(|datum| {
                let mut row = PhpArray::new();
                row.insert("name", bytes_value(&datum.name));
                row.insert("current", bytes_value(&datum.current));
                row.insert(
                    "latest",
                    datum.latest.as_deref().map_or(Value::Null, bytes_value),
                );
                if withheld_column {
                    row.insert(
                        "withheld",
                        datum.withheld.as_deref().map_or(Value::Null, bytes_value),
                    );
                }
                row.insert("latest-status", Value::from(datum.latest_status));
                Value::Array(row)
            }));
            io.writeln_all(
                &[json_encode(
                    &Value::Array(list),
                    JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_INVALID_UTF8_SUBSTITUTE,
                )],
                OUTPUT_RAW,
            )?;
        } else {
            let mut table = io.create_table()?;
            let mut headers = vec!["Package", "Current", "Latest"];
            if withheld_column {
                headers.push("Withheld");
            }
            table.set_headers(headers);
            for datum in &display_data {
                let color = color(datum.latest_status);
                let mut row = vec![
                    format!(
                        "<fg={color}>{}</>",
                        OutputFormatter::escape(&text(&datum.name))
                    ),
                    text(&datum.current),
                    format!(
                        "<fg={color}>{}</>",
                        OutputFormatter::escape(&text(datum.latest.as_deref().unwrap_or_default()))
                    ),
                ];
                if withheld_column {
                    row.push(datum.withheld.as_deref().map_or_default(text));
                }
                table.add_row(Row::cells(row));
            }
            table.render()?;

            if withheld_column {
                io.comment(&["Versions in the \"Withheld\" column are published but too recent for \"asset_mapper.minimum_release_age\"."])?;
            }
        }

        Ok(if has_available_updates {
            FAILURE
        } else {
            SUCCESS
        })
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
