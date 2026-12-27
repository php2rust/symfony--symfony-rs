//! The compiler passes of symfony/translation (`DependencyInjection/*`),
//! behind the `dependency-injection` feature, and the class registry
//! constructors that create them (`new $class()` in a bundle's
//! `build()`).
//!
//! Upstream: none

pub mod data_collector_translator_pass;
pub mod extractor_services;
pub mod logging_translator_pass;
pub mod services;
pub mod translation_dumper_pass;
pub mod translation_extractor_pass;
pub mod translation_lint_command_pass;
pub mod translation_update_command_pass;
pub mod translator_pass;
pub mod translator_paths_pass;
pub mod writer_services;

pub use data_collector_translator_pass::DataCollectorTranslatorPass;
pub use logging_translator_pass::LoggingTranslatorPass;
use symfony_dependency_injection::ClassRegistry;
use symfony_dependency_injection::class_metadata::ClassMetadata;
use symfony_dependency_injection::compiler::Pass;
pub use translation_dumper_pass::TranslationDumperPass;
pub use translation_extractor_pass::TranslationExtractorPass;
pub use translation_lint_command_pass::TranslationLintCommandPass;
pub use translation_update_command_pass::TranslationUpdateCommandPass;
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
    services::register_classes(registry);
    extractor_services::register_classes(registry);
    writer_services::register_classes(registry);
    let passes: [PassFactory; 8] = [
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
