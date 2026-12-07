//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\property_access.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/property_access.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php_value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, service,
};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("property_accessor"),
            Some("Symfony\\Component\\PropertyAccess\\PropertyAccessor"),
        )?
        .args(php_array![
            abstract_arg("magic methods allowed, set by the extension"),
            abstract_arg("throw exceptions, set by the extension"),
            service("cache.property_access").ignore_on_invalid(),
            service("Symfony\\Component\\PropertyInfo\\PropertyReadInfoExtractorInterface")
                .null_on_invalid(),
            service("Symfony\\Component\\PropertyInfo\\PropertyWriteInfoExtractorInterface")
                .null_on_invalid(),
        ])?;
    services.alias(
        "Symfony\\Component\\PropertyAccess\\PropertyAccessorInterface",
        "property_accessor",
    )?;

    Ok(())
}
