//! The service definitions of `Resources/config/property_info.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/property-info Resources/config/property_info.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, service, tagged_iterator,
};
use symfony_dependency_injection::{InvalidBehavior, Result};

const CONSTRUCTOR_EXTRACTOR: &str =
    "Symfony\\Component\\PropertyInfo\\Extractor\\ConstructorExtractor";
const PHP_ARRAY_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\PhpArrayAdapter";
const PROPERTY_ACCESS_EXTRACTOR_INTERFACE: &str =
    "Symfony\\Component\\PropertyInfo\\PropertyAccessExtractorInterface";
const PROPERTY_DESCRIPTION_EXTRACTOR_INTERFACE: &str =
    "Symfony\\Component\\PropertyInfo\\PropertyDescriptionExtractorInterface";
const PROPERTY_INFO_CACHE_EXTRACTOR: &str =
    "Symfony\\Component\\PropertyInfo\\PropertyInfoCacheExtractor";
const PROPERTY_INFO_CACHE_WARMER: &str =
    "Symfony\\Component\\PropertyInfo\\CacheWarmer\\PropertyInfoCacheWarmer";
const PROPERTY_INFO_EXTRACTOR: &str = "Symfony\\Component\\PropertyInfo\\PropertyInfoExtractor";
const PROPERTY_INFO_EXTRACTOR_INTERFACE: &str =
    "Symfony\\Component\\PropertyInfo\\PropertyInfoExtractorInterface";
const PROPERTY_INITIALIZABLE_EXTRACTOR_INTERFACE: &str =
    "Symfony\\Component\\PropertyInfo\\PropertyInitializableExtractorInterface";
const PROPERTY_LIST_EXTRACTOR_INTERFACE: &str =
    "Symfony\\Component\\PropertyInfo\\PropertyListExtractorInterface";
const PROPERTY_NAME_EXTRACTOR_INTERFACE: &str =
    "Symfony\\Component\\PropertyInfo\\PropertyNameExtractorInterface";
const PROPERTY_READ_INFO_EXTRACTOR_INTERFACE: &str =
    "Symfony\\Component\\PropertyInfo\\PropertyReadInfoExtractorInterface";
const PROPERTY_TYPE_EXTRACTOR_INTERFACE: &str =
    "Symfony\\Component\\PropertyInfo\\PropertyTypeExtractorInterface";
const PROPERTY_WRITE_INFO_EXTRACTOR_INTERFACE: &str =
    "Symfony\\Component\\PropertyInfo\\PropertyWriteInfoExtractorInterface";
const REFLECTION_EXTRACTOR: &str =
    "Symfony\\Component\\PropertyInfo\\Extractor\\ReflectionExtractor";

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(Some("property_info"), Some(PROPERTY_INFO_EXTRACTOR))?
        .args(php_array![
            PhpArray::new(),
            PhpArray::new(),
            PhpArray::new(),
            PhpArray::new(),
            PhpArray::new()
        ])?;
    services.alias(PROPERTY_ACCESS_EXTRACTOR_INTERFACE, "property_info")?;
    services.alias(PROPERTY_DESCRIPTION_EXTRACTOR_INTERFACE, "property_info")?;
    services.alias(PROPERTY_INFO_EXTRACTOR_INTERFACE, "property_info")?;
    services.alias(PROPERTY_TYPE_EXTRACTOR_INTERFACE, "property_info")?;
    services.alias(PROPERTY_LIST_EXTRACTOR_INTERFACE, "property_info")?;
    services.alias(PROPERTY_INITIALIZABLE_EXTRACTOR_INTERFACE, "property_info")?;
    services.alias(PROPERTY_NAME_EXTRACTOR_INTERFACE, "property_info")?;
    services
        .set(Some("cache.property_info"), None)?
        .parent("cache.system")?
        .private()?
        .tag("cache.pool", PhpArray::new())?;
    services
        .set(Some("property_info.cache.adapter"), Some(PHP_ARRAY_ADAPTER))?
        .factory(php_array![PHP_ARRAY_ADAPTER, "create"])?
        .args(php_array![
            "%kernel.build_dir%/property_info.php",
            service("cache.property_info")
        ])?;
    services
        .set(
            Some("property_info.cache"),
            Some(PROPERTY_INFO_CACHE_EXTRACTOR),
        )?
        .decorate(Some("property_info"), None, 0, InvalidBehavior::Exception)?
        .args(php_array![
            service("property_info.cache.inner"),
            service("property_info.cache.adapter")
        ])?;
    services
        .set(
            Some("property_info.cache_warmer"),
            Some(PROPERTY_INFO_CACHE_WARMER),
        )?
        .args(php_array![
            service("property_info.cache.inner"),
            PhpArray::new(),
            "%kernel.build_dir%/property_info.php",
            tagged_iterator(
                "property_info.warmup_class_provider",
                None,
                PhpArray::new(),
                true
            )
        ])?
        .tag("kernel.cache_warmer", php_array!["priority" => 100])?;
    services
        .set(
            Some("property_info.reflection_extractor"),
            Some(REFLECTION_EXTRACTOR),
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
        )?
        .tag(
            "property_info.name_extractor",
            php_array!["priority" => -1000],
        )?;
    services.alias(
        PROPERTY_READ_INFO_EXTRACTOR_INTERFACE,
        "property_info.reflection_extractor",
    )?;
    services.alias(
        PROPERTY_WRITE_INFO_EXTRACTOR_INTERFACE,
        "property_info.reflection_extractor",
    )?;
    services
        .set(
            Some("property_info.constructor_extractor"),
            Some(CONSTRUCTOR_EXTRACTOR),
        )?
        .args(php_array![PhpArray::new()])?
        .tag(
            "property_info.type_extractor",
            php_array!["priority" => -999],
        )?;

    Ok(())
}
