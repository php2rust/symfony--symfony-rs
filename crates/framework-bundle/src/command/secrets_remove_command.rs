//! Port of Symfony\Bundle\FrameworkBundle\Command\SecretsRemoveCommand.php:
//! `secrets:remove`, which removes a secret from the vault or the local
//! vault.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Command/SecretsRemoveCommand.php

use php2rs_compatibility_tools::value::Value;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::exception::Result;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::REQUIRED;
use symfony_console::input::input_option::{Shortcut, VALUE_NONE};
use symfony_console::output::output::OutputInterface;

use super::secrets_reveal_command::names;
use super::{Vault, error_style, same_vault, text, vault_error};

/// `SecretsRemoveCommand::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\SecretsRemoveCommand";

/// `final class SecretsRemoveCommand extends Command`.
pub struct SecretsRemoveCommand {
    vault: Vault,
    local_vault: Option<Vault>,
}

impl SecretsRemoveCommand {
    /// `new SecretsRemoveCommand($vault, $localVault)`.
    ///
    /// # Errors
    ///
    /// What configuring the command throws.
    pub fn command(vault: Vault, local_vault: Option<Vault>) -> Result<Command> {
        Command::with_handler(Self { vault, local_vault }, None)
    }
}

impl CommandHandler for SecretsRemoveCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "secrets:remove",
            Some("Remove a secret from the vault"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.add_argument(
            "name",
            Some(REQUIRED),
            "The name of the secret",
            Value::Null,
            SuggestedValues::None,
        )?;
        command.add_option(
            "local",
            Shortcut::One("l"),
            Some(VALUE_NONE),
            "Update the local vault.",
            Value::Null,
            SuggestedValues::None,
        )?;
        command.set_help(concat!(
            "The <info>%command.name%</info> command removes a secret from the vault.\n",
            "\n",
            "    <info>%command.invocation% <name></info>",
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
        let name = text(&input.get_argument("name")?);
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

        if vault.remove(&name).map_err(vault_error)? {
            io.success(&[&vault
                .get_last_message()
                .unwrap_or_else(|| "Secret was removed from the vault.".to_owned())])?;
        } else {
            io.comment(&[&vault
                .get_last_message()
                .unwrap_or_else(|| "Secret was not found in the vault.".to_owned())])?;
        }

        if same_vault(&self.vault, Some(&vault))
            && let Some(local_vault) = &self.local_vault
            && local_vault.reveal(&name).map_err(vault_error)?.is_some()
        {
            io.comment(&["Note that this secret is overridden in the local vault."])?;
        }

        Ok(0)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if !input.must_suggest_argument_values_for("name") {
            return Ok(());
        }

        let mut vault_keys = names(&self.vault);
        if input.input().get_option("local")?.is_truthy() {
            let Some(local_vault) = &self.local_vault else {
                return Ok(());
            };
            let local_keys = names(local_vault);
            vault_keys.retain(|key| local_keys.contains(key));
        }

        suggestions.suggest_values(&vault_keys);
        Ok(())
    }
}
