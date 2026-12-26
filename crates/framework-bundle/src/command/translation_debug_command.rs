//! Port of Symfony\Bundle\FrameworkBundle\Command\TranslationDebugCommand.php:
//! `debug:translation`, which shows the messages of a locale that are
//! missing from the translation files, unused by the code, or equal to a
//! fallback locale's.
//!
//! The translator is a [`DebugTranslator`]: its fallback locales, when it
//! is a translator that has them (`instanceof Translator`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Command/TranslationDebugCommand.php

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_console::application::ApplicationHandle;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::exception::Result;
use symfony_console::formatter::output_formatter::OutputFormatter;
use symfony_console::helper::table::Row;
use symfony_console::helper::table_cell::Cell;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{InputArgument, OPTIONAL, REQUIRED};
use symfony_console::input::input_option::{InputOption, Shortcut, VALUE_NONE, VALUE_REQUIRED};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_translation::MessageCatalogue;
use symfony_translation::catalogue::MergeOperation;
use symfony_translation::extractor::ExtractorInterface;
use symfony_translation::reader::TranslationReaderInterface;

use super::translation_paths::{
    bundle_code_path, bundle_names, bundle_paths, extract_messages, filter_locales,
    load_current_messages, read_into, root_code_paths, root_trans_paths, translation_error,
};
use super::{application_kernel, text};

/// `TranslationDebugCommand::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\TranslationDebugCommand";

pub const EXIT_CODE_GENERAL_ERROR: i64 = 64;
pub const EXIT_CODE_MISSING: i64 = 65;
pub const EXIT_CODE_UNUSED: i64 = 66;
pub const EXIT_CODE_FALLBACK: i64 = 68;
pub const MESSAGE_MISSING: i64 = 0;
pub const MESSAGE_UNUSED: i64 = 1;
pub const MESSAGE_EQUALS_FALLBACK: i64 = 2;

/// The translator the command reads the fallback locales of.
pub trait DebugTranslator: Send + Sync {
    /// `getFallbackLocales()` of a `Translator` (or its data collector or
    /// logging decorator); `None` for another translator.
    fn fallback_locales(&self) -> Option<Vec<String>>;
}

impl DebugTranslator for symfony_translation::Translator {
    fn fallback_locales(&self) -> Option<Vec<String>> {
        Some(self.get_fallback_locales())
    }
}

impl DebugTranslator for crate::translation::Translator {
    fn fallback_locales(&self) -> Option<Vec<String>> {
        Some(self.get_fallback_locales())
    }
}

/// `formatState($state)`.
fn format_state(state: i64) -> String {
    match state {
        MESSAGE_MISSING => "<error> missing </error>".to_owned(),
        MESSAGE_UNUSED => "<comment> unused </comment>".to_owned(),
        MESSAGE_EQUALS_FALLBACK => "<info> fallback </info>".to_owned(),
        other => other.to_string(),
    }
}

/// `formatStates($states)`.
fn format_states(states: &[i64]) -> String {
    states
        .iter()
        .map(|state| format_state(*state))
        .collect::<Vec<_>>()
        .join(" ")
}

/// `formatId($id)`.
fn format_id(id: &str) -> String {
    format!("<fg=cyan;options=bold>{}</>", OutputFormatter::escape(id))
}

/// `sanitizeString($string, $length)`: white space collapsed and trimmed,
/// cut to 40 characters (bytes when it is not UTF-8) with `...`.
fn sanitize_string(string: &[u8]) -> String {
    const LENGTH: usize = 40;
    // preg_replace('/\s+/', ' ', $string)
    let mut collapsed = Vec::with_capacity(string.len());
    let mut in_space = false;
    for &byte in string {
        if matches!(byte, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r') {
            if !in_space {
                collapsed.push(b' ');
            }
            in_space = true;
        } else {
            collapsed.push(byte);
            in_space = false;
        }
    }
    // trim()
    let is_trimmed = |b: &u8| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'\0' | 0x0b);
    let start = collapsed
        .iter()
        .position(|b| !is_trimmed(b))
        .unwrap_or(collapsed.len());
    let end = collapsed
        .iter()
        .rposition(|b| !is_trimmed(b))
        .map_or(start, |e| e + 1);
    let string = &collapsed[start..end.max(start)];

    if let Ok(utf8) = std::str::from_utf8(string) {
        if utf8.chars().count() > LENGTH {
            let cut: String = utf8.chars().take(LENGTH - 3).collect();
            return format!("{cut}...");
        }
        return utf8.to_owned();
    }
    if string.len() > LENGTH {
        let mut cut = string[..LENGTH - 3].to_vec();
        cut.extend_from_slice(b"...");
        return String::from_utf8_lossy(&cut).into_owned();
    }
    String::from_utf8_lossy(string).into_owned()
}

/// `final class TranslationDebugCommand extends Command`.
pub struct TranslationDebugCommand {
    translator: Arc<dyn DebugTranslator>,
    reader: Arc<dyn TranslationReaderInterface>,
    extractor: Arc<dyn ExtractorInterface>,
    default_trans_path: Option<String>,
    default_views_path: Option<String>,
    trans_paths: Vec<String>,
    code_paths: Vec<String>,
    enabled_locales: Vec<String>,
    application: Option<ApplicationHandle>,
}

impl TranslationDebugCommand {
    /// `new TranslationDebugCommand($translator, $reader, $extractor)`;
    /// the other arguments are set by the `with_*` methods before
    /// [`Self::command`].
    pub fn new(
        translator: Arc<dyn DebugTranslator>,
        reader: Arc<dyn TranslationReaderInterface>,
        extractor: Arc<dyn ExtractorInterface>,
    ) -> Self {
        Self {
            translator,
            reader,
            extractor,
            default_trans_path: None,
            default_views_path: None,
            trans_paths: Vec::new(),
            code_paths: Vec::new(),
            enabled_locales: Vec::new(),
            application: None,
        }
    }

    /// `$defaultTransPath` and `$defaultViewsPath`.
    #[must_use]
    pub fn with_default_paths(
        mut self,
        default_trans_path: Option<&str>,
        default_views_path: Option<&str>,
    ) -> Self {
        self.default_trans_path = default_trans_path.map(str::to_owned);
        self.default_views_path = default_views_path.map(str::to_owned);
        self
    }

    /// `$transPaths` and `$codePaths`.
    #[must_use]
    pub fn with_paths(mut self, trans_paths: Vec<String>, code_paths: Vec<String>) -> Self {
        self.trans_paths = trans_paths;
        self.code_paths = code_paths;
        self
    }

    /// `$enabledLocales` (`array_filter()`ed).
    #[must_use]
    pub fn with_enabled_locales(mut self, enabled_locales: Vec<String>) -> Self {
        self.enabled_locales = filter_locales(enabled_locales);
        self
    }

    /// The command.
    pub fn command(self) -> Result<Command> {
        Command::with_handler(self, None)
    }

    /// `loadFallbackCatalogues($locale, $transPaths)`.
    fn load_fallback_catalogues(
        &self,
        locale: &str,
        trans_paths: &[String],
    ) -> Result<Vec<MessageCatalogue>> {
        let mut fallback_catalogues = Vec::new();
        if let Some(fallback_locales) = self.translator.fallback_locales() {
            for fallback_locale in fallback_locales {
                if fallback_locale == locale {
                    continue;
                }

                let fallback_catalogue =
                    MessageCatalogue::new(fallback_locale.as_str(), PhpArray::new());
                read_into(&*self.reader, &fallback_catalogue, trans_paths)?;
                fallback_catalogues.push(fallback_catalogue);
            }
        }
        Ok(fallback_catalogues)
    }
}

impl CommandHandler for TranslationDebugCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "debug:translation",
            Some("Display translation messages information"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        let option = |name: &str, mode: i64, description: &str| {
            InputOption::new(
                name,
                Shortcut::None,
                Some(mode),
                description,
                Value::Null,
                SuggestedValues::None,
            )
            .map(Into::into)
        };
        command.set_definition_items(vec![
            InputArgument::new(
                "locale",
                Some(REQUIRED),
                "The locale",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
            InputArgument::new(
                "bundle",
                Some(OPTIONAL),
                "The bundle name or directory where to load the messages",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
            option("domain", VALUE_REQUIRED, "The messages domain")?,
            option("only-missing", VALUE_NONE, "Display only missing messages")?,
            option("only-unused", VALUE_NONE, "Display only unused messages")?,
            option(
                "all",
                VALUE_NONE,
                "Load messages from all registered bundles",
            )?,
        ])?;
        command.set_help(include_str!("translation_debug_command_help.txt"));
        Ok(())
    }

    fn set_application(&mut self, application: Option<&ApplicationHandle>) {
        self.application = application.cloned();
    }

    #[expect(
        clippy::too_many_lines,
        reason = "upstream's execute() is one method; kept in its order"
    )]
    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let locale = text(&input.get_argument("locale")?);
        let domain = input.get_option("domain")?;
        let domain = (!domain.is_null()).then(|| text(&domain));
        let only_missing = input.get_option("only-missing")?.is_truthy();
        let only_unused = input.get_option("only-unused")?.is_truthy();

        let mut exit_code = 0;

        let kernel = application_kernel(self.application.as_ref())?;

        // Define Root Paths
        let mut trans_paths =
            root_trans_paths(&self.trans_paths, self.default_trans_path.as_deref());
        let mut code_paths = root_code_paths(
            &self.code_paths,
            &kernel,
            self.default_views_path.as_deref(),
        );

        // Override with provided Bundle info
        let bundle = input.get_argument("bundle")?;
        if !bundle.is_null() {
            let (trans, code, _) = bundle_paths(
                &kernel,
                &text(&bundle),
                self.default_trans_path.as_deref(),
                self.default_views_path.as_deref(),
            )?;
            trans_paths = trans;
            code_paths = code;
        } else if input.get_option("all")?.is_truthy() {
            for (_, bundle) in kernel.get_bundles() {
                let bundle_dir = bundle.get_path();
                trans_paths.push(super::translation_paths::bundle_trans_path(&bundle_dir));
                code_paths.push(bundle_code_path(&bundle_dir));
            }
        }

        // Extract used messages
        let extracted_catalogue = extract_messages(&*self.extractor, &locale, &code_paths)?;

        // Load defined messages
        let current_catalogue = load_current_messages(&*self.reader, &locale, &trans_paths)?;

        // Merge defined and extracted messages to get all message ids
        let mut merge_operation =
            MergeOperation::new(extracted_catalogue.clone(), current_catalogue.clone())
                .map_err(|e| translation_error(&e))?;
        let result = merge_operation.get_result();
        // domain => messages
        let all_messages: Vec<(String, PhpArray)> = match &domain {
            Some(domain) => vec![(domain.clone(), result.all(Some(domain.as_bytes())))],
            None => result
                .all(None)
                .iter()
                .map(|(d, messages)| {
                    (
                        String::from_utf8_lossy(&d.bytes()).into_owned(),
                        messages.as_array().cloned().unwrap_or_default(),
                    )
                })
                .collect(),
        };

        // No defined or extracted messages
        let none = all_messages.is_empty()
            || (domain.is_some() && all_messages.first().is_none_or(|(_, m)| m.is_empty()));
        if none {
            let output_message = match &domain {
                Some(domain) => format!(
                    "No defined or extracted messages for locale \"{locale}\" and domain \"{domain}\""
                ),
                None => format!("No defined or extracted messages for locale \"{locale}\""),
            };

            SymfonyStyle::new(input, output)?
                .get_error_style()?
                .warning(&[&output_message])?;

            return Ok(EXIT_CODE_GENERAL_ERROR);
        }

        // Load the fallback catalogues
        let fallback_catalogues = self.load_fallback_catalogues(&locale, &trans_paths)?;

        // Display header line
        let mut headers = vec![
            Cell::from("State"),
            Cell::from("Domain"),
            Cell::from("Id"),
            Cell::from(format!(
                "Message Preview ({})",
                OutputFormatter::escape(&locale)
            )),
        ];
        for fallback_catalogue in &fallback_catalogues {
            headers.push(Cell::from(format!(
                "Fallback Message Preview ({})",
                OutputFormatter::escape(&fallback_catalogue.get_locale().to_string_lossy())
            )));
        }
        let mut rows = Vec::new();
        // Iterate all message ids and determine their state
        for (domain, messages) in &all_messages {
            let domain_bytes = domain.as_bytes();
            for message_id in messages.keys() {
                let message_id = message_id.bytes().into_owned();
                let value = current_catalogue.get(&message_id, domain_bytes);
                let mut states = Vec::new();

                if extracted_catalogue.defines(&message_id, domain_bytes) {
                    if !current_catalogue.defines(&message_id, domain_bytes) {
                        states.push(MESSAGE_MISSING);

                        if !only_unused {
                            exit_code |= EXIT_CODE_MISSING;
                        }
                    }
                } else if current_catalogue.defines(&message_id, domain_bytes) {
                    states.push(MESSAGE_UNUSED);

                    if !only_missing {
                        exit_code |= EXIT_CODE_UNUSED;
                    }
                }

                if (!states.contains(&MESSAGE_UNUSED) && only_unused)
                    || (!states.contains(&MESSAGE_MISSING) && only_missing)
                {
                    continue;
                }

                for fallback_catalogue in &fallback_catalogues {
                    if current_catalogue.defines(&message_id, domain_bytes)
                        && fallback_catalogue.defines(&message_id, domain_bytes)
                        && value == fallback_catalogue.get(&message_id, domain_bytes)
                    {
                        states.push(MESSAGE_EQUALS_FALLBACK);

                        exit_code |= EXIT_CODE_FALLBACK;

                        break;
                    }
                }

                let mut row = vec![
                    Cell::from(format_states(&states)),
                    Cell::from(OutputFormatter::escape(domain)),
                    Cell::from(format_id(&String::from_utf8_lossy(&message_id))),
                    Cell::from(OutputFormatter::escape(&sanitize_string(value.as_bytes()))),
                ];
                for fallback_catalogue in &fallback_catalogues {
                    row.push(Cell::from(OutputFormatter::escape(&sanitize_string(
                        fallback_catalogue.get(&message_id, domain_bytes).as_bytes(),
                    ))));
                }

                rows.push(Row::cells(row));
            }
        }

        SymfonyStyle::new(input, output)?.table(headers, rows)?;

        Ok(exit_code)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        let values = |list: &[String]| -> Vec<Value> {
            list.iter().map(|v| Value::from(v.as_str())).collect()
        };
        if input.must_suggest_argument_values_for("locale") {
            suggestions.suggest_values(&values(&self.enabled_locales));

            return Ok(());
        }

        let kernel = application_kernel(self.application.as_ref())?;

        if input.must_suggest_argument_values_for("bundle") {
            suggestions.suggest_values(&values(&bundle_names(&kernel)?));

            return Ok(());
        }

        if input.must_suggest_option_values_for("domain") {
            let locale = text(&input.input().get_argument("locale")?);

            let mut merge_operation = MergeOperation::new(
                extract_messages(
                    &*self.extractor,
                    &locale,
                    &root_code_paths(
                        &self.code_paths,
                        &kernel,
                        self.default_views_path.as_deref(),
                    ),
                )?,
                load_current_messages(
                    &*self.reader,
                    &locale,
                    &root_trans_paths(&self.trans_paths, self.default_trans_path.as_deref()),
                )?,
            )
            .map_err(|e| translation_error(&e))?;

            let domains: Vec<Value> = merge_operation.get_domains().values().cloned().collect();
            suggestions.suggest_values(&domains);
        }
        Ok(())
    }
}

/// A container's translator: a translator with catalogues gives its
/// fallback locales.
struct ContainerTranslator(
    Option<Arc<dyn symfony_translation::data_collector_translator::TranslatorBag>>,
);

impl DebugTranslator for ContainerTranslator {
    fn fallback_locales(&self) -> Option<Vec<String>> {
        self.0.as_ref().and_then(|bag| bag.get_fallback_locales())
    }
}

/// A `?string` argument.
pub(super) fn optional_string(value: Option<Value>) -> Option<String> {
    value.filter(|v| !v.is_null()).map(|v| super::text(&v))
}

/// `new TranslationDebugCommand($translator, $reader, $extractor,
/// $defaultTransPath, $defaultViewsPath, $transPaths, $codePaths,
/// $enabledLocales)` for a container's class registry, the command as a
/// PHP object. The metadata the registry already has (recorded from PHP)
/// is kept.
pub fn register_classes(
    registry: &mut symfony_dependency_injection::class_metadata::ClassRegistry,
) {
    use symfony_console::application::SharedCommand;
    use symfony_dependency_injection::class_metadata::ClassMetadata;
    use symfony_translation::dependency_injection::extractor_services::{
        ExtractorObject, ReaderObject,
    };
    use symfony_translation::dependency_injection::services::translator_bag_of;

    use super::{argument, constructor_error, strings};

    let class = registry
        .class(CLASS)
        .map_or_else(|| ClassMetadata::class(CLASS), |c| (*c).clone())
        .with_constructor(|arguments: &PhpArray| {
            let translator = argument(arguments, 0, "translator").unwrap_or_default();
            let reader_value = argument(arguments, 1, "reader").unwrap_or_default();
            let extractor_value = argument(arguments, 2, "extractor").unwrap_or_default();
            let type_error = |position: usize, name: &str, expected: &str, given: &Value| {
                symfony_dependency_injection::Error::new(
                    symfony_dependency_injection::ErrorKind::Other("TypeError".to_owned()),
                    format!(
                        "{CLASS}::__construct(): Argument #{position} (${name}) must be of type {expected}, {} given",
                        given.debug_type()
                    ),
                )
            };
            let reader = ReaderObject::of(&reader_value).ok_or_else(|| {
                type_error(
                    2,
                    "reader",
                    "Symfony\\Component\\Translation\\Reader\\TranslationReaderInterface",
                    &reader_value,
                )
            })?;
            let extractor = ExtractorObject::of(&extractor_value).ok_or_else(|| {
                type_error(
                    3,
                    "extractor",
                    "Symfony\\Component\\Translation\\Extractor\\ExtractorInterface",
                    &extractor_value,
                )
            })?;
            let command = TranslationDebugCommand::new(
                Arc::new(ContainerTranslator(translator_bag_of(&translator))),
                reader,
                extractor,
            )
            .with_default_paths(
                optional_string(argument(arguments, 3, "defaultTransPath")).as_deref(),
                optional_string(argument(arguments, 4, "defaultViewsPath")).as_deref(),
            )
            .with_paths(
                strings(&argument(arguments, 5, "transPaths").unwrap_or_default()),
                strings(&argument(arguments, 6, "codePaths").unwrap_or_default()),
            )
            .with_enabled_locales(strings(
                &argument(arguments, 7, "enabledLocales").unwrap_or_default(),
            ))
            .command()
            .map_err(|e| constructor_error(&e))?;
            Ok(SharedCommand::new(command).to_value())
        });
    registry.add_implementation(class);
}
