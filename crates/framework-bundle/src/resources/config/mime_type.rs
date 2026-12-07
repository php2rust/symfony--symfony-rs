//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\mime_type.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/mime_type.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php_value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("mime_types"),
            Some("Symfony\\Component\\Mime\\MimeTypes"),
        )?
        .call("setDefault", php_array![service("mime_types")], false)?;
    services.alias("Symfony\\Component\\Mime\\MimeTypesInterface", "mime_types")?;
    services.alias(
        "Symfony\\Component\\Mime\\MimeTypeGuesserInterface",
        "mime_types",
    )?;

    Ok(())
}
