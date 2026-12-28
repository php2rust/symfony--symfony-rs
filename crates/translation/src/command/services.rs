//! The constructors of the translation commands for a container's class
//! registry: the services of `console.php` as console command objects.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_console::application::SharedCommand;
use symfony_console::command::command::Command;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::bundle_support::service::{
    add_class, argument, string_argument, type_error,
};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::from_thrown;

use super::kernel::CommandKernel;
use super::translation_debug_command::{self, DebugTranslator, TranslationDebugCommand};
use super::translation_extract_command::{self, TranslationExtractCommand};
use super::translation_lint_command::{self, TranslationLintCommand};
use super::translation_pull_command::{self, TranslationPullCommand};
use super::translation_push_command::{self, TranslationPushCommand};
use super::xliff_lint_command::{self, XliffLintCommand};
use super::xliff_update_sources_command::{self, XliffUpdateSourcesCommand};
use crate::data_collector_translator::TranslatorBag;
use crate::dependency_injection::TRANSLATOR_BAG_INTERFACE;
use crate::dependency_injection::extractor_services::{ExtractorObject, ReaderObject};
use crate::dependency_injection::provider_services::{PROVIDER_COLLECTION, provider_collection_of};
use crate::dependency_injection::services::translator_bag_of;
use crate::dependency_injection::writer_services::{TRANSLATION_WRITER_INTERFACE, WriterObject};
use crate::extractor::ExtractorInterface;
use crate::provider::TranslationProviderCollection;
use crate::reader::TranslationReaderInterface;
use crate::writer::TranslationWriterInterface;

const TRANSLATION_READER_INTERFACE: &str =
    "Symfony\\Component\\Translation\\Reader\\TranslationReaderInterface";
const EXTRACTOR_INTERFACE: &str = "Symfony\\Component\\Translation\\Extractor\\ExtractorInterface";

/// The arguments of a command's constructor.
struct Arguments<'a> {
    class: &'static str,
    arguments: &'a PhpArray,
}

impl Arguments<'_> {
    /// The argument that `of` reads, or PHP's `TypeError`.
    fn object<T>(
        &self,
        position: i64,
        name: &str,
        ty: &str,
        of: impl Fn(&Value) -> Option<T>,
    ) -> Result<T> {
        let value = argument(self.arguments, position, name);
        of(&value).ok_or_else(|| type_error(self.class, position, name, ty, &value))
    }

    fn writer(&self, position: i64) -> Result<Arc<dyn TranslationWriterInterface>> {
        self.object(position, "writer", TRANSLATION_WRITER_INTERFACE, |value| {
            WriterObject::of(value).map(|writer| writer as _)
        })
    }

    fn reader(&self, position: i64) -> Result<Arc<dyn TranslationReaderInterface>> {
        let of = ReaderObject::of;
        self.object(position, "reader", TRANSLATION_READER_INTERFACE, of)
    }

    fn extractor(&self, position: i64) -> Result<Arc<dyn ExtractorInterface>> {
        let of = ExtractorObject::of;
        self.object(position, "extractor", EXTRACTOR_INTERFACE, of)
    }

    fn providers(&self, name: &str) -> Result<TranslationProviderCollection> {
        self.object(0, name, PROVIDER_COLLECTION, provider_collection_of)
    }

    fn kernel(&self) -> CommandKernel {
        CommandKernel::Object(argument(self.arguments, 0, "kernel"))
    }

    fn string(&self, position: i64, name: &str) -> Option<String> {
        string_argument(self.arguments, position, name)
    }

    fn strings(&self, position: i64, name: &str) -> Vec<String> {
        argument(self.arguments, position, name)
            .as_array()
            .map_or_default(|array| array.values().map(super::text).collect())
    }
}

/// A container's translator: a translator with catalogues gives its
/// fallback locales.
struct ContainerTranslator(Option<Arc<dyn TranslatorBag>>);

impl DebugTranslator for ContainerTranslator {
    fn fallback_locales(&self) -> Option<Vec<String>> {
        self.0.as_ref().and_then(|bag| bag.get_fallback_locales())
    }
}

fn debug_command(arguments: &Arguments<'_>) -> Result<symfony_console::exception::Result<Command>> {
    let translator = argument(arguments.arguments, 1, "translator");
    Ok(TranslationDebugCommand::new(
        arguments.kernel(),
        Arc::new(ContainerTranslator(translator_bag_of(&translator))),
        arguments.reader(2)?,
        arguments.extractor(3)?,
    )
    .with_default_paths(
        arguments.string(4, "defaultTransPath").as_deref(),
        arguments.string(5, "defaultViewsPath").as_deref(),
    )
    .with_paths(
        arguments.strings(6, "transPaths"),
        arguments.strings(7, "codePaths"),
    )
    .with_enabled_locales(arguments.strings(8, "enabledLocales"))
    .command())
}

fn extract_command(
    arguments: &Arguments<'_>,
) -> Result<symfony_console::exception::Result<Command>> {
    Ok(TranslationExtractCommand::new(
        arguments.kernel(),
        arguments.writer(1)?,
        arguments.reader(2)?,
        arguments.extractor(3)?,
        &arguments.string(4, "defaultLocale").unwrap_or_default(),
    )
    .with_default_paths(
        arguments.string(5, "defaultTransPath").as_deref(),
        arguments.string(6, "defaultViewsPath").as_deref(),
    )
    .with_paths(
        arguments.strings(7, "transPaths"),
        arguments.strings(8, "codePaths"),
    )
    .with_enabled_locales(arguments.strings(9, "enabledLocales"))
    .command())
}

fn pull_command(arguments: &Arguments<'_>) -> Result<symfony_console::exception::Result<Command>> {
    let enabled_locales = arguments.strings(5, "enabledLocales");
    let enabled_locales: Vec<&str> = enabled_locales.iter().map(String::as_str).collect();
    Ok(TranslationPullCommand::command(
        arguments.providers("providerCollection")?,
        arguments.writer(1)?,
        arguments.reader(2)?,
        &arguments.string(3, "defaultLocale").unwrap_or_default(),
        arguments.strings(4, "transPaths"),
        &enabled_locales,
    ))
}

fn push_command(arguments: &Arguments<'_>) -> Result<symfony_console::exception::Result<Command>> {
    let enabled_locales = arguments.strings(3, "enabledLocales");
    let enabled_locales: Vec<&str> = enabled_locales.iter().map(String::as_str).collect();
    Ok(TranslationPushCommand::command(
        arguments.providers("providers")?,
        arguments.reader(1)?,
        arguments.strings(2, "transPaths"),
        &enabled_locales,
    ))
}

fn lint_command(arguments: &Arguments<'_>) -> Result<symfony_console::exception::Result<Command>> {
    let enabled_locales = arguments.strings(1, "enabledLocales");
    let enabled_locales: Vec<&str> = enabled_locales.iter().map(String::as_str).collect();
    let translator =
        arguments.object(0, "translator", TRANSLATOR_BAG_INTERFACE, translator_bag_of)?;
    Ok(TranslationLintCommand::command(
        translator,
        &enabled_locales,
    ))
}

fn update_sources_command(
    arguments: &Arguments<'_>,
) -> Result<symfony_console::exception::Result<Command>> {
    Ok(XliffUpdateSourcesCommand::command(
        arguments.writer(0)?,
        arguments.reader(1)?,
        &arguments.string(2, "defaultLocale").unwrap_or_default(),
        arguments.strings(3, "transPaths"),
        arguments.strings(4, "enabledLocales"),
    ))
}

type NewCommand = fn(&Arguments<'_>) -> Result<symfony_console::exception::Result<Command>>;

/// Declares to `registry` the constructors of the commands.
pub fn register_classes(registry: &mut ClassRegistry) {
    let commands: [(&'static str, NewCommand); 7] = [
        (translation_debug_command::CLASS, debug_command),
        (translation_extract_command::CLASS, extract_command),
        (translation_pull_command::CLASS, pull_command),
        (translation_push_command::CLASS, push_command),
        (translation_lint_command::CLASS, lint_command),
        (xliff_update_sources_command::CLASS, update_sources_command),
        (xliff_lint_command::CLASS, |arguments| {
            Ok(XliffLintCommand::command(
                arguments.string(0, "name").as_deref(),
                None,
                None,
                true,
            ))
        }),
    ];
    for (class, command) in commands {
        add_class(registry, class, &[], move |arguments| {
            let command = command(&Arguments { class, arguments })?
                .map_err(|e| from_thrown(e.class(), e.message()))?;
            Ok(SharedCommand::new(command).to_value())
        });
    }
}
