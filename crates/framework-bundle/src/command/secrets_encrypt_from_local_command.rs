//! Port of Symfony\Bundle\FrameworkBundle\Command\SecretsEncryptFromLocalCommand.php:
//! `secrets:encrypt-from-local`, which seals into the vault the secrets
//! that the local vault overrides.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Command/SecretsEncryptFromLocalCommand.php

use php2rs_compatibility_tools::value::Value;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::exception::Result;
use symfony_console::input::input::Input;
use symfony_console::output::output::OutputInterface;

use super::{Vault, error_style, vault_error};

/// `SecretsEncryptFromLocalCommand::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\SecretsEncryptFromLocalCommand";

/// `final class SecretsEncryptFromLocalCommand extends Command`.
pub struct SecretsEncryptFromLocalCommand {
    vault: Vault,
    local_vault: Option<Vault>,
}

impl SecretsEncryptFromLocalCommand {
    /// `new SecretsEncryptFromLocalCommand($vault, $localVault)`.
    ///
    /// # Errors
    ///
    /// What configuring the command throws.
    pub fn command(vault: Vault, local_vault: Option<Vault>) -> Result<Command> {
        Command::with_handler(Self { vault, local_vault }, None)
    }
}

impl CommandHandler for SecretsEncryptFromLocalCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "secrets:encrypt-from-local",
            Some("Encrypt all local secrets to the vault"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.set_help(concat!(
            "The <info>%command.name%</info> command encrypts all locally overridden secrets to the vault.\n",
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
        let mut io = error_style(input, output)?;

        let Some(local_vault) = &self.local_vault else {
            io.error(&["The local vault is disabled."])?;

            return Ok(1);
        };

        for (name, value) in self.vault.list(true).map_err(vault_error)?.iter() {
            let name = String::from_utf8_lossy(&name.bytes()).into_owned();
            let Some(local_value) = local_vault.reveal(&name).map_err(vault_error)? else {
                continue;
            };

            if *value != Value::String(local_value.clone()) {
                self.vault
                    .seal(&name, local_value.as_bytes())
                    .map_err(vault_error)?;
                io.note(&[&self.vault.get_last_message().unwrap_or_default()])?;
            }
        }

        Ok(0)
    }
}
