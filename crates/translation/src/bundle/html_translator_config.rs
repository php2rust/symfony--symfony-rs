//! The service definitions of `Resources/config/html_translator.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Resources/config/html_translator.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, param, service};

const HTML_TRANSLATOR: &str = "Symfony\\Component\\Translation\\HtmlTranslator";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(Some("translator.html"), Some(HTML_TRANSLATOR))?
        .args(php_array![service("translator"), param("kernel.charset")])?;
    services.alias(HTML_TRANSLATOR, "translator.html")?;

    Ok(())
}
