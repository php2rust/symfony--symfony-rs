//! Port of Symfony\Component\Translation\Command\TranslationPushCommand.php:
//! `translation:push`, which sends the local translations that a provider
//! does not have (or, with `--force`, all of them) to the provider, and
//! with `--delete-missing` deletes the provider's translations that are
//! not local.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Command/TranslationPushCommand.php

use std::path::Path;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_console::ConsoleError;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{InputArgument, OPTIONAL, REQUIRED};
use symfony_console::input::input_option::{
    InputOption, Shortcut, VALUE_IS_ARRAY, VALUE_NONE, VALUE_REQUIRED,
};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;

use super::translation_pull_command::{filter_locales, list, provider, scheme, strings, thrown};
use super::translation_trait::read_local_translations;
use crate::provider::TranslationProviderCollection;
use crate::reader::TranslationReaderInterface;
use crate::translator_bag::{TranslatorBag, TranslatorBagInterface};

/// `Command::FAILURE`.
const FAILURE: i64 = 1;

type Result<T, E = ConsoleError> = std::result::Result<T, E>;

/// The class name.
pub const CLASS: &str = "Symfony\\Component\\Translation\\Command\\TranslationPushCommand";

/// `final class TranslationPushCommand extends Command`.
pub struct TranslationPushCommand {
    providers: TranslationProviderCollection,
    reader: Arc<dyn TranslationReaderInterface>,
    trans_paths: Vec<String>,
    enabled_locales: Vec<String>,
}

impl TranslationPushCommand {
    /// `new TranslationPushCommand($providers, $reader, $transPaths,
    /// $enabledLocales)`.
    pub fn command(
        providers: TranslationProviderCollection,
        reader: Arc<dyn TranslationReaderInterface>,
        trans_paths: Vec<String>,
        enabled_locales: &[&str],
    ) -> Result<Command> {
        Command::with_handler(
            Self {
                providers,
                reader,
                trans_paths,
                enabled_locales: filter_locales(enabled_locales),
            },
            None,
        )
    }
}

impl CommandHandler for TranslationPushCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "translation:push",
            Some("Push translations to a given provider."),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        let keys = self.providers.keys();
        let default_provider = match keys.as_slice() {
            [key] => Some(Value::from(key.clone())),
            _ => None,
        };
        let option = |name: &str, mode: i64, description: &str, default: Value| {
            InputOption::new(
                name,
                Shortcut::None,
                Some(mode),
                description,
                default,
                SuggestedValues::None,
            )
            .map(Into::into)
        };

        command.set_definition_items(vec![
            InputArgument::new(
                "provider",
                Some(if default_provider.is_some() { OPTIONAL } else { REQUIRED }),
                "The provider to push translations to.",
                default_provider.unwrap_or(Value::Null),
                SuggestedValues::None,
            )?
            .into(),
            option(
                "force",
                VALUE_NONE,
                "Override existing translations with local ones (it will delete not synchronized messages).",
                Value::Null,
            )?,
            option(
                "delete-missing",
                VALUE_NONE,
                "Delete translations available on provider but not locally.",
                Value::Null,
            )?,
            option(
                "domains",
                VALUE_REQUIRED | VALUE_IS_ARRAY,
                "Specify the domains to push.",
                Value::Null,
            )?,
            option(
                "locales",
                VALUE_REQUIRED | VALUE_IS_ARRAY,
                "Specify the locales to push.",
                Value::Array(list(&self.enabled_locales)),
            )?,
        ])?;
        command.set_help(concat!(
            "The <info>%command.name%</> command pushes translations to the given provider. Only new\n",
            "translations are pushed, existing ones are not overwritten.\n",
            "\n",
            "You can overwrite existing translations by using the <info>--force</> flag:\n",
            "\n",
            "  <info>%command.invocation% --force provider</>\n",
            "\n",
            "You can delete provider translations which are not present locally by using the <info>--delete-missing</> flag:\n",
            "\n",
            "  <info>%command.invocation% --delete-missing provider</>\n",
            "\n",
            "Full example:\n",
            "\n",
            "  <info>%command.invocation% provider --force --delete-missing --domains=messages --domains=validators --locales=en</>\n",
            "\n",
            "This command pushes all translations associated with the <info>messages</> and <info>validators</> domains for the <info>en</> locale.\n",
            "Provider translations for the specified domains and locale are deleted if they're not present locally and overwritten if it's the case.\n",
            "Provider translations for others domains and locales are ignored.\n",
        ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let provider = provider(&self.providers, &input.get_argument("provider")?)?;

        if self.enabled_locales.is_empty() {
            return Err(ConsoleError::InvalidArgument(format!(
                "You must define \"framework.enabled_locales\" or \"framework.translator.providers.{}.locales\" config key in order to work with translation providers.",
                scheme(provider.as_ref())
            )));
        }

        let mut domains = strings(&input.get_option("domains")?);
        let locales = strings(&input.get_option("locales")?);
        let force = input.get_option("force")?.is_truthy();
        let delete_missing = input.get_option("delete-missing")?.is_truthy();
        let mut io = SymfonyStyle::new(input, output)?;

        if delete_missing && !self.trans_paths.iter().any(|path| Path::new(path).is_dir()) {
            io.error(&[
                "Cannot delete missing translations because no local translation directory exists.",
            ])?;

            return Ok(FAILURE);
        }

        if domains.is_empty()
            && let Some(provider_domains) = provider.filtering_domains()
        {
            domains = strings(&Value::Array(provider_domains));
        }

        // Reading local translations must be done after retrieving the domains from the provider
        // in order to manage only translations from configured domains
        let local_translations =
            read_local_translations(self.reader.as_ref(), &locales, &domains, &self.trans_paths)
                .map_err(thrown)?;

        if domains.is_empty() {
            domains = get_domains_from_translator_bag(&local_translations);
        }

        if !delete_missing && force {
            provider
                .write(&local_translations)
                .map_err(ConsoleError::Thrown)?;

            io.success(&[&format!(
                "All local translations has been sent to \"{}\" (for \"{}\" locale(s), and \"{}\" domain(s)).",
                scheme(provider.as_ref()),
                locales.join(", "),
                domains.join(", "),
            )])?;

            return Ok(0);
        }

        let mut provider_translations = provider
            .read(&list(&domains), &list(&locales))
            .map_err(ConsoleError::Thrown)?;

        if delete_missing {
            provider
                .delete(
                    &provider_translations
                        .diff(&local_translations)
                        .map_err(thrown)?,
                )
                .map_err(ConsoleError::Thrown)?;

            io.success(&[&format!(
                "Missing translations on \"{}\" has been deleted (for \"{}\" locale(s), and \"{}\" domain(s)).",
                scheme(provider.as_ref()),
                locales.join(", "),
                domains.join(", "),
            )])?;

            // Read provider translations again, after missing translations deletion,
            // to avoid push freshly deleted translations.
            provider_translations = provider
                .read(&list(&domains), &list(&locales))
                .map_err(ConsoleError::Thrown)?;
        }

        let translations_to_write = local_translations
            .diff(provider_translations.as_ref())
            .map_err(thrown)?;

        if force {
            translations_to_write
                .add_bag(
                    &local_translations
                        .intersect(provider_translations.as_ref())
                        .map_err(thrown)?,
                )
                .map_err(thrown)?;
        }

        provider
            .write(&translations_to_write)
            .map_err(ConsoleError::Thrown)?;

        io.success(&[&format!(
            "{} local translations has been sent to \"{}\" (for \"{}\" locale(s), and \"{}\" domain(s)).",
            if force { "All" } else { "New" },
            scheme(provider.as_ref()),
            locales.join(", "),
            domains.join(", "),
        )])?;

        Ok(0)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if input.must_suggest_argument_values_for("provider") {
            let keys: Vec<Value> = self.providers.keys().into_iter().map(Value::from).collect();
            suggestions.suggest_values(&keys);
            return Ok(());
        }

        if input.must_suggest_option_values_for("domains") {
            let provider = provider(&self.providers, &input.input().get_argument("provider")?)?;
            if let Some(domains) = provider.filtering_domains() {
                suggestions.suggest_values(&domains.values().cloned().collect::<Vec<_>>());
            }
            return Ok(());
        }

        if input.must_suggest_option_values_for("locales") {
            let locales: Vec<Value> = self
                .enabled_locales
                .iter()
                .map(|l| Value::string(l.as_str()))
                .collect();
            suggestions.suggest_values(&locales);
        }
        Ok(())
    }
}

/// `getDomainsFromTranslatorBag($translatorBag)`: the domains of every
/// catalogue, each once, in order.
fn get_domains_from_translator_bag(translator_bag: &TranslatorBag) -> Vec<String> {
    let mut domains: Vec<String> = Vec::new();

    for catalogue in translator_bag.get_catalogues() {
        for domain in strings(&Value::Array(catalogue.get_domains())) {
            if !domains.contains(&domain) {
                domains.push(domain);
            }
        }
    }

    domains
}
