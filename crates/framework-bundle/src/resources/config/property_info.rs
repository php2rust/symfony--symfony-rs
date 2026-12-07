//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\property_info.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/property_info.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};
use symfony_dependency_injection::{InvalidBehavior, Result};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("property_info"),
            Some("Symfony\\Component\\PropertyInfo\\PropertyInfoExtractor"),
        )?
        .args(php_array![
            PhpArray::new(),
            PhpArray::new(),
            PhpArray::new(),
            PhpArray::new(),
            PhpArray::new(),
        ])?;
    services.alias(
        "Symfony\\Component\\PropertyInfo\\PropertyAccessExtractorInterface",
        "property_info",
    )?;
    services.alias(
        "Symfony\\Component\\PropertyInfo\\PropertyDescriptionExtractorInterface",
        "property_info",
    )?;
    services.alias(
        "Symfony\\Component\\PropertyInfo\\PropertyInfoExtractorInterface",
        "property_info",
    )?;
    services.alias(
        "Symfony\\Component\\PropertyInfo\\PropertyTypeExtractorInterface",
        "property_info",
    )?;
    services.alias(
        "Symfony\\Component\\PropertyInfo\\PropertyListExtractorInterface",
        "property_info",
    )?;
    services.alias(
        "Symfony\\Component\\PropertyInfo\\PropertyInitializableExtractorInterface",
        "property_info",
    )?;
    services
        .set(
            Some("property_info.cache"),
            Some("Symfony\\Component\\PropertyInfo\\PropertyInfoCacheExtractor"),
        )?
        .decorate(Some("property_info"), None, 0, InvalidBehavior::Exception)?
        .args(php_array![
            service("property_info.cache.inner"),
            service("cache.property_info"),
        ])?;
    // Extractor
    services
        .set(
            Some("property_info.reflection_extractor"),
            Some("Symfony\\Component\\PropertyInfo\\Extractor\\ReflectionExtractor"),
        )?
        .tag(
            "property_info.list_extractor",
            php_array!["priority" => -1000],
        )?
        .tag(
            "property_info.type_extractor",
            php_array!["priority" => -1002],
        )?
        .tag(
            "property_info.constructor_extractor",
            php_array!["priority" => -1002],
        )?
        .tag(
            "property_info.access_extractor",
            php_array!["priority" => -1000],
        )?
        .tag(
            "property_info.initializable_extractor",
            php_array!["priority" => -1000],
        )?;
    services.alias(
        "Symfony\\Component\\PropertyInfo\\PropertyReadInfoExtractorInterface",
        "property_info.reflection_extractor",
    )?;
    services.alias(
        "Symfony\\Component\\PropertyInfo\\PropertyWriteInfoExtractorInterface",
        "property_info.reflection_extractor",
    )?;
    services
        .set(
            Some("property_info.constructor_extractor"),
            Some("Symfony\\Component\\PropertyInfo\\Extractor\\ConstructorExtractor"),
        )?
        .args(php_array![PhpArray::new()])?
        .tag(
            "property_info.type_extractor",
            php_array!["priority" => -999],
        )?;

    Ok(())
}
