//! Port of Symfony\Bundle\FrameworkBundle\Command\SecretsListCommand.php:
//! `secrets:list`, a table of the secrets (and their values with
//! `--reveal`), with the local vault's values beside them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Command/SecretsListCommand.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::exception::Result;
use symfony_console::formatter::output_formatter::OutputFormatter;
use symfony_console::helper::command_invocation::{Invoked, format_escaped};
use symfony_console::helper::dumper::Dumper;
use symfony_console::helper::table::Row;
use symfony_console::helper::table_cell::Cell;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_option::{Shortcut, VALUE_NONE};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;

use super::{Vault, error_style, vault_error};

/// `SecretsListCommand::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\SecretsListCommand";

/// `final class SecretsListCommand extends Command`.
pub struct SecretsListCommand {
    vault: Vault,
    local_vault: Option<Vault>,
}

impl SecretsListCommand {
    /// `new SecretsListCommand($vault, $localVault)`.
    ///
    /// # Errors
    ///
    /// What configuring the command throws.
    pub fn command(vault: Vault, local_vault: Option<Vault>) -> Result<Command> {
        Command::with_handler(Self { vault, local_vault }, None)
    }
}

impl CommandHandler for SecretsListCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "secrets:list",
            Some("List all secrets"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.add_option(
            "reveal",
            Shortcut::One("r"),
            Some(VALUE_NONE),
            "Display decrypted values alongside names",
            Value::Null,
            SuggestedValues::None,
        )?;
        command.set_help(concat!(
            "The <info>%command.name%</info> command list all stored secrets.\n",
            "\n",
            "    <info>%command.invocation%</info>\n",
            "\n",
            "When the option <info>--reveal</info> is provided, the decrypted secrets are also displayed.\n",
            "\n",
            "    <info>%command.invocation% --reveal</info>",
        ));
        Ok(())
    }

    fn execute(
        &mut self,
        command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let reveal = input.get_option("reveal")?.is_truthy();
        let mut dumper = Dumper::new(output);
        let mut dump = |v: &Value| {
            if v.is_null() {
                "******".to_owned()
            } else {
                OutputFormatter::escape(&dumper.dump(v))
            }
        };

        let mut rows: Vec<(Key, Vec<String>)> = Vec::new();
        let has_local = self.local_vault.is_some();
        {
            let mut io = error_style(input, output)?;

            io.comment(&[
                "Use <info>\"%env(<name>)%\"</info> to reference a secret in a config file.",
            ])?;

            if !reveal {
                io.comment(&[&format!(
                    "To reveal the secrets run <info>{} --reveal</info>",
                    format_escaped(Invoked::Command(command), None)
                )])?;
            }

            let secrets = self.vault.list(reveal).map_err(vault_error)?;
            let local_secrets = match &self.local_vault {
                Some(local_vault) => Some(local_vault.list(reveal).map_err(vault_error)?),
                None => None,
            };

            for (name, value) in secrets.iter() {
                let cells = vec![
                    String::from_utf8_lossy(&name.bytes()).into_owned(),
                    dump(value),
                ];
                match rows.iter_mut().find(|(k, _)| k == name) {
                    Some(row) => row.1 = cells,
                    None => rows.push((name.clone(), cells)),
                }
            }

            if let Some(message) = self.vault.get_last_message() {
                io.comment(&[&message])?;
            }

            for (name, value) in local_secrets.iter().flat_map(PhpArray::iter) {
                if let Some((_, cells)) = rows.iter_mut().find(|(k, _)| k == name) {
                    cells.push(dump(value));
                }
            }

            if let Some(message) = self
                .local_vault
                .as_ref()
                .and_then(|local_vault| local_vault.get_last_message())
            {
                io.comment(&[&message])?;
            }
        }

        let mut headers = vec![Cell::from("Secret"), Cell::from("Value")];
        if has_local {
            headers.push(Cell::from("Local Value"));
        }
        SymfonyStyle::new(input, output)?.table(
            headers,
            rows.into_iter()
                .map(|(_, cells)| Row::cells(cells))
                .collect(),
        )?;

        error_style(input, output)?.comment(&[&format!(
            "Local values override secret values.\nUse <info>{} --local</info> to define them.",
            format_escaped(Invoked::Name("secrets:set"), None)
        )])?;

        Ok(0)
    }
}
