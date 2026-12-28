//! Port of Symfony\Component\Translation\Command\TranslationLintCommand.php:
//! `lint:translations`, which translates every message of the locales'
//! catalogues and lists the ones that throw a translation exception (an
//! ICU message that does not parse).
//!
//! Behind the `console` feature. The translator is a
//! [`TranslatorBag`] (`TranslatorInterface&TranslatorBagInterface`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Command/TranslationLintCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_console::ConsoleError;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::formatter::output_formatter::OutputFormatter;
use symfony_console::helper::table::Row;
use symfony_console::helper::table_cell::Cell;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_option::{Shortcut, VALUE_IS_ARRAY, VALUE_REQUIRED};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;

use crate::data_collector_translator::TranslatorBag;

type Result<T, E = ConsoleError> = std::result::Result<T, E>;

/// The class name.
pub const CLASS: &str = "Symfony\\Component\\Translation\\Command\\TranslationLintCommand";

/// The namespace of the classes that implement the component's
/// `ExceptionInterface`.
const EXCEPTION_NAMESPACE: &str = "Symfony\\Component\\Translation\\Exception\\";

/// `TranslationLintCommand`.
pub struct TranslationLintCommand {
    translator: Arc<dyn TranslatorBag>,
    enabled_locales: Vec<String>,
}

impl TranslationLintCommand {
    /// `new TranslationLintCommand($translator, $enabledLocales)`.
    pub fn command(
        translator: Arc<dyn TranslatorBag>,
        enabled_locales: &[&str],
    ) -> Result<Command> {
        Command::with_handler(
            Self {
                translator,
                // array_filter($enabledLocales)
                enabled_locales: enabled_locales
                    .iter()
                    .filter(|l| !l.is_empty() && **l != "0")
                    .map(|l| (*l).to_owned())
                    .collect(),
            },
            None,
        )
    }

    fn locales_value(&self) -> Value {
        Value::Array(PhpArray::list(
            self.enabled_locales
                .iter()
                .map(|l| Value::string(l.as_str())),
        ))
    }
}

impl CommandHandler for TranslationLintCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "lint:translations",
            Some("Lint translations files syntax and outputs encountered errors"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.add_option(
            "locale",
            Shortcut::None,
            Some(VALUE_REQUIRED | VALUE_IS_ARRAY),
            "Specify the locales to lint.",
            self.locales_value(),
            SuggestedValues::None,
        )?;
        command.set_help(concat!(
            "The <info>%command.name%</> command lint translations.\n",
            "\n",
            "  <info>%command.invocation%</>",
        ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let locales: Vec<String> = match input.get_option("locale")? {
            Value::Array(array) => array.values().map(text).collect(),
            _ => Vec::new(),
        };
        let mut io = SymfonyStyle::new(input, output)?;

        // $errors[$locale][$domain][$id] = $e, in insertion order.
        let mut errors: Ordered<Ordered<Ordered<String>>> = Vec::new();
        let mut domains_by_locales: Vec<(String, Vec<String>)> = Vec::new();

        for locale in locales {
            let catalogue = self
                .translator
                .get_catalogue(Some(&locale))
                .map_err(ConsoleError::Thrown)?;
            let catalogue_locale = catalogue.get_locale().to_string_lossy().into_owned();
            let domains: Vec<String> = catalogue.get_domains().values().map(text).collect();
            for domain in &domains {
                for (id, _) in catalogue.all(Some(domain.as_bytes())).iter() {
                    let id = match id {
                        Key::Int(i) => i.to_string(),
                        Key::Str(s) => s.to_string_lossy().into_owned(),
                    };
                    let result = self.translator.trans(
                        Some(id.as_bytes()),
                        &PhpArray::new(),
                        Some(domain),
                        Some(&catalogue_locale),
                    );
                    match result {
                        Ok(_) => {}
                        Err(e) if e.class.starts_with(EXCEPTION_NAMESPACE) => {
                            let message = e.message.to_string_lossy().into_owned();
                            entry(entry(&mut errors, &locale), domain).push((id, message));
                        }
                        Err(e) => return Err(ConsoleError::Thrown(e)),
                    }
                }
            }
            match domains_by_locales.iter_mut().find(|(l, _)| *l == locale) {
                Some((_, d)) => *d = domains,
                None => domains_by_locales.push((locale, domains)),
            }
        }

        if domains_by_locales.is_empty() {
            io.error(&["No translation files were found."])?;
            return Ok(0);
        }

        let rows = domains_by_locales
            .iter()
            .map(|(locale, domains)| {
                let valid = if errors.iter().any(|(l, _)| l == locale) {
                    "<error>No</>"
                } else {
                    "<info>Yes</>"
                };
                Row::cells([
                    OutputFormatter::escape(locale),
                    OutputFormatter::escape(&domains.join(", ")),
                    valid.to_owned(),
                ])
            })
            .collect();
        io.table(
            vec![
                Cell::from("Locale"),
                Cell::from("Domains"),
                Cell::from("Valid?"),
            ],
            rows,
        )?;

        if !errors.is_empty() {
            for (locale, domains) in &errors {
                for (domain, domain_errors) in domains {
                    io.section(&format!(
                        "Errors for locale \"{}\" and domain \"{}\"",
                        OutputFormatter::escape(locale),
                        OutputFormatter::escape(domain)
                    ))?;
                    for (id, message) in domain_errors {
                        io.text(&[&format!(
                            "Translation key \"{}\" is invalid:",
                            OutputFormatter::escape(id)
                        )])?;
                        io.error(&[message])?;
                    }
                }
            }
            return Ok(1);
        }

        io.success(&["All translations are valid."])?;
        Ok(0)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if input.must_suggest_option_values_for("locale") {
            let values: Vec<Value> = self
                .enabled_locales
                .iter()
                .map(|l| Value::string(l.as_str()))
                .collect();
            suggestions.suggest_values(&values);
        }
        Ok(())
    }
}

/// A PHP array with string keys, in insertion order.
type Ordered<T> = Vec<(String, T)>;

/// `$array[$key]`, made empty when missing.
fn entry<'a, T: Default>(list: &'a mut Ordered<T>, key: &str) -> &'a mut T {
    let at = list.iter().position(|(k, _)| k == key).unwrap_or_else(|| {
        list.push((key.to_owned(), T::default()));
        list.len() - 1
    });
    &mut list[at].1
}

/// A value as text.
fn text(value: &Value) -> String {
    value
        .to_php_string()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
