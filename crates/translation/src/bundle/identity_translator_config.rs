//! The service definitions of `Resources/config/identity_translator.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Resources/config/identity_translator.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;

const IDENTITY_TRANSLATOR: &str = "Symfony\\Component\\Translation\\IdentityTranslator";
const TRANSLATOR_INTERFACE: &str = "Symfony\\Contracts\\Translation\\TranslatorInterface";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services.set(Some("translator"), Some(IDENTITY_TRANSLATOR))?;
    services.alias(TRANSLATOR_INTERFACE, "translator")?;
    services.set(Some("identity_translator"), Some(IDENTITY_TRANSLATOR))?;

    Ok(())
}
