//! Port of Symfony\Bundle\FrameworkBundle\Command\SecretsRevealCommand.php:
//! `secrets:reveal`, which prints a secret's value (the local vault's
//! first).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Command/SecretsRevealCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler, INVALID, SUCCESS};
use symfony_console::exception::Result;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::REQUIRED;
use symfony_console::output::output::{OUTPUT_RAW, OutputInterface};

use super::{Vault, error_style, text, vault_error};

/// `SecretsRevealCommand::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\SecretsRevealCommand";

/// `final class SecretsRevealCommand extends Command`.
pub struct SecretsRevealCommand {
    vault: Vault,
    local_vault: Option<Vault>,
}

impl SecretsRevealCommand {
    /// `new SecretsRevealCommand($vault, $localVault)`.
    ///
    /// # Errors
    ///
    /// What configuring the command throws.
    pub fn command(vault: Vault, local_vault: Option<Vault>) -> Result<Command> {
        Command::with_handler(Self { vault, local_vault }, None)
    }
}

/// `array_keys($vault->list())`: no names when listing fails.
pub(super) fn names(vault: &Vault) -> Vec<Value> {
    vault.list(false).map_or_else(
        |_| Vec::new(),
        |list| list.keys().map(Key::to_value).collect(),
    )
}

impl CommandHandler for SecretsRevealCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "secrets:reveal",
            Some("Reveal the value of a secret"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        let vault = Arc::clone(&self.vault);
        command.add_argument(
            "name",
            Some(REQUIRED),
            "The name of the secret to reveal",
            Value::Null,
            SuggestedValues::Closure(Arc::new(move |_, _| {
                Value::Array(PhpArray::list(names(&vault)))
            })),
        )?;
        command.set_help(concat!(
            "The <info>%command.name%</info> command reveals a stored secret.\n",
            "\n",
            "    <info>%command.invocation%</info>",
        ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let name = text(&input.get_argument("name")?);
        let mut io = error_style(input, output)?;

        let secrets = self.vault.list(true).map_err(vault_error)?;
        let local_secrets = match &self.local_vault {
            Some(local_vault) => Some(local_vault.list(true).map_err(vault_error)?),
            None => None,
        };

        let key = Key::from_bytes(name.as_bytes());
        if let Some(value) = local_secrets.as_ref().and_then(|local| local.get(&key)) {
            io.writeln_all(&[text(value)], OUTPUT_RAW)?;
        } else {
            match secrets.get(&key) {
                None => {
                    io.error(&[&format!("The secret \"{name}\" does not exist.")])?;

                    return Ok(INVALID);
                }
                Some(Value::Null) => {
                    io.error(&[&format!("The secret \"{name}\" could not be decrypted.")])?;

                    return Ok(INVALID);
                }
                Some(value) => io.writeln_all(&[text(value)], OUTPUT_RAW)?,
            }
        }

        Ok(SUCCESS)
    }
}
