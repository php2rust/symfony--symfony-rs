//! The service definitions of `Resources/config/console.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Resources/config/console.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service,
};

const TRANSLATION_DEBUG_COMMAND: &str =
    "Symfony\\Component\\Translation\\Command\\TranslationDebugCommand";
const TRANSLATION_EXTRACT_COMMAND: &str =
    "Symfony\\Component\\Translation\\Command\\TranslationExtractCommand";
const TRANSLATION_LINT_COMMAND: &str =
    "Symfony\\Component\\Translation\\Command\\TranslationLintCommand";
const TRANSLATION_PULL_COMMAND: &str =
    "Symfony\\Component\\Translation\\Command\\TranslationPullCommand";
const TRANSLATION_PUSH_COMMAND: &str =
    "Symfony\\Component\\Translation\\Command\\TranslationPushCommand";
const XLIFF_UPDATE_SOURCES_COMMAND: &str =
    "Symfony\\Component\\Translation\\Command\\XliffUpdateSourcesCommand";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("console.command.translation_debug"),
            Some(TRANSLATION_DEBUG_COMMAND),
        )?
        .args(php_array![
            service("kernel"),
            service("translator"),
            service("translation.reader"),
            service("translation.extractor"),
            param("translator.default_path"),
            Value::Null,
            abstract_arg("the paths translations are read from"),
            PhpArray::new(),
            param("kernel.enabled_locales")
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.translation_extract"),
            Some(TRANSLATION_EXTRACT_COMMAND),
        )?
        .args(php_array![
            service("kernel"),
            service("translation.writer"),
            service("translation.reader"),
            service("translation.extractor"),
            param("kernel.default_locale"),
            param("translator.default_path"),
            Value::Null,
            abstract_arg("the paths translations are read from"),
            PhpArray::new(),
            param("kernel.enabled_locales")
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.translation_pull"),
            Some(TRANSLATION_PULL_COMMAND),
        )?
        .args(php_array![
            service("translation.provider_collection"),
            service("translation.writer"),
            service("translation.reader"),
            param("kernel.default_locale"),
            abstract_arg("the paths translations are read from"),
            PhpArray::new()
        ])?
        .tag(
            "console.command",
            php_array!["command" => "translation:pull"],
        )?;
    services
        .set(
            Some("console.command.translation_push"),
            Some(TRANSLATION_PUSH_COMMAND),
        )?
        .args(php_array![
            service("translation.provider_collection"),
            service("translation.reader"),
            abstract_arg("the paths translations are read from"),
            PhpArray::new()
        ])?
        .tag(
            "console.command",
            php_array!["command" => "translation:push"],
        )?;
    services
        .set(
            Some("console.command.translation_lint"),
            Some(TRANSLATION_LINT_COMMAND),
        )?
        .args(php_array![
            service("translator"),
            param("kernel.enabled_locales")
        ])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(
            Some("console.command.translation_xliff_update_sources"),
            Some(XLIFF_UPDATE_SOURCES_COMMAND),
        )?
        .args(php_array![
            service("translation.writer"),
            service("translation.reader"),
            param("kernel.default_locale"),
            abstract_arg("the paths the sources are updated in"),
            param("kernel.enabled_locales")
        ])?
        .tag("console.command", PhpArray::new())?;

    Ok(())
}
