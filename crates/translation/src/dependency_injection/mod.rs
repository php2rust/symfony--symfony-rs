//! The compiler passes of symfony/translation (`DependencyInjection/*`),
//! behind the `dependency-injection` feature, and the class registry
//! constructors that create them (`new $class()` in a bundle's
//! `build()`).
//!
//! Upstream: none

pub mod data_collector_translator_pass;
pub mod extractor_services;
pub mod logging_translator_pass;
pub mod provider_services;
mod remove_missing_dependencies_pass;
pub mod services;
mod translation_dumper_pass;
pub mod translation_extractor_pass;
pub mod translation_lint_command_pass;
pub mod translation_update_command_pass;
pub mod translator;
pub mod translator_object;
mod translator_pass;
pub mod translator_paths_pass;
pub mod writer_services;

pub use data_collector_translator_pass::DataCollectorTranslatorPass;
pub use logging_translator_pass::LoggingTranslatorPass;
pub use remove_missing_dependencies_pass::RemoveMissingDependenciesPass;
use symfony_dependency_injection::ClassRegistry;
use symfony_dependency_injection::bundle_support::service::add_interfaces;
use symfony_dependency_injection::class_metadata::ClassMetadata;
use symfony_dependency_injection::compiler::Pass;
pub use translation_dumper_pass::TranslationDumperPass;
pub use translation_extractor_pass::TranslationExtractorPass;
pub use translation_lint_command_pass::TranslationLintCommandPass;
pub use translation_update_command_pass::TranslationUpdateCommandPass;
pub use translator::Translator;
pub use translator_pass::TranslatorPass;
pub use translator_paths_pass::TranslatorPathsPass;

/// `Symfony\Contracts\Translation\TranslatorInterface`.
pub const TRANSLATOR_INTERFACE: &str = "Symfony\\Contracts\\Translation\\TranslatorInterface";

/// `Symfony\Component\Translation\TranslatorBagInterface`.
pub const TRANSLATOR_BAG_INTERFACE: &str =
    "Symfony\\Component\\Translation\\TranslatorBagInterface";

/// A pass class and the function that makes it.
type PassFactory = (&'static str, fn() -> Pass);

/// Declares to `registry` the constructors of the compiler passes and of
/// the services (`services::register_classes`).
pub fn register_classes(registry: &mut ClassRegistry) {
    add_interfaces(
        registry,
        &[
            TRANSLATOR_INTERFACE,
            TRANSLATOR_BAG_INTERFACE,
            services::LOCALE_AWARE_INTERFACE,
            "Symfony\\Component\\HttpKernel\\CacheWarmer\\CacheWarmerInterface",
            "Symfony\\Component\\HttpKernel\\CacheWarmer\\WarmableInterface",
            "Symfony\\Contracts\\Service\\ServiceSubscriberInterface",
        ],
    );
    services::register_classes(registry);
    extractor_services::register_classes(registry);
    writer_services::register_classes(registry);
    provider_services::register_classes(registry);
    translator_object::register_classes(registry);
    crate::command::services::register_classes(registry);
    crate::translations_cache_warmer::register_classes(registry);
    register_installed_classes(registry);
    let passes: [PassFactory; 9] = [
        (RemoveMissingDependenciesPass::CLASS, || {
            Pass::new(RemoveMissingDependenciesPass::new())
        }),
        (DataCollectorTranslatorPass::CLASS, || {
            Pass::new(DataCollectorTranslatorPass)
        }),
        (LoggingTranslatorPass::CLASS, || {
            Pass::new(LoggingTranslatorPass)
        }),
        (TranslationDumperPass::CLASS, || {
            Pass::new(TranslationDumperPass)
        }),
        (TranslationExtractorPass::CLASS, || {
            Pass::new(TranslationExtractorPass)
        }),
        (TranslationLintCommandPass::CLASS, || {
            Pass::new(TranslationLintCommandPass::new())
        }),
        (TranslationUpdateCommandPass::CLASS, || {
            Pass::new(TranslationUpdateCommandPass::new())
        }),
        (TranslatorPass::CLASS, || Pass::new(TranslatorPass)),
        (TranslatorPathsPass::CLASS, || {
            Pass::new(TranslatorPathsPass::new())
        }),
    ];
    for (class, pass) in passes {
        let metadata = registry
            .class(class)
            .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
            .with_constructor(move |_| Ok(pass().to_value()));
        registry.add_class(metadata);
    }
}

/// Declares the installed classes that `TranslationBundle` looks for.
fn register_installed_classes(registry: &mut ClassRegistry) {
    const APPLICATION: &str = "Symfony\\Component\\Console\\Application";
    if registry.class(APPLICATION).is_none() {
        registry.add_class(ClassMetadata::class(APPLICATION));
    }
    // PhpAstExtractor's parser is the crate's own.
    #[cfg(feature = "php-ast")]
    if registry.class("PhpParser\\Parser").is_none() {
        registry.add_class(ClassMetadata::interface("PhpParser\\Parser"));
    }
}
