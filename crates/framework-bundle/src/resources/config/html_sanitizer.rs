//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\html_sanitizer.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/html_sanitizer.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("html_sanitizer.config.default"),
            Some("Symfony\\Component\\HtmlSanitizer\\HtmlSanitizerConfig"),
        )?
        .call("allowSafeElements", PhpArray::new(), true)?;
    services
        .set(
            Some("html_sanitizer.sanitizer.default"),
            Some("Symfony\\Component\\HtmlSanitizer\\HtmlSanitizer"),
        )?
        .args(php_array![service("html_sanitizer.config.default")])?
        .tag("html_sanitizer", php_array!["sanitizer" => "default"])?;
    services.alias("html_sanitizer", "html_sanitizer.sanitizer.default")?;
    services.alias(
        "Symfony\\Component\\HtmlSanitizer\\HtmlSanitizerInterface",
        "html_sanitizer",
    )?;

    Ok(())
}
