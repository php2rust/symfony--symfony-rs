//! Port of Symfony\Bundle\FrameworkBundle\Command\SecretsGenerateKeysCommand.php:
//! `secrets:generate-keys`, which generates the vault's keys, or new keys
//! with every secret sealed again (`--rotate`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Command/SecretsGenerateKeysCommand.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::exception::Result;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_option::{Shortcut, VALUE_NONE};
use symfony_console::output::output::OutputInterface;

use super::{Vault, error_style, same_vault, vault_error};

/// `SecretsGenerateKeysCommand::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\SecretsGenerateKeysCommand";

/// `final class SecretsGenerateKeysCommand extends Command`.
pub struct SecretsGenerateKeysCommand {
    vault: Vault,
    local_vault: Option<Vault>,
}

impl SecretsGenerateKeysCommand {
    /// `new SecretsGenerateKeysCommand($vault, $localVault)`.
    ///
    /// # Errors
    ///
    /// What configuring the command throws.
    pub fn command(vault: Vault, local_vault: Option<Vault>) -> Result<Command> {
        Command::with_handler(Self { vault, local_vault }, None)
    }
}

impl CommandHandler for SecretsGenerateKeysCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "secrets:generate-keys",
            Some("Generate new encryption keys"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.add_option(
            "local",
            Shortcut::One("l"),
            Some(VALUE_NONE),
            "Update the local vault.",
            Value::Null,
            SuggestedValues::None,
        )?;
        command.add_option(
            "rotate",
            Shortcut::One("r"),
            Some(VALUE_NONE),
            "Re-encrypt existing secrets with the newly generated keys.",
            Value::Null,
            SuggestedValues::None,
        )?;
        command.set_help(concat!(
            "The <info>%command.name%</info> command generates a new encryption key.\n",
            "\n",
            "    <info>%command.invocation%</info>\n",
            "\n",
            "If encryption keys already exist, the command must be called with\n",
            "the <info>--rotate</info> option in order to override those keys and re-encrypt\n",
            "existing secrets.\n",
            "\n",
            "    <info>%command.invocation% --rotate</info>",
        ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let local = input.get_option("local")?.is_truthy();
        let rotate = input.get_option("rotate")?.is_truthy();
        let mut io = error_style(input, output)?;
        let vault = if local {
            self.local_vault.clone()
        } else {
            Some(self.vault.clone())
        };

        let Some(vault) = vault else {
            io.error(&["The local vault is disabled."])?;

            return Ok(1);
        };
        let is_main = same_vault(&self.vault, Some(&vault));

        if !rotate {
            if vault.generate_keys(false).map_err(vault_error)? {
                io.success(&[&vault.get_last_message().unwrap_or_default()])?;

                if is_main {
                    io.caution(&["DO NOT COMMIT THE DECRYPTION KEY FOR THE PROD ENVIRONMENT⚠️"])?;
                }

                return Ok(0);
            }

            io.warning(&[&vault.get_last_message().unwrap_or_default()])?;

            return Ok(1);
        }

        let mut secrets = PhpArray::new();
        for (name, value) in vault.list(true).map_err(vault_error)?.iter() {
            if value.is_null() {
                io.error(&[&vault.get_last_message().unwrap_or_default()])?;

                return Ok(1);
            }

            secrets.insert(name.clone(), value.clone());
        }

        if !vault.rotate(&secrets).map_err(vault_error)? {
            io.warning(&[&vault.get_last_message().unwrap_or_default()])?;

            return Ok(1);
        }

        io.success(&[&vault.get_last_message().unwrap_or_default()])?;

        if !secrets.is_empty() {
            io.comment(&["Existing secrets have been rotated to the new keys."])?;
        }

        if is_main {
            io.caution(&["DO NOT COMMIT THE DECRYPTION KEY FOR THE PROD ENVIRONMENT⚠️"])?;
        }

        Ok(0)
    }
}
