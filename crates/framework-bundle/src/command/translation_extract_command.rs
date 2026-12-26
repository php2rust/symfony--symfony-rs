//! Port of Symfony\Bundle\FrameworkBundle\Command\TranslationExtractCommand.php:
//! `translation:extract`, which extracts the messages of a bundle's (or
//! the default) templates and code, merges them with its translation files
//! and shows them (`--dump-messages`) or writes the files (`--force`).
//!
//! `moveMessagesToIntlDomainsIfPossible()` runs as in PHP with the intl
//! extension (php2rust-intl-format's `MessageFormatter`). PHP's
//! `sort()` of the listed ids compares two numeric strings as numbers and
//! other strings byte by byte.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Command/TranslationExtractCommand.php

use std::cmp::Ordering;
use std::sync::Arc;

use php_value::{Key, PhpArray, Value};
use symfony_console::application::ApplicationHandle;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::exception::Result;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{InputArgument, OPTIONAL, REQUIRED};
use symfony_console::input::input_option::{InputOption, Shortcut, VALUE_NONE, VALUE_REQUIRED};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_translation::catalogue::{AbstractOperation, Batch, MergeOperation, TargetOperation};
use symfony_translation::dependency_injection::extractor_services::{
    ExtractorObject, ReaderObject,
};
use symfony_translation::dependency_injection::writer_services::{
    TRANSLATION_WRITER_INTERFACE, WriterObject,
};
use symfony_translation::extractor::ExtractorInterface;
use symfony_translation::formatter::MESSAGE_FORMATTER_EXISTS;
use symfony_translation::reader::TranslationReaderInterface;
use symfony_translation::writer::TranslationWriterInterface;
use symfony_translation::{INTL_DOMAIN_SUFFIX, MessageCatalogue};

use super::translation_debug_command::optional_string;
use super::translation_paths::{
    bundle_names, bundle_paths, filter_locales, is_dir, load_current_messages, root_code_paths,
    root_trans_paths, translation_error,
};
use super::{add_command, application_kernel, argument, argument_type_error, strings, text};

/// `TranslationExtractCommand::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\TranslationExtractCommand";

const ASC: &str = "asc";
const DESC: &str = "desc";
const SORT_ORDERS: [&str; 2] = [ASC, DESC];
/// `FORMATS`: an output format alias, the format and its XLIFF version.
const FORMATS: [(&str, &str, &str); 2] = [("xlf12", "xlf", "1.2"), ("xlf20", "xlf", "2.0")];
const NO_FILL_PREFIX: &str = "\0NoFill\0";

/// The catalogue `removeNoFillTranslations()` changes
/// (`MessageCatalogueInterface`: `getDomains()`, `all()`, `set()`).
pub trait NoFillCatalogue {
    /// `getDomains()`.
    fn domains(&self) -> Vec<Vec<u8>>;

    /// `all($domain)`.
    fn messages(&self, domain: &[u8]) -> PhpArray;

    /// `set($id, $translation, $domain)`.
    fn set_message(&self, id: &[u8], translation: &[u8], domain: &[u8]);
}

impl NoFillCatalogue for MessageCatalogue {
    fn domains(&self) -> Vec<Vec<u8>> {
        self.get_domains()
            .values()
            .map(|d| d.to_php_string().unwrap_or_default().as_bytes().to_vec())
            .collect()
    }

    fn messages(&self, domain: &[u8]) -> PhpArray {
        self.all(Some(domain))
    }

    fn set_message(&self, id: &[u8], translation: &[u8], domain: &[u8]) {
        self.set(id, translation, domain);
    }
}

/// `MergeOperation` or `TargetOperation` (`--clean`).
enum Operation {
    Merge(MergeOperation),
    Target(TargetOperation),
}

impl Operation {
    fn new(clean: bool, source: MessageCatalogue, target: MessageCatalogue) -> Result<Self> {
        Ok(if clean {
            Self::Target(TargetOperation::new(source, target).map_err(|e| translation_error(&e))?)
        } else {
            Self::Merge(MergeOperation::new(source, target).map_err(|e| translation_error(&e))?)
        })
    }

    fn operation(&mut self) -> &mut AbstractOperation {
        match self {
            Self::Merge(operation) => operation,
            Self::Target(operation) => operation,
        }
    }

    fn domains(&mut self) -> Vec<String> {
        self.operation().get_domains().values().map(text).collect()
    }
}

/// `is_numeric()` of a whole string.
fn numeric(s: &str) -> Option<f64> {
    if s.is_empty() || s.starts_with(char::is_whitespace) {
        return None;
    }
    s.trim_end().parse::<f64>().ok().filter(|n| n.is_finite())
}

/// PHP 8's `<=>` of two strings (`sort()`'s `SORT_REGULAR`).
fn compare(a: &str, b: &str) -> Ordering {
    match (numeric(a), numeric(b)) {
        (Some(x), Some(y)) => x.partial_cmp(&y).unwrap_or(Ordering::Equal),
        _ => a.as_bytes().cmp(b.as_bytes()),
    }
}

/// The keys of an array, as strings.
fn keys(array: &PhpArray) -> Vec<String> {
    array
        .keys()
        .map(|k| String::from_utf8_lossy(&k.bytes()).into_owned())
        .collect()
}

/// `array_diff($catalogue->all($domain), $intlMessages)`: the messages
/// whose value is no intl message's value.
fn without_values(messages: &PhpArray, removed: &PhpArray) -> PhpArray {
    let removed: Vec<String> = removed.values().map(text).collect();
    let mut out = PhpArray::new();
    for (key, value) in messages.iter() {
        if !removed.contains(&text(value)) {
            out.insert(key.clone(), value.clone());
        }
    }
    out
}

/// `krsort()` or `ksort()` for a sort order.
fn sort_keys(messages: &mut PhpArray, sort: &str) {
    if sort == DESC {
        messages.ksort();
        let mut reversed = PhpArray::new();
        for (key, value) in messages.iter().collect::<Vec<_>>().into_iter().rev() {
            reversed.insert(key.clone(), value.clone());
        }
        *messages = reversed;
    } else if sort == ASC {
        messages.ksort();
    }
}

/// A domain's metadata copied to another catalogue.
fn copy_metadata(from: &MessageCatalogue, to: &MessageCatalogue, domain: &[u8]) {
    if let Value::Array(metadata) = from.get_metadata(b"", domain)
        && !metadata.is_empty()
    {
        for (key, value) in metadata.iter() {
            to.set_metadata(&key.bytes(), value.clone(), domain);
        }
    }
}

fn intl_domain(domain: &str) -> String {
    format!("{domain}{INTL_DOMAIN_SUFFIX}")
}

/// `final class TranslationExtractCommand extends Command`.
pub struct TranslationExtractCommand {
    writer: Arc<dyn TranslationWriterInterface>,
    reader: Arc<dyn TranslationReaderInterface>,
    extractor: Arc<dyn ExtractorInterface>,
    default_locale: String,
    default_trans_path: Option<String>,
    default_views_path: Option<String>,
    trans_paths: Vec<String>,
    code_paths: Vec<String>,
    enabled_locales: Vec<String>,
    application: Option<ApplicationHandle>,
}

impl TranslationExtractCommand {
    /// `new TranslationExtractCommand($writer, $reader, $extractor,
    /// $defaultLocale)`; the other arguments are set by the `with_*`
    /// methods before [`Self::command`].
    pub fn new(
        writer: Arc<dyn TranslationWriterInterface>,
        reader: Arc<dyn TranslationReaderInterface>,
        extractor: Arc<dyn ExtractorInterface>,
        default_locale: &str,
    ) -> Self {
        Self {
            writer,
            reader,
            extractor,
            default_locale: default_locale.to_owned(),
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

    /// `filterCatalogue($catalogue, $domain)`.
    fn filter_catalogue(catalogue: &MessageCatalogue, domain: &str) -> MessageCatalogue {
        let filtered_catalogue = MessageCatalogue::new(catalogue.get_locale(), PhpArray::new());

        // extract intl-icu messages only
        let intl_domain = intl_domain(domain);
        let intl_messages = catalogue.all(Some(intl_domain.as_bytes()));
        if !intl_messages.is_empty() {
            filtered_catalogue.add(&intl_messages, intl_domain.as_bytes());
        }

        // extract all messages and subtract intl-icu messages
        let messages = without_values(&catalogue.all(Some(domain.as_bytes())), &intl_messages);
        if !messages.is_empty() {
            filtered_catalogue.add(&messages, domain.as_bytes());
        }
        for resource in catalogue.get_resources() {
            filtered_catalogue.add_resource(resource);
        }

        copy_metadata(catalogue, &filtered_catalogue, intl_domain.as_bytes());
        copy_metadata(catalogue, &filtered_catalogue, domain.as_bytes());

        filtered_catalogue
    }

    /// `sortCatalogue($catalogue, $sort)`.
    fn sort_catalogue(catalogue: &MessageCatalogue, sort: &str) -> MessageCatalogue {
        let sorted_catalogue = MessageCatalogue::new(catalogue.get_locale(), PhpArray::new());

        for domain in catalogue.get_domains().values().map(text) {
            // extract intl-icu messages only
            let intl_domain = intl_domain(&domain);
            let mut intl_messages = catalogue.all(Some(intl_domain.as_bytes()));
            if !intl_messages.is_empty() {
                sort_keys(&mut intl_messages, sort);
                sorted_catalogue.add(&intl_messages, intl_domain.as_bytes());
            }

            // extract all messages and subtract intl-icu messages
            let mut messages =
                without_values(&catalogue.all(Some(domain.as_bytes())), &intl_messages);
            if !messages.is_empty() {
                sort_keys(&mut messages, sort);
                sorted_catalogue.add(&messages, domain.as_bytes());
            }

            copy_metadata(catalogue, &sorted_catalogue, intl_domain.as_bytes());
            copy_metadata(catalogue, &sorted_catalogue, domain.as_bytes());
        }

        for resource in catalogue.get_resources() {
            sorted_catalogue.add_resource(resource);
        }

        sorted_catalogue
    }

    /// `extractMessages($locale, $transPaths, $prefix)`.
    fn extract_messages(
        &self,
        locale: &str,
        trans_paths: &[String],
        prefix: &str,
    ) -> Result<MessageCatalogue> {
        self.extractor.set_prefix(prefix);
        let trans_paths = filter_duplicate_trans_paths(trans_paths);
        super::translation_paths::extract_messages(&*self.extractor, locale, &trans_paths)
    }
}

/// `filterDuplicateTransPaths($transPaths)`: the existing paths
/// (`realpath()`), sorted, without those inside another.
pub fn filter_duplicate_trans_paths(trans_paths: &[String]) -> Vec<String> {
    let mut trans_paths: Vec<String> = trans_paths
        .iter()
        .filter_map(|p| php_value::path::realpath(p.as_bytes()))
        .map(|p| String::from_utf8_lossy(&p).into_owned())
        .filter(|p| !p.is_empty())
        .collect();

    trans_paths.sort_by(|a, b| compare(a, b));

    let mut filtered_paths: Vec<String> = Vec::new();

    for path in trans_paths {
        if filtered_paths
            .iter()
            .any(|filtered_path| path.starts_with(&format!("{filtered_path}/")))
        {
            continue;
        }

        filtered_paths.push(path);
    }

    filtered_paths
}

/// `removeNoFillTranslations($operation)`: the messages that start with
/// the no-fill prefix set to `''`.
pub fn remove_no_fill_translations(operation: &dyn NoFillCatalogue) {
    for domain in operation.domains() {
        for (key, message) in operation.messages(&domain).iter() {
            let message = message.to_php_string().unwrap_or_default();
            if message.as_bytes().starts_with(NO_FILL_PREFIX.as_bytes()) {
                operation.set_message(&key.bytes(), b"", &domain);
            }
        }
    }
}

impl CommandHandler for TranslationExtractCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "translation:extract",
            Some("Extract missing translations keys from code to translation files"),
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
            option(
                "prefix",
                VALUE_REQUIRED,
                "Override the default prefix",
                Value::from("__"),
            )?,
            option(
                "no-fill",
                VALUE_NONE,
                "Extract translation keys without filling in values",
                Value::Null,
            )?,
            option(
                "format",
                VALUE_REQUIRED,
                "Override the default output format",
                Value::from("xlf12"),
            )?,
            option(
                "dump-messages",
                VALUE_NONE,
                "Should the messages be dumped in the console",
                Value::Null,
            )?,
            option("force", VALUE_NONE, "Should the extract be done", Value::Null)?,
            option(
                "clean",
                VALUE_NONE,
                "Should clean not found messages",
                Value::Null,
            )?,
            option(
                "domain",
                VALUE_REQUIRED,
                "Specify the domain to extract",
                Value::Null,
            )?,
            option(
                "sort",
                VALUE_REQUIRED,
                "Return list of messages sorted alphabetically",
                Value::Null,
            )?,
            option(
                "as-tree",
                VALUE_REQUIRED,
                "Dump the messages as a tree-like structure: The given value defines the level where to switch to inline YAML",
                Value::Null,
            )?,
        ])?;
        command.set_help(include_str!("translation_extract_command_help.txt"));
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
        let mut styles = SymfonyStyle::with_error_style(input, output)?;

        // check presence of force or dump-message
        let force = matches!(input.get_option("force")?, Value::Bool(true));
        let dump_messages = matches!(input.get_option("dump-messages")?, Value::Bool(true));
        if !force && !dump_messages {
            styles
                .error_io()
                .error(&["You must choose one of --force or --dump-messages"])?;

            return Ok(1);
        }

        let mut format = text(&input.get_option("format")?);
        let xliff_version =
            if let Some((_, f, version)) = FORMATS.iter().find(|(alias, _, _)| *alias == format) {
                format = (*f).to_owned();
                *version
            } else {
                "1.2"
            };

        // check format
        let supported_formats = self.writer.get_formats();
        if !supported_formats.contains(&format) {
            styles.error_io().error(&[
                "Wrong output format",
                &format!(
                    "Supported formats are: {}, xlf12 and xlf20.",
                    supported_formats.join(", ")
                ),
            ])?;

            return Ok(1);
        }

        let kernel = application_kernel(self.application.as_ref())?;

        // Define Root Paths
        let mut trans_paths =
            root_trans_paths(&self.trans_paths, self.default_trans_path.as_deref());
        let mut code_paths = root_code_paths(
            &self.code_paths,
            &kernel,
            self.default_views_path.as_deref(),
        );

        let mut current_name = "default directory".to_owned();

        // Override with provided Bundle info
        let bundle = input.get_argument("bundle")?;
        if !bundle.is_null() {
            let (trans, code, name) = bundle_paths(
                &kernel,
                &text(&bundle),
                self.default_trans_path.as_deref(),
                self.default_views_path.as_deref(),
            )?;
            trans_paths = trans;
            code_paths = code;
            if let Some(name) = name {
                current_name = name;
            }
        }

        let locale = text(&input.get_argument("locale")?);
        let io = styles.io();
        io.title("Translation Messages Extractor and Dumper")?;
        io.comment(&[&format!(
            "Generating \"<info>{locale}</info>\" translation files for \"<info>{current_name}</info>\""
        )])?;

        io.comment(&["Parsing templates..."])?;
        let no_fill = input.get_option("no-fill")?.is_truthy();
        let prefix = if no_fill {
            NO_FILL_PREFIX.to_owned()
        } else {
            text(&input.get_option("prefix")?)
        };
        let mut extracted_catalogue = self.extract_messages(&locale, &code_paths, &prefix)?;

        io.comment(&["Loading translation files..."])?;
        let mut current_catalogue = load_current_messages(&*self.reader, &locale, &trans_paths)?;

        let domain = input.get_option("domain")?;
        if !domain.is_null() {
            let domain = text(&domain);
            current_catalogue = Self::filter_catalogue(&current_catalogue, &domain);
            extracted_catalogue = Self::filter_catalogue(&extracted_catalogue, &domain);
        }

        // process catalogues
        let clean = input.get_option("clean")?.is_truthy();
        let mut operation = Operation::new(clean, current_catalogue, extracted_catalogue)?;

        // Exit if no messages found.
        if operation.domains().is_empty() {
            styles
                .error_io()
                .warning(&["No translation messages were found."])?;

            return Ok(0);
        }

        let mut result_message = "Translation files were successfully updated".to_owned();

        operation
            .operation()
            .move_messages_to_intl_domains_if_possible(Batch::New, MESSAGE_FORMATTER_EXISTS)
            .map_err(|e| translation_error(&e))?;

        let sort = input.get_option("sort")?;
        let sort = if sort.is_truthy() {
            let sort = text(&sort).to_lowercase();
            if !SORT_ORDERS.contains(&sort.as_str()) {
                styles.error_io().error(&[
                    "Wrong sort order",
                    &format!("Supported formats are: {}.", SORT_ORDERS.join(", ")),
                ])?;

                return Ok(1);
            }
            Some(sort)
        } else {
            None
        };

        let io = styles.io();
        // show compiled list of messages
        if dump_messages {
            let mut extracted_messages_count = 0;
            io.new_line(1)?;
            for domain in operation.domains() {
                let op = operation.operation();
                let new_keys = keys(
                    &op.get_new_messages(domain.as_bytes())
                        .map_err(|e| translation_error(&e))?,
                );
                let all_keys = keys(
                    &op.get_messages(domain.as_bytes())
                        .map_err(|e| translation_error(&e))?,
                );
                let obsolete_keys = keys(
                    &op.get_obsolete_messages(domain.as_bytes())
                        .map_err(|e| translation_error(&e))?,
                );

                let mut list: Vec<String> = all_keys
                    .iter()
                    .filter(|k| !new_keys.contains(k))
                    .cloned()
                    .collect();
                list.extend(new_keys.iter().map(|id| format!("<fg=green>{id}</>")));
                list.extend(obsolete_keys.iter().map(|id| format!("<fg=red>{id}</>")));

                let domain_messages_count = list.len();

                if sort.as_deref() == Some(DESC) {
                    list.sort_by(|a, b| compare(b, a));
                } else {
                    list.sort_by(|a, b| compare(a, b));
                }

                io.section(&format!(
                    "Messages extracted for domain \"<info>{domain}</info>\" ({domain_messages_count} message{})",
                    if domain_messages_count > 1 { "s" } else { "" }
                ))?;
                let items: Vec<&str> = list.iter().map(String::as_str).collect();
                io.listing(&items)?;

                extracted_messages_count += domain_messages_count;
            }

            if format == "xlf" {
                io.comment(&[&format!(
                    "Xliff output version is <info>{xliff_version}</info>"
                )])?;
            }

            result_message = format!(
                "{extracted_messages_count} message{} successfully extracted",
                if extracted_messages_count > 1 {
                    "s were"
                } else {
                    " was"
                }
            );
        }

        // save the files
        if force {
            io.comment(&["Writing files..."])?;

            let mut bundle_trans_path = None;
            for path in &trans_paths {
                if is_dir(path) {
                    bundle_trans_path = Some(path.clone());
                }
            }

            let bundle_trans_path = bundle_trans_path
                .or_else(|| trans_paths.last().cloned())
                .map_or(Value::Bool(false), |p| Value::from(p.as_str()));

            let mut operation_result = operation.operation().get_result();
            if let Some(sort) = &sort {
                operation_result = Self::sort_catalogue(&operation_result, sort);
            }

            if no_fill {
                remove_no_fill_translations(&operation_result);
            }

            let as_tree = input.get_option("as-tree")?;
            let mut options = PhpArray::new();
            options.insert(Key::from("path"), bundle_trans_path);
            options.insert(
                Key::from("default_locale"),
                Value::from(self.default_locale.as_str()),
            );
            options.insert(Key::from("xliff_version"), Value::from(xliff_version));
            options.insert(Key::from("as_tree"), as_tree.clone());
            options.insert(
                Key::from("inline"),
                if as_tree.is_null() {
                    Value::Int(0)
                } else {
                    as_tree
                },
            );
            self.writer
                .write(&operation_result, &format, &options)
                .map_err(|e| translation_error(&e))?;

            if dump_messages {
                result_message.push_str(" and translation files were updated");
            }
        }

        io.success(&[&format!("{result_message}.")])?;

        Ok(0)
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

        if input.must_suggest_option_values_for("format") {
            let mut formats = self.writer.get_formats();
            formats.extend(FORMATS.iter().map(|(alias, _, _)| (*alias).to_owned()));
            suggestions.suggest_values(&values(&formats));

            return Ok(());
        }

        let locale = input.input().get_argument("locale")?;
        if input.must_suggest_option_values_for("domain") && locale.is_truthy() {
            let locale = text(&locale);
            let extracted_catalogue = self.extract_messages(
                &locale,
                &root_code_paths(
                    &self.code_paths,
                    &kernel,
                    self.default_views_path.as_deref(),
                ),
                &text(&input.input().get_option("prefix")?),
            )?;

            let current_catalogue = load_current_messages(
                &*self.reader,
                &locale,
                &root_trans_paths(&self.trans_paths, self.default_trans_path.as_deref()),
            )?;

            // process catalogues
            let clean = input.input().get_option("clean")?.is_truthy();
            let mut operation = Operation::new(clean, current_catalogue, extracted_catalogue)?;

            suggestions.suggest_values(&values(&operation.domains()));

            return Ok(());
        }

        if input.must_suggest_option_values_for("sort") {
            suggestions.suggest_values(&[Value::from(ASC), Value::from(DESC)]);
        }
        Ok(())
    }
}

/// `new TranslationExtractCommand($writer, $reader, $extractor,
/// $defaultLocale, $defaultTransPath, $defaultViewsPath, $transPaths,
/// $codePaths, $enabledLocales)` for a container's class registry.
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    add_command(registry, CLASS, |arguments| {
        let given = |position, name| argument(arguments, position, name).unwrap_or_default();
        let writer = given(0, "writer");
        let writer = WriterObject::of(&writer).ok_or_else(|| {
            argument_type_error(CLASS, 1, "writer", TRANSLATION_WRITER_INTERFACE, &writer)
        })?;
        let reader = given(1, "reader");
        let reader = ReaderObject::of(&reader).ok_or_else(|| {
            argument_type_error(
                CLASS,
                2,
                "reader",
                "Symfony\\Component\\Translation\\Reader\\TranslationReaderInterface",
                &reader,
            )
        })?;
        let extractor = given(2, "extractor");
        let extractor = ExtractorObject::of(&extractor).ok_or_else(|| {
            argument_type_error(
                CLASS,
                3,
                "extractor",
                "Symfony\\Component\\Translation\\Extractor\\ExtractorInterface",
                &extractor,
            )
        })?;
        TranslationExtractCommand::new(writer, reader, extractor, &text(&given(3, "defaultLocale")))
            .with_default_paths(
                optional_string(argument(arguments, 4, "defaultTransPath")).as_deref(),
                optional_string(argument(arguments, 5, "defaultViewsPath")).as_deref(),
            )
            .with_paths(
                strings(&given(6, "transPaths")),
                strings(&given(7, "codePaths")),
            )
            .with_enabled_locales(strings(&given(8, "enabledLocales")))
            .command()
    });
}
