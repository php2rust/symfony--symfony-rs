//! Port of Symfony\Component\PasswordHasher\Command\UserPasswordHashCommand.php:
//! `security:hash-password`, hashes a password with the hasher of a user
//! class.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/password-hasher Command/UserPasswordHashCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::exception::ConsoleError;
use symfony_console::helper::table::Row;
use symfony_console::helper::table_cell::Cell;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::OPTIONAL;
use symfony_console::input::input_option::{Shortcut, VALUE_NONE};
use symfony_console::output::output::OutputInterface;
use symfony_console::question::question::Question;
use symfony_console::style::symfony_style::SymfonyStyle;

use crate::hasher::password_hasher_factory_interface::{
    HasherSubject, PasswordHasherFactoryInterface,
};
use crate::php::argon2::random_bytes;
use crate::php::hash::base64_encode;

type Result<T, E = ConsoleError> = std::result::Result<T, E>;

const HELP: &str = include_str!("user_password_hash_command_help.txt");

/// A password hasher exception, as the console reports it.
fn hasher_error(error: &crate::Error) -> ConsoleError {
    ConsoleError::Other {
        class: error.class().name().to_owned(),
        message: error.message().to_owned(),
    }
}

/// `class UserPasswordHashCommand extends Command`.
pub struct UserPasswordHashCommand {
    hasher_factory: Arc<dyn PasswordHasherFactoryInterface>,
    user_classes: Vec<String>,
}

impl UserPasswordHashCommand {
    /// `new UserPasswordHashCommand($hasherFactory, $userClasses)`, before
    /// it becomes a [`Command`] with [`Self::command`].
    pub fn new(
        hasher_factory: Arc<dyn PasswordHasherFactoryInterface>,
        user_classes: Vec<String>,
    ) -> Self {
        Self {
            hasher_factory,
            user_classes,
        }
    }

    /// The command.
    ///
    /// # Errors
    ///
    /// What `configure()` throws.
    pub fn command(self) -> Result<Command> {
        Command::with_handler(self, None)
    }

    /// `createPasswordQuestion()`: the question to ask the user for the
    /// password to be hashed.
    fn create_password_question() -> Result<Question> {
        let mut password_question =
            Question::new("Type in your password to be hashed", Value::Null);
        password_question
            .set_validator(Some(Arc::new(|value: Value| {
                let text = value.to_php_string().unwrap_or_default();
                if text
                    .to_string_lossy()
                    .trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
                    .is_empty()
                {
                    return Err(ConsoleError::InvalidArgument(
                        "The password must not be empty.".to_owned(),
                    ));
                }

                Ok(value)
            })))
            .set_hidden(true)?
            .set_max_attempts(Some(20))?;

        Ok(password_question)
    }

    /// `generateSalt()`.
    fn generate_salt() -> Result<String> {
        let bytes = random_bytes::<30>().map_err(|e| hasher_error(&e))?;
        Ok(base64_encode(&bytes))
    }

    /// `getUserClass($input, $io)`.
    fn get_user_class(
        &self,
        user_class: Option<String>,
        io: &mut SymfonyStyle<'_>,
    ) -> Result<String> {
        if let Some(user_class) = user_class {
            return Ok(user_class);
        }

        let Some(first) = self.user_classes.first() else {
            return Err(ConsoleError::Runtime(
                "There are no configured password hashers for the \"security\" extension."
                    .to_owned(),
            ));
        };

        if !io.input().is_interactive() || 1 == self.user_classes.len() {
            return Ok(first.clone());
        }

        let mut user_classes = self.user_classes.clone();
        // natcasesort() keeps equal values in their order.
        user_classes.sort_by(|a, b| {
            php2rs_compatibility_tools::value::string::strnatcasecmp(a.as_bytes(), b.as_bytes())
        });
        let default = Value::from(user_classes[0].as_str());

        let choice = io.choice(
            "For which user class would you like to hash a password?",
            PhpArray::list(user_classes.iter().map(|c| Value::from(c.as_str()))),
            default,
            false,
        )?;
        Ok(choice
            .to_php_string()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned())
    }
}

/// `fgets($stream ?? \STDIN)`, without the line's end.
fn read_line(input: &Input) -> Result<String> {
    let mut line = Vec::new();
    if let Some(stream) = input.get_stream() {
        while let Some(byte) = stream.fread(1)? {
            if byte.is_empty() {
                break;
            }
            line.extend_from_slice(&byte);
            if byte == b"\n" {
                break;
            }
        }
    } else {
        let mut text = String::new();
        std::io::stdin()
            .read_line(&mut text)
            .map_err(|e| ConsoleError::Runtime(e.to_string()))?;
        line = text.into_bytes();
    }
    // rtrim(..., "\r\n")
    while line.last().is_some_and(|b| *b == b'\r' || *b == b'\n') {
        line.pop();
    }
    Ok(String::from_utf8_lossy(&line).into_owned())
}

/// A string argument, or `None` for null.
fn string_argument(input: &Input, name: &str) -> Result<Option<String>> {
    Ok(match input.get_argument(name)? {
        Value::Null => None,
        value => Some(
            value
                .to_php_string()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
        ),
    })
}

impl CommandHandler for UserPasswordHashCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\PasswordHasher\\Command\\UserPasswordHashCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "security:hash-password",
            Some("Hash a user password"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command
            .add_argument(
                "password",
                Some(OPTIONAL),
                "The plain password to hash.",
                Value::Null,
                SuggestedValues::default(),
            )?
            .add_argument(
                "user-class",
                Some(OPTIONAL),
                "The User entity class path associated with the hasher used to hash the password.",
                Value::Null,
                SuggestedValues::default(),
            )?
            .add_option(
                "empty-salt",
                Shortcut::None,
                Some(VALUE_NONE),
                "Do not generate a salt or let the hasher generate one.",
                Value::Null,
                SuggestedValues::default(),
            )?
            .set_help(HELP);
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let interactive = input.is_interactive();
        let mut password = string_argument(input, "password")?;
        let read_from_stream = password.as_deref() == Some("-");
        if read_from_stream {
            password = Some(read_line(input)?);
        }
        let user_class = string_argument(input, "user-class")?;
        let mut empty_salt = input.get_option("empty-salt")?.is_truthy();

        let mut styles = SymfonyStyle::with_error_style(input, output)?;

        if interactive {
            styles.error_io().title("Symfony Password Hash Utility")?;
        } else {
            styles.error_io().new_line(1)?;
        }

        let password_given = password
            .as_deref()
            .is_some_and(|p| !p.is_empty() && p != "0");
        if !read_from_stream && password_given && interactive {
            styles.error_io().warning(&[
                "Passing the password as a command argument exposes it to shell history and the process list (ps, /proc/<pid>/cmdline, container audit logs); prefer the interactive prompt or pass \"-\" to read it from stdin.",
            ])?;
        }

        let user_class = self.get_user_class(user_class, styles.io())?;

        let hasher = self
            .hasher_factory
            .get_password_hasher(HasherSubject::name(&user_class))
            .map_err(|e| hasher_error(&e))?;
        let saltless_without_empty_salt = !empty_salt && !hasher.is_legacy();

        if saltless_without_empty_salt {
            empty_salt = true;
        }

        let password = if password_given {
            password.unwrap_or_default()
        } else {
            if !interactive {
                styles
                    .error_io()
                    .error(&["The password must not be empty."])?;

                return Ok(1);
            }
            let password_question = Self::create_password_question()?;
            styles
                .error_io()
                .ask_question(&password_question)?
                .to_php_string()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        };

        let mut salt = None;

        if interactive && !empty_salt {
            empty_salt = true;

            let note = format!(
                "The command will take care of generating a salt for you. Be aware that some hashers advise to let them generate their own salt. If you're using one of those hashers, please answer 'no' to the question below. {}Provide the 'empty-salt' option in order to let the hasher handle the generation itself.",
                "\n"
            );
            styles.error_io().note(&[&note])?;

            if styles
                .error_io()
                .confirm("Confirm salt generation ?", true)?
            {
                salt = Some(Self::generate_salt()?);
                empty_salt = false;
            }
        } else if !empty_salt {
            salt = Some(Self::generate_salt()?);
        }

        let hashed_password = hasher
            .hash(&password, salt.as_deref())
            .map_err(|e| hasher_error(&e))?;

        let mut rows = vec![
            Row::cells(["Hasher used", hasher.class_name()]),
            Row::cells(["Password hash", hashed_password.as_str()]),
        ];
        if !empty_salt {
            rows.push(Row::cells([
                "Generated salt",
                salt.as_deref().unwrap_or_default(),
            ]));
        }
        styles
            .io()
            .table(vec![Cell::from("Key"), Cell::from("Value")], rows)?;

        if !empty_salt {
            let note = format!(
                "Make sure that your salt storage field fits the salt length: {} chars",
                salt.as_deref().map_or(0, str::len)
            );
            styles.error_io().note(&[&note])?;
        } else if saltless_without_empty_salt {
            styles
                .error_io()
                .note(&["Self-salting hasher used: the hasher generated its own built-in salt."])?;
        }

        styles.error_io().success(&["Password hashing succeeded"])?;

        Ok(0)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if input.must_suggest_argument_values_for("user-class") {
            let classes: Vec<Value> = self
                .user_classes
                .iter()
                .map(|class| Value::from(class.as_str()))
                .collect();
            suggestions.suggest_values(&classes);
        }
        Ok(())
    }
}
