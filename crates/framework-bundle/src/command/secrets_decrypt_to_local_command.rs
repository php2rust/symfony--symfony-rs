//! Port of Symfony\Bundle\FrameworkBundle\Command\SecretsDecryptToLocalCommand.php:
//! `secrets:decrypt-to-local`, which copies every secret of the vault into
//! the local vault.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Command/SecretsDecryptToLocalCommand.php

use php2rs_compatibility_tools::value::Value;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::exception::Result;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_option::{Shortcut, VALUE_NONE};
use symfony_console::output::output::OutputInterface;

use super::{Vault, error_style, vault_error};

/// `SecretsDecryptToLocalCommand::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\SecretsDecryptToLocalCommand";

/// `final class SecretsDecryptToLocalCommand extends Command`.
pub struct SecretsDecryptToLocalCommand {
    vault: Vault,
    local_vault: Option<Vault>,
}

impl SecretsDecryptToLocalCommand {
    /// `new SecretsDecryptToLocalCommand($vault, $localVault)`.
    ///
    /// # Errors
    ///
    /// What configuring the command throws.
    pub fn command(vault: Vault, local_vault: Option<Vault>) -> Result<Command> {
        Command::with_handler(Self { vault, local_vault }, None)
    }
}

impl CommandHandler for SecretsDecryptToLocalCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "secrets:decrypt-to-local",
            Some("Decrypt all secrets and stores them in the local vault"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.add_option(
            "force",
            Shortcut::One("f"),
            Some(VALUE_NONE),
            "Force overriding of secrets that already exist in the local vault",
            Value::Null,
            SuggestedValues::None,
        )?;
        command.set_help(concat!(
            "The <info>%command.name%</info> command decrypts all secrets and copies them in the local vault.\n",
            "\n",
            "    <info>%command.invocation%</info>\n",
            "\n",
            "When the <info>--force</info> option is provided, secrets that already exist in the local vault are overridden.\n",
            "\n",
            "    <info>%command.invocation% --force</info>",
        ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let force = input.get_option("force")?.is_truthy();
        let mut io = error_style(input, output)?;

        let Some(local_vault) = &self.local_vault else {
            io.error(&["The local vault is disabled."])?;

            return Ok(1);
        };

        let mut secrets = self.vault.list(true).map_err(vault_error)?;

        let count = secrets.len();
        io.comment(&[&format!(
            "{count} secret{} found in the vault.",
            if count == 1 { "" } else { "s" }
        )])?;

        let mut skipped = 0;
        if !force {
            for (k, _) in local_vault.list(false).map_err(vault_error)?.iter() {
                // isset($secrets[$k])
                if secrets.get(k).is_some_and(|v| !v.is_null()) {
                    skipped += 1;
                    secrets.remove(k);
                }
            }
        }

        if skipped > 0 {
            io.warning(&[
                &format!(
                    "{skipped} secret{} already overridden in the local vault and will be skipped.",
                    if skipped == 1 { " is" } else { "s are" }
                ),
                "Use the --force flag to override these.",
            ])?;
        }

        let mut had_errors = false;
        for (k, v) in secrets.iter() {
            let name = String::from_utf8_lossy(&k.bytes()).into_owned();
            let Value::String(value) = v else {
                let message = self.vault.get_last_message().unwrap_or_else(|| {
                    format!("Secret \"{name}\" has been skipped as there was an error reading it.")
                });
                io.error(&[&message])?;
                had_errors = true;
                continue;
            };

            local_vault
                .seal(&name, value.as_bytes())
                .map_err(vault_error)?;
            io.note(&[&local_vault.get_last_message().unwrap_or_default()])?;
        }

        if had_errors {
            return Ok(1);
        }

        Ok(0)
    }
}
