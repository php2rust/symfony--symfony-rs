//! Port of Symfony\Bundle\FrameworkBundle\Command\SecretsSetCommand.php:
//! `secrets:set`, which seals a secret (typed, read from a file or STDIN,
//! or random) in the vault or the local vault.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Command/SecretsSetCommand.php

use std::io::Read as _;

use crypto_box::aead::OsRng;
use crypto_box::aead::rand_core::RngCore as _;
use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{Key, Value};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{OPTIONAL, REQUIRED};
use symfony_console::input::input_option::{Shortcut, VALUE_NONE, VALUE_OPTIONAL};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;

use super::secrets_reveal_command::names;
use super::{Vault, same_vault, text, vault_error};

/// `SecretsSetCommand::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\SecretsSetCommand";

/// `final class SecretsSetCommand extends Command`.
pub struct SecretsSetCommand {
    vault: Vault,
    local_vault: Option<Vault>,
}

impl SecretsSetCommand {
    /// `new SecretsSetCommand($vault, $localVault)`.
    ///
    /// # Errors
    ///
    /// What configuring the command throws.
    pub fn command(vault: Vault, local_vault: Option<Vault>) -> Result<Command> {
        Command::with_handler(Self { vault, local_vault }, None)
    }
}

/// `throw new \InvalidArgumentException($message)`.
fn invalid_argument(message: String) -> ConsoleError {
    ConsoleError::Thrown(Thrown::new("InvalidArgumentException", message, 0))
}

/// `strtr(substr(base64_encode(random_bytes($length)), 0, $length), '+/',
/// '-_')`.
fn random_value(length: usize) -> String {
    let mut bytes = vec![0; length];
    OsRng.fill_bytes(&mut bytes);
    php2rs_compatibility_tools::value::base64::encode(&bytes)
        .chars()
        .take(length)
        .map(|c| match c {
            '+' => '-',
            '/' => '_',
            c => c,
        })
        .collect()
}

/// Whether a path names a file this process can read (`is_readable()`).
fn is_readable(path: &std::path::Path) -> bool {
    std::fs::File::open(path).is_ok()
}

impl CommandHandler for SecretsSetCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "secrets:set",
            Some("Set a secret in the vault"),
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
        command.add_argument(
            "file",
            Some(OPTIONAL),
            "A file where to read the secret from or \"-\" for reading from STDIN",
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
        command.add_option(
            "random",
            Shortcut::One("r"),
            Some(VALUE_OPTIONAL),
            "Generate a random value.",
            Value::Bool(false),
            SuggestedValues::None,
        )?;
        command.set_help(concat!(
            "The <info>%command.name%</info> command stores a secret in the vault.\n",
            "\n",
            "    <info>%command.invocation% <name></info>\n",
            "\n",
            "To reference secrets in services.yaml or any other config\n",
            "files, use <info>\"%env(<name>)%\"</info>.\n",
            "\n",
            "By default, the secret value should be entered interactively.\n",
            "Alternatively, provide a file where to read the secret from:\n",
            "\n",
            "    <info>%command.invocation% <name> filename</info>\n",
            "\n",
            "Use \"-\" as a file name to read from STDIN:\n",
            "\n",
            "    <info>cat filename | %command.invocation% <name> -</info>\n",
            "\n",
            "Use <info>--local</info> to override secrets for local needs.",
        ));
        Ok(())
    }

    #[expect(clippy::too_many_lines, reason = "one method, as upstream's")]
    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let name = text(&input.get_argument("name")?);
        let local = input.get_option("local")?.is_truthy();
        // $input->getOption('random') ?? 16
        let random = match input.get_option("random")? {
            Value::Null => 16,
            value => php2rs_compatibility_tools::value::ops::to_int(&value),
        };
        let file = input.get_argument("file")?;
        let vault = if local {
            self.local_vault.clone()
        } else {
            Some(self.vault.clone())
        };

        let value = {
            let mut io = super::error_style(input, output)?;

            let Some(vault) = &vault else {
                io.error(&["The local vault is disabled."])?;

                return Ok(1);
            };

            if self
                .local_vault
                .as_ref()
                .is_some_and(|local_vault| same_vault(local_vault, Some(vault)))
                && !self
                    .vault
                    .list(false)
                    .map_err(vault_error)?
                    .contains_key(&Key::from_bytes(name.as_bytes()))
            {
                io.error(&[&format!(
                    "Secret \"{name}\" does not exist in the vault, you cannot override it locally."
                )])?;

                return Ok(1);
            }

            let value: Vec<u8> = if random > 0 {
                random_value(usize::try_from(random).unwrap_or_default()).into_bytes()
            } else if !file.is_truthy() {
                match io.ask_hidden("Please type the secret value", None)? {
                    Value::Null => {
                        io.warning(&["No value provided: using empty string"])?;
                        Vec::new()
                    }
                    value => text(&value).into_bytes(),
                }
            } else {
                let file = text(&file);
                if file == "-" {
                    let mut value = Vec::new();
                    std::io::stdin().read_to_end(&mut value).map_err(|e| {
                        ConsoleError::Thrown(Thrown::new(
                            "ErrorException",
                            format!("file_get_contents(php://stdin): Failed to open stream: {e}"),
                            0,
                        ))
                    })?;
                    value
                } else {
                    let path = php2rs_compatibility_tools::value::path::to_path(file.as_bytes())
                        .unwrap_or_default();
                    if !path.is_file() {
                        return Err(invalid_argument(format!("File not found: \"{file}\".")));
                    }
                    if !is_readable(&path) {
                        return Err(invalid_argument(format!(
                            "File is not readable: \"{file}\"."
                        )));
                    }
                    std::fs::read(&path).map_err(|e| {
                        ConsoleError::Thrown(Thrown::new(
                            "ErrorException",
                            format!("file_get_contents({file}): Failed to open stream: {e}"),
                            0,
                        ))
                    })?
                }
            };

            if vault.generate_keys(false).map_err(vault_error)? {
                io.success(&[&vault.get_last_message().unwrap_or_default()])?;

                if same_vault(&self.vault, Some(vault)) {
                    io.caution(&["DO NOT COMMIT THE DECRYPTION KEY FOR THE PROD ENVIRONMENT⚠️"])?;
                }
            }

            vault.seal(&name, &value).map_err(vault_error)?;

            io.success(&[&vault
                .get_last_message()
                .unwrap_or_else(|| "Secret was successfully stored in the vault.".to_owned())])?;

            value
        };

        if random > 0 {
            let value = String::from_utf8_lossy(&value).into_owned();
            if let Some((output, error_output)) = output.split_error_output() {
                error_output.write(" // The generated random value is: <comment>")?;
                output.write(&value)?;
                error_output.writeln("</comment>")?;
                SymfonyStyle::new(input, error_output)?.new_line(1)?;
            } else {
                output.write(" // The generated random value is: <comment>")?;
                output.write(&value)?;
                output.writeln("</comment>")?;
                SymfonyStyle::new(input, output)?.new_line(1)?;
            }
        }

        if let Some(vault) = &vault
            && same_vault(&self.vault, Some(vault))
            && let Some(local_vault) = &self.local_vault
            && local_vault.reveal(&name).map_err(vault_error)?.is_some()
        {
            super::error_style(input, output)?
                .comment(&["Note that this secret is overridden in the local vault."])?;
        }

        Ok(0)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if input.must_suggest_argument_values_for("name") {
            suggestions.suggest_values(&names(&self.vault));
        } else if input.must_suggest_argument_values_for("file") {
            suggestions.suggest_paths();
        }
        Ok(())
    }
}
