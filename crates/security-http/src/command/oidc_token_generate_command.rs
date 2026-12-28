//! Port of Symfony\Component\Security\Http\Command\OidcTokenGenerateCommand.php:
//! `security:oidc:generate-token`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Command/OidcTokenGenerateCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Thrown, Value};
use symfony_clock::PsrClockInterface;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler, SUCCESS};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::{CompletionSuggestions, Suggestion};
use symfony_console::exception::ConsoleError;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::REQUIRED;
use symfony_console::input::input_option::{Shortcut, VALUE_REQUIRED};
use symfony_console::output::output::OutputInterface;
use symfony_security_core::Error;

use crate::access_token::oidc::OidcTokenGenerator;

type Result<T, E = ConsoleError> = std::result::Result<T, E>;

/// What the generator threw, as the console reports it.
fn console_error(error: &Error) -> ConsoleError {
    let class = error.class.name();
    ConsoleError::Thrown(Thrown::new(
        class.trim_start_matches('\\'),
        error.message.as_str(),
        error.code,
    ))
}

fn invalid_argument(message: String) -> ConsoleError {
    ConsoleError::Thrown(Thrown::new("InvalidArgumentException", message, 0))
}

/// An option's string, or `None` for `null`.
fn string_option(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        other => other
            .to_php_string()
            .map(|s| s.to_string_lossy().into_owned()),
    }
}

/// `final class OidcTokenGenerateCommand`.
pub struct OidcTokenGenerateCommand {
    clock: Option<Arc<dyn PsrClockInterface>>,
    generators: Vec<(String, Arc<OidcTokenGenerator>)>,
    algorithms: Vec<(String, Vec<String>)>,
    issuers: Vec<(String, Vec<String>)>,
}

/// `$map[$key][] = $value`, keeping the keys in insertion order.
fn push_to(map: &mut Vec<(String, Vec<String>)>, key: &str, value: &str) {
    if let Some((_, values)) = map.iter_mut().find(|(k, _)| k == key) {
        values.push(value.to_owned());
    } else {
        map.push((key.to_owned(), vec![value.to_owned()]));
    }
}

impl OidcTokenGenerateCommand {
    /// `new OidcTokenGenerateCommand($clock)`, before it becomes a
    /// [`Command`] with [`Self::command`].
    pub fn new(clock: Option<Arc<dyn PsrClockInterface>>) -> Self {
        Self {
            clock,
            generators: Vec::new(),
            algorithms: Vec::new(),
            issuers: Vec::new(),
        }
    }

    /// `addGenerator($firewall, $oidcTokenGenerator, $algorithms,
    /// $issuers)`.
    pub fn add_generator(
        &mut self,
        firewall: &str,
        oidc_token_generator: Arc<OidcTokenGenerator>,
        algorithms: &[&str],
        issuers: &[&str],
    ) {
        if let Some((_, generator)) = self.generators.iter_mut().find(|(f, _)| f == firewall) {
            *generator = oidc_token_generator;
        } else {
            self.generators
                .push((firewall.to_owned(), oidc_token_generator));
        }
        for algorithm in algorithms {
            push_to(&mut self.algorithms, algorithm, firewall);
        }
        for issuer in issuers {
            push_to(&mut self.issuers, issuer, firewall);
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

    fn firewalls(&self) -> String {
        self.generators
            .iter()
            .map(|(firewall, _)| firewall.as_str())
            .collect::<Vec<_>>()
            .join("\", \"")
    }

    /// `getGenerator($firewall)`.
    fn get_generator(&self, firewall: Option<&str>) -> Result<Arc<OidcTokenGenerator>> {
        if self.generators.is_empty() {
            return Err(invalid_argument(
                "No OIDC token generator configured.".to_owned(),
            ));
        }

        if let Some(firewall) = firewall.filter(|f| !f.is_empty() && *f != "0") {
            return self
                .generators
                .iter()
                .find(|(f, _)| f == firewall)
                .map(|(_, generator)| Arc::clone(generator))
                .ok_or_else(|| {
                    invalid_argument(format!(
                        "Invalid firewall. Available firewalls: \"{}\".",
                        self.firewalls()
                    ))
                });
        }

        if let [(_, generator)] = self.generators.as_slice() {
            return Ok(Arc::clone(generator));
        }

        Err(invalid_argument(format!(
            "Please choose an firewall. Available firewalls: \"{}\".",
            self.firewalls()
        )))
    }

    /// `createNotBefore($notBefore)`: the timestamp of the date, relative
    /// to the clock's time (or `time()`).
    fn create_not_before(&self, not_before: &str) -> Result<i64> {
        let now = self
            .clock
            .as_ref()
            .map_or_else(php2rs_compatibility_tools::value::clock::time, |clock| {
                clock.now().get_timestamp()
            });
        match php2rs_compatibility_tools::value::dateparse::strtotime(not_before.as_bytes(), now) {
            Ok(Some(timestamp)) => Ok(timestamp),
            Ok(None) => Err(invalid_argument(format!(
                "The \"--not-before\" option must be a valid date, \"{not_before}\" given."
            ))),
            Err(unsupported) => Err(ConsoleError::Other {
                class: "NotPorted".to_owned(),
                message: format!("strtotime(): {unsupported:?}"),
            }),
        }
    }
}

/// The `?int $ttl` argument of `generate()`, from the option's string.
fn ttl_argument(value: &Value) -> Result<Option<i64>> {
    match value {
        Value::Null => Ok(None),
        Value::Int(i) => Ok(Some(*i)),
        other => {
            let text = string_option(other).unwrap_or_default();
            text.trim().parse().map(Some).map_err(|_| {
                ConsoleError::Thrown(Thrown::new(
                    "TypeError",
                    format!(
                        "Symfony\\Component\\Security\\Http\\AccessToken\\Oidc\\OidcTokenGenerator::generate(): Argument #4 ($ttl) must be of type ?int, {} given",
                        other.debug_type()
                    ),
                    0,
                ))
            })
        }
    }
}

impl CommandHandler for OidcTokenGenerateCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Security\\Http\\Command\\OidcTokenGenerateCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "security:oidc:generate-token",
            Some("Generate an OIDC token for a given user"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command
            .add_argument(
                "user-identifier",
                Some(REQUIRED),
                "User identifier",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "firewall",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                "Firewall",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "algorithm",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                "Algorithm name to use to sign",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "issuer",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                "Set the Issuer claim (iss)",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "ttl",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                "Set the Expiration Time claim (exp) (time to live in seconds)",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "not-before",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                "Set the Not Before claim (nbf)",
                Value::Null,
                SuggestedValues::None,
            )?;
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let generator =
            self.get_generator(string_option(&input.get_option("firewall")?).as_deref())?;
        let not_before = match string_option(&input.get_option("not-before")?) {
            Some(nbf) if !nbf.is_empty() && nbf != "0" => Some(self.create_not_before(&nbf)?),
            _ => None,
        };
        let token = generator
            .generate(
                &string_option(&input.get_argument("user-identifier")?).unwrap_or_default(),
                string_option(&input.get_option("algorithm")?).as_deref(),
                string_option(&input.get_option("issuer")?).as_deref(),
                ttl_argument(&input.get_option("ttl")?)?,
                not_before,
            )
            .map_err(|e| console_error(&e))?;

        output.writeln(&token)?;

        Ok(SUCCESS)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if input.must_suggest_option_values_for("firewall") {
            let firewalls: Vec<Value> = self
                .generators
                .iter()
                .map(|(firewall, _)| Value::from(firewall.as_str()))
                .collect();
            suggestions.suggest_values(&firewalls);
        }

        let describe = |firewalls: &[String]| {
            format!("Available firewalls: \"{}\".", firewalls.join("\", \""))
        };
        if input.must_suggest_option_values_for("algorithm") {
            for (algorithm, firewalls) in &self.algorithms {
                suggestions.suggest_value(&Value::Object(Arc::new(Suggestion::new(
                    algorithm.as_str(),
                    describe(firewalls),
                ))));
            }
        }

        if input.must_suggest_option_values_for("issuer") {
            for (issuer, firewalls) in &self.issuers {
                suggestions.suggest_value(&Value::Object(Arc::new(Suggestion::new(
                    issuer.as_str(),
                    describe(firewalls),
                ))));
            }
        }
        Ok(())
    }
}
