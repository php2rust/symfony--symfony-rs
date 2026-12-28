//! Port of Symfony\Component\Translation\Command\TranslationPullCommand.php:
//! `translation:pull`, which reads the translations of a provider and
//! writes the new ones (or, with `--force`, all of them) to the local
//! translation files.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Command/TranslationPullCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::url::parse_url;
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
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

use super::translation_trait::read_local_translations;
use crate::catalogue::{Batch, TargetOperation};
use crate::exception::Error;
use crate::formatter::MESSAGE_FORMATTER_EXISTS;
use crate::message_catalogue::MessageCatalogue;
use crate::provider::ProviderInterface;
use crate::provider::translation_provider_collection::TranslationProviderCollection;
use crate::reader::TranslationReaderInterface;
use crate::translator_bag::TranslatorBagInterface as _;
use crate::writer::TranslationWriterInterface;

type Result<T, E = ConsoleError> = std::result::Result<T, E>;

/// The class name.
pub const CLASS: &str = "Symfony\\Component\\Translation\\Command\\TranslationPullCommand";

/// The formats `--format` suggests.
const FORMATS: [&str; 13] = [
    "php", "xlf", "xlf12", "xlf20", "po", "mo", "yml", "yaml", "ts", "csv", "json", "ini", "res",
];

/// `final class TranslationPullCommand extends Command`.
pub struct TranslationPullCommand {
    provider_collection: TranslationProviderCollection,
    writer: Arc<dyn TranslationWriterInterface>,
    reader: Arc<dyn TranslationReaderInterface>,
    default_locale: String,
    trans_paths: Vec<String>,
    enabled_locales: Vec<String>,
}

impl TranslationPullCommand {
    /// `new TranslationPullCommand($providerCollection, $writer, $reader,
    /// $defaultLocale, $transPaths, $enabledLocales)`.
    pub fn command(
        provider_collection: TranslationProviderCollection,
        writer: Arc<dyn TranslationWriterInterface>,
        reader: Arc<dyn TranslationReaderInterface>,
        default_locale: &str,
        trans_paths: Vec<String>,
        enabled_locales: &[&str],
    ) -> Result<Command> {
        Command::with_handler(
            Self {
                provider_collection,
                writer,
                reader,
                default_locale: default_locale.to_owned(),
                trans_paths,
                enabled_locales: filter_locales(enabled_locales),
            },
            None,
        )
    }
}

impl CommandHandler for TranslationPullCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "translation:pull",
            Some("Pull translations from a given provider."),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        let keys = self.provider_collection.keys();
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
                "The provider to pull translations from.",
                default_provider.unwrap_or(Value::Null),
                SuggestedValues::None,
            )?
            .into(),
            option(
                "force",
                VALUE_NONE,
                "Override existing translations with provider ones (it will delete not synchronized messages).",
                Value::Null,
            )?,
            option(
                "intl-icu",
                VALUE_NONE,
                "Associated to --force option, it will write messages in \"%domain%+intl-icu.%locale%.xlf\" files.",
                Value::Null,
            )?,
            option(
                "domains",
                VALUE_REQUIRED | VALUE_IS_ARRAY,
                "Specify the domains to pull.",
                Value::Null,
            )?,
            option(
                "locales",
                VALUE_REQUIRED | VALUE_IS_ARRAY,
                "Specify the locales to pull.",
                Value::Null,
            )?,
            option(
                "format",
                VALUE_REQUIRED,
                "Override the default output format.",
                Value::from("xlf12"),
            )?,
            option(
                "as-tree",
                VALUE_REQUIRED,
                "Write messages as a tree-like structure. Needs --format=yaml. The given value defines the level where to switch to inline YAML",
                Value::Null,
            )?,
        ])?;
        command.set_help(concat!(
            "The <info>%command.name%</> command pulls translations from the given provider. Only\n",
            "new translations are pulled, existing ones are not overwritten.\n",
            "\n",
            "You can overwrite existing translations (and remove the missing ones on local side) by using the <info>--force</> flag:\n",
            "\n",
            "  <info>%command.invocation% --force provider</>\n",
            "\n",
            "Full example:\n",
            "\n",
            "  <info>%command.invocation% provider --force --domains=messages --domains=validators --locales=en</>\n",
            "\n",
            "This command pulls all translations associated with the <info>messages</> and <info>validators</> domains for the <info>en</> locale.\n",
            "Local translations for the specified domains and locale are deleted if they're not present on the provider and overwritten if it's the case.\n",
            "Local translations for others domains and locales are ignored.\n",
        ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let provider = provider(&self.provider_collection, &input.get_argument("provider")?)?;
        let force = input.get_option("force")?.is_truthy();
        let intl_icu = input.get_option("intl-icu")?.is_truthy();
        let mut locales = strings(&input.get_option("locales")?);
        if locales.is_empty() {
            locales.clone_from(&self.enabled_locales);
        }
        let mut domains = strings(&input.get_option("domains")?);
        let format = string(&input.get_option("format")?);
        let as_tree =
            php2rs_compatibility_tools::value::numeric::int_cast(&input.get_option("as-tree")?);
        let mut xliff_version = "1.2";
        let mut io = SymfonyStyle::new(input, output)?;

        if intl_icu && !force {
            io.note(&["--intl-icu option only has an effect when used with --force. Here, it will be ignored."])?;
        }

        let format = match format.as_str() {
            "xlf20" => {
                xliff_version = "2.0";
                "xlf".to_owned()
            }
            "xlf12" => "xlf".to_owned(),
            _ => format,
        };

        let mut write_options = PhpArray::new();
        write_options.insert(
            Key::from("path"),
            // end($this->transPaths): false for none.
            self.trans_paths
                .last()
                .map_or(Value::Bool(false), |p| Value::string(p.as_str())),
        );
        write_options.insert(Key::from("xliff_version"), Value::string(xliff_version));
        write_options.insert(
            Key::from("default_locale"),
            Value::string(self.default_locale.as_str()),
        );
        write_options.insert(Key::from("as_tree"), Value::Bool(as_tree != 0));
        write_options.insert(Key::from("inline"), Value::Int(as_tree));

        if domains.is_empty() {
            domains = strings(&Value::Array(get_domains(provider.as_ref())?));
        }

        let provider_translations = provider
            .read(&list(&domains), &list(&locales))
            .map_err(ConsoleError::Thrown)?;

        if force {
            for catalogue in provider_translations.get_catalogues() {
                let mut operation = TargetOperation::new(
                    MessageCatalogue::new(catalogue.get_locale(), PhpArray::new()),
                    catalogue,
                )
                .map_err(thrown)?;
                if intl_icu {
                    operation
                        .move_messages_to_intl_domains_if_possible(
                            Batch::All,
                            MESSAGE_FORMATTER_EXISTS,
                        )
                        .map_err(thrown)?;
                }
                self.writer
                    .write(&operation.get_result(), &format, &write_options)
                    .map_err(thrown)?;
            }

            io.success(&[&format!(
                "Local translations has been updated from \"{}\" (for \"{}\" locale(s), and \"{}\" domain(s)).",
                scheme(provider.as_ref()),
                locales.join(", "),
                domains.join(", "),
            )])?;

            return Ok(0);
        }

        let local_translations =
            read_local_translations(self.reader.as_ref(), &locales, &domains, &self.trans_paths)
                .map_err(thrown)?;

        // Append pulled translations to local ones.
        local_translations
            .add_bag(
                &provider_translations
                    .diff(&local_translations)
                    .map_err(thrown)?,
            )
            .map_err(thrown)?;

        for catalogue in local_translations.get_catalogues() {
            self.writer
                .write(&catalogue, &format, &write_options)
                .map_err(thrown)?;
        }

        io.success(&[&format!(
            "New translations from \"{}\" has been written locally (for \"{}\" locale(s), and \"{}\" domain(s)).",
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
            let keys: Vec<Value> = self
                .provider_collection
                .keys()
                .into_iter()
                .map(Value::from)
                .collect();
            suggestions.suggest_values(&keys);
            return Ok(());
        }

        if input.must_suggest_option_values_for("domains") {
            let provider = provider(
                &self.provider_collection,
                &input.input().get_argument("provider")?,
            )?;
            if let Some(domains) = provider.filtering_domains() {
                suggestions.suggest_values(&domains.values().cloned().collect::<Vec<_>>());
            }
            return Ok(());
        }

        if input.must_suggest_option_values_for("locales") {
            suggestions.suggest_values(
                &list(&self.enabled_locales)
                    .values()
                    .cloned()
                    .collect::<Vec<_>>(),
            );
            return Ok(());
        }

        if input.must_suggest_option_values_for("format") {
            let formats: Vec<Value> = FORMATS.iter().map(|&f| Value::string(f)).collect();
            suggestions.suggest_values(&formats);
        }
        Ok(())
    }
}

/// `array_filter($enabledLocales)`.
pub(crate) fn filter_locales(locales: &[&str]) -> Vec<String> {
    locales
        .iter()
        .filter(|l| !l.is_empty() && **l != "0")
        .map(|l| (*l).to_owned())
        .collect()
}

/// `$collection->get($input->getArgument('provider'))`.
pub(crate) fn provider(
    collection: &TranslationProviderCollection,
    name: &Value,
) -> Result<Arc<dyn ProviderInterface>> {
    collection.get(&string(name)).map_err(thrown)
}

/// `$provider->getDomains()`: an `\Error` for a provider without it.
fn get_domains(provider: &dyn ProviderInterface) -> Result<PhpArray> {
    provider.filtering_domains().ok_or_else(|| {
        ConsoleError::Thrown(Thrown::new(
            "Error",
            format!(
                "Call to undefined method {}::getDomains()",
                provider.class()
            ),
            0,
        ))
    })
}

/// `parse_url($provider, PHP_URL_SCHEME)` in a `%s` (`''` for `null`).
pub(crate) fn scheme(provider: &dyn ProviderInterface) -> String {
    parse_url(provider.to_php_string().as_bytes())
        .and_then(|url| url.scheme)
        .map_or_else(String::new, |scheme| {
            String::from_utf8_lossy(&scheme).into_owned()
        })
}

/// A value as a string (`(string)`), `''` for one that has none.
pub(crate) fn string(value: &Value) -> String {
    value
        .to_php_string()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// The strings of an array option (none for `null`).
pub(crate) fn strings(value: &Value) -> Vec<String> {
    match value {
        Value::Array(array) => array.values().map(string).collect(),
        _ => Vec::new(),
    }
}

/// A PHP list of strings.
pub(crate) fn list(values: &[String]) -> PhpArray {
    PhpArray::list(values.iter().map(|v| Value::string(v.as_str())))
}

/// A translation exception as a thrown PHP value.
#[expect(clippy::needless_pass_by_value, reason = "used as `map_err(thrown)`")]
pub(crate) fn thrown(e: Error) -> ConsoleError {
    ConsoleError::Thrown(e.to_thrown())
}
