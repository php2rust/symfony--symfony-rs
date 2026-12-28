//! The service definitions of `Resources/config/html_sanitizer.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/html-sanitizer Resources/config/html_sanitizer.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

const HTML_SANITIZER: &str = "Symfony\\Component\\HtmlSanitizer\\HtmlSanitizer";
const HTML_SANITIZER_CONFIG: &str = "Symfony\\Component\\HtmlSanitizer\\HtmlSanitizerConfig";
const HTML_SANITIZER_INTERFACE: &str = "Symfony\\Component\\HtmlSanitizer\\HtmlSanitizerInterface";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("html_sanitizer.config.default"),
            Some(HTML_SANITIZER_CONFIG),
        )?
        .call("allowSafeElements", PhpArray::new(), true)?;
    services
        .set(
            Some("html_sanitizer.sanitizer.default"),
            Some(HTML_SANITIZER),
        )?
        .args(php_array![service("html_sanitizer.config.default")])?
        .tag("html_sanitizer", php_array!["sanitizer" => "default"])?;
    services.alias("html_sanitizer", "html_sanitizer.sanitizer.default")?;
    services.alias(HTML_SANITIZER_INTERFACE, "html_sanitizer")?;

    Ok(())
}
