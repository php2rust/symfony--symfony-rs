//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\identity_translator.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/identity_translator.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services.set(
        Some("translator"),
        Some("Symfony\\Component\\Translation\\IdentityTranslator"),
    )?;
    services.alias(
        "Symfony\\Contracts\\Translation\\TranslatorInterface",
        "translator",
    )?;
    services.set(
        Some("identity_translator"),
        Some("Symfony\\Component\\Translation\\IdentityTranslator"),
    )?;

    Ok(())
}
