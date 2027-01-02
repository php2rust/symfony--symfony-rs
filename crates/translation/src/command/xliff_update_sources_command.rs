//! Port of Symfony\Component\Translation\Command\XliffUpdateSourcesCommand.php:
//! `translation:update-xliff-sources`, which writes the default locale's
//! translations in the source tags of XLIFF files.
//!
//! Behind the `console` feature. A catalogue of the port always has
//! metadata, so upstream's errors for catalogues without them have no
//! counterpart.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Command/XliffUpdateSourcesCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_console::ConsoleError;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{IS_ARRAY, InputArgument, OPTIONAL};
use symfony_console::input::input_option::{InputOption, Shortcut, VALUE_IS_ARRAY, VALUE_REQUIRED};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;

use super::translation_pull_command::{list, string, strings, thrown};
use super::translation_trait::read_local_translations;
use crate::message_catalogue::{INTL_DOMAIN_SUFFIX, MessageCatalogue};
use crate::reader::TranslationReaderInterface;
use crate::translator_bag::TranslatorBagInterface;
use crate::writer::TranslationWriterInterface;

type Result<T, E = ConsoleError> = std::result::Result<T, E>;

/// The class name.
pub const CLASS: &str = "Symfony\\Component\\Translation\\Command\\XliffUpdateSourcesCommand";

/// `self::FORMATS`: the writer's format and the XLIFF version of each.
const FORMATS: [(&str, &str, &str); 2] = [("xlf12", "xlf", "1.2"), ("xlf20", "xlf", "2.0")];

/// `self::INVALID`.
const INVALID: i64 = 2;

/// `XliffUpdateSourcesCommand`.
pub struct XliffUpdateSourcesCommand {
    writer: Arc<dyn TranslationWriterInterface>,
    reader: Arc<dyn TranslationReaderInterface>,
    default_locale: String,
    trans_paths: Vec<String>,
    enabled_locales: Vec<String>,
}

impl XliffUpdateSourcesCommand {
    /// `new XliffUpdateSourcesCommand($writer, $reader, $defaultLocale,
    /// $transPaths, $enabledLocales)`.
    pub fn command(
        writer: Arc<dyn TranslationWriterInterface>,
        reader: Arc<dyn TranslationReaderInterface>,
        default_locale: &str,
        trans_paths: Vec<String>,
        enabled_locales: Vec<String>,
    ) -> Result<Command> {
        Command::with_handler(
            Self {
                writer,
                reader,
                default_locale: default_locale.to_owned(),
                trans_paths,
                enabled_locales,
            },
            None,
        )
    }

    /// The `paths` argument, else the command's own paths.
    fn paths(&self, argument: &Value) -> Vec<String> {
        let paths = strings(argument);
        if paths.is_empty() {
            self.trans_paths.clone()
        } else {
            paths
        }
    }

    /// `$translatorBag` of one path, for `locales` and the default one.
    fn update_path(
        &self,
        io: &mut SymfonyStyle<'_>,
        trans_path: &str,
        locales: &[String],
        domains: &[String],
        (format, xliff_version): (&str, &str),
    ) -> Result<()> {
        io.comment(&[&format!(
            "Updating XLIFF files in <info>{trans_path}</info>..."
        )])?;

        let translator_bag = read_local_translations(
            self.reader.as_ref(),
            &unique(locales.iter().chain([&self.default_locale]).cloned()),
            domains,
            &[trans_path.to_owned()],
        )
        .map_err(thrown)?;
        let default_locale_catalogue = translator_bag
            .get_catalogue(Some(&self.default_locale))
            .map_err(thrown)?;

        for locale in locales {
            let current_catalogue = translator_bag.get_catalogue(Some(locale)).map_err(thrown)?;

            // the loader leaves these messages out of the catalogue, they must still be written back to the files
            let mut untranslated_messages = untranslated_messages(&current_catalogue);

            if untranslated_messages.is_empty() && current_catalogue.get_domains().is_empty() {
                io.warning(&[&format!("No messages found for locale \"{locale}\".")])?;

                continue;
            }

            let update_source_count = update_sources(&current_catalogue, &default_locale_catalogue)
                + update_untranslated_sources(
                    &mut untranslated_messages,
                    &current_catalogue,
                    &default_locale_catalogue,
                );

            if update_source_count == 0 {
                io.info(&[&format!(
                    "All source tags are already up-to-date for locale \"{locale}\"."
                )])?;

                continue;
            }

            let current_catalogue = if untranslated_messages.is_empty() {
                current_catalogue
            } else {
                // the catalogue of the default locale is used for the next locales
                let current_catalogue = current_catalogue.cloned();
                for (domain, messages) in &untranslated_messages {
                    current_catalogue.add(messages, domain);
                }
                current_catalogue
            };

            let options = PhpArray::from_iter([
                (Key::from("path"), Value::string(trans_path)),
                (
                    Key::from("default_locale"),
                    Value::string(self.default_locale.as_str()),
                ),
                (Key::from("xliff_version"), Value::string(xliff_version)),
            ]);
            self.writer
                .write(&current_catalogue, format, &options)
                .map_err(thrown)?;

            io.info(&[&format!(
                "Updated {update_source_count} source tag{} for locale \"{locale}\".",
                if update_source_count > 1 { "s" } else { "" }
            )])?;
        }
        Ok(())
    }
}

/// Gives each message of `current` that `default` translates the default
/// translation as its `source` metadata; how many were not so before.
fn update_sources(current: &MessageCatalogue, default: &MessageCatalogue) -> usize {
    let mut count = 0;
    for domain in domains(current) {
        let intl_domain = format!("{domain}{INTL_DOMAIN_SUFFIX}");
        let intl_messages = current.all(Some(intl_domain.as_bytes()));
        let domain = domain.as_bytes();
        for id in current.all(Some(domain)).keys() {
            let key = id.bytes();
            if !default.has(&key, domain) {
                continue;
            }

            let mut metadata = match current.get_metadata(&key, domain) {
                Value::Array(metadata) => metadata,
                _ => PhpArray::new(),
            };
            let default_translation = Value::String(default.get(&key, domain));
            let source = Key::from("source");
            if metadata
                .get(&source)
                .is_none_or(|value| !value.identical(&default_translation))
            {
                count += 1;
                metadata.insert(source, default_translation);
                let domain = if intl_messages.get(id).is_some() {
                    intl_domain.as_bytes()
                } else {
                    domain
                };
                current.set_metadata(&key, Value::Array(metadata), domain);
            }
        }
    }
    count
}

/// By domain, the targets of the messages that the loader read as not
/// translated yet and that the catalogue does not define.
fn untranslated_messages(catalogue: &MessageCatalogue) -> Vec<(Vec<u8>, PhpArray)> {
    let Value::Array(metadata) = catalogue.get_metadata(b"", b"") else {
        return Vec::new();
    };
    metadata
        .iter()
        .filter_map(|(domain, metadata)| {
            let Value::Array(metadata) = metadata else {
                return None;
            };
            let domain = domain.bytes().into_owned();
            let targets: PhpArray = metadata
                .iter()
                .filter_map(|(key, metadata)| {
                    let target = metadata
                        .as_array()?
                        .get(&Key::from("untranslated-target"))?;
                    (!target.is_null() && !catalogue.defines(&key.bytes(), &domain))
                        .then(|| (key.clone(), target.clone()))
                })
                .collect();
            (!targets.is_empty()).then_some((domain, targets))
        })
        .collect()
}

/// As [`update_sources`], for the messages not translated yet; a target
/// that is a copy of the source becomes a copy of the new one.
fn update_untranslated_sources(
    untranslated: &mut [(Vec<u8>, PhpArray)],
    current: &MessageCatalogue,
    default: &MessageCatalogue,
) -> usize {
    let mut count = 0;
    for (domain, messages) in untranslated {
        let default_domain = domain
            .strip_suffix(INTL_DOMAIN_SUFFIX.as_bytes())
            .unwrap_or(domain);

        for (id, target) in messages.clone().iter() {
            let key = id.bytes();
            if !default.has(&key, default_domain) {
                continue;
            }

            let mut metadata = match current.get_metadata(&key, domain) {
                Value::Array(metadata) => metadata,
                _ => PhpArray::new(),
            };
            let default_translation = Value::String(default.get(&key, default_domain));
            let source = Key::from("source");
            if metadata
                .get(&source)
                .is_none_or(|value| !value.identical(&default_translation))
            {
                count += 1;
                if string(target).as_bytes() != &*key {
                    // the target is a copy of the source
                    messages.insert(id.clone(), default_translation.clone());
                }
                metadata.insert(source, default_translation);
                current.set_metadata(&key, Value::Array(metadata), domain);
            }
        }
    }
    count
}

/// `$catalogue->getDomains()`.
fn domains(catalogue: &MessageCatalogue) -> Vec<String> {
    strings(&Value::Array(catalogue.get_domains()))
}

/// `array_unique($values)`.
fn unique(values: impl Iterator<Item = String>) -> Vec<String> {
    let mut unique = Vec::new();
    for value in values {
        if !unique.contains(&value) {
            unique.push(value);
        }
    }
    unique
}

impl CommandHandler for XliffUpdateSourcesCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "translation:update-xliff-sources",
            Some("Update source tags with default locale targets in XLIFF files"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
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
                "paths",
                Some(OPTIONAL | IS_ARRAY),
                "Paths to look for translations.",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
            option(
                "format",
                VALUE_REQUIRED,
                "Override the default output format.",
                Value::from("xlf12"),
            )?,
            option(
                "domains",
                VALUE_REQUIRED | VALUE_IS_ARRAY,
                "Specify the domain to update.",
                Value::Null,
            )?,
            option(
                "locales",
                VALUE_REQUIRED | VALUE_IS_ARRAY,
                "Specify the locale to update.",
                Value::Array(list(&self.enabled_locales)),
            )?,
        ])?;
        command.set_help(concat!(
            "The <info>%command.name%</info> command updates the source tags in XLIFF files with the default locale translation if available.\n",
            "\n",
            "You can specify directories to update in the command arguments:\n",
            "\n",
            "  <info>%command.invocation% path/to/dir path/to/another/dir</info>\n",
            "\n",
            "To restrict the updates to one or more locales, including the default locale itself, use the <comment>--locales</comment> option:\n",
            "\n",
            "  <info>%command.invocation% --locales en --locales fr</info>\n",
            "\n",
            "You can specify one or more domains to target with the <comment>--domains</comment> option. By default, all available domains for the targeted locales are used.\n",
            "\n",
            "  <info>%command.invocation% --domains messages</info>\n",
        ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let format = string(&input.get_option("format")?);
        let locales = strings(&input.get_option("locales")?);
        let trans_paths = self.paths(&input.get_argument("paths")?);
        let domains = strings(&input.get_option("domains")?);
        let mut io = SymfonyStyle::new(input, output)?;

        let Some(&(_, format, xliff_version)) = FORMATS.iter().find(|(name, ..)| *name == format)
        else {
            io.error(&[&format!(
                "Unknown format \"{format}\". Available formats are: {}.",
                FORMATS.map(|(name, ..)| format!("\"{name}\"")).join(", ")
            )])?;

            return Ok(INVALID);
        };

        if locales.is_empty() {
            io.error(&[
                "No locales provided in --locales options and no defaults provided to the command.",
            ])?;

            return Ok(INVALID);
        }

        if trans_paths.is_empty() {
            io.error(&[
                "No paths specified in arguments, and no default paths provided to the command.",
            ])?;

            return Ok(INVALID);
        }

        io.title("XLIFF Source Tag Updater")?;

        for trans_path in &trans_paths {
            self.update_path(
                &mut io,
                trans_path,
                &locales,
                &domains,
                (format, xliff_version),
            )?;
        }

        io.success(&["Operation succeeded."])?;

        Ok(0)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        let values = |strings: &[String]| list(strings).values().cloned().collect::<Vec<_>>();

        if input.must_suggest_argument_values_for("paths") {
            suggestions.suggest_directories();

            return Ok(());
        }

        if input.must_suggest_option_values_for("locales") {
            suggestions.suggest_values(&values(&self.enabled_locales));

            return Ok(());
        }

        if input.must_suggest_option_values_for("format") {
            suggestions.suggest_values(&FORMATS.map(|(name, ..)| Value::from(name)));

            return Ok(());
        }

        if input.must_suggest_option_values_for("domains") {
            let locales = strings(&input.input().get_option("locales")?);
            if locales.is_empty() {
                return Ok(());
            }
            let translator_bag = read_local_translations(
                self.reader.as_ref(),
                &locales,
                &[],
                &self.paths(&input.input().get_argument("paths")?),
            )
            .map_err(thrown)?;
            let suggested_domains =
                unique(translator_bag.get_catalogues().iter().flat_map(domains));
            if !suggested_domains.is_empty() {
                suggestions.suggest_values(&values(&suggested_domains));
            }
        }
        Ok(())
    }
}
