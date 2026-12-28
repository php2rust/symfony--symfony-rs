//! The service definitions of `Resources/config/property_access.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/property-access Resources/config/property_access.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, service,
};

const PROPERTY_ACCESSOR: &str = "Symfony\\Component\\PropertyAccess\\PropertyAccessor";
const PROPERTY_ACCESSOR_INTERFACE: &str =
    "Symfony\\Component\\PropertyAccess\\PropertyAccessorInterface";
const PROPERTY_READ_INFO_EXTRACTOR_INTERFACE: &str =
    "Symfony\\Component\\PropertyInfo\\PropertyReadInfoExtractorInterface";
const PROPERTY_WRITE_INFO_EXTRACTOR_INTERFACE: &str =
    "Symfony\\Component\\PropertyInfo\\PropertyWriteInfoExtractorInterface";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(Some("property_accessor"), Some(PROPERTY_ACCESSOR))?
        .args(php_array![
            abstract_arg("magic methods allowed, set by the extension"),
            abstract_arg("throw exceptions, set by the extension"),
            service("cache.property_access").ignore_on_invalid(),
            service(PROPERTY_READ_INFO_EXTRACTOR_INTERFACE).null_on_invalid(),
            service(PROPERTY_WRITE_INFO_EXTRACTOR_INTERFACE).null_on_invalid(),
            abstract_arg("wildcard reads, set by the extension")
        ])?;
    services.alias(PROPERTY_ACCESSOR_INTERFACE, "property_accessor")?;

    Ok(())
}
