//! The service definitions of `Resources/config/object_mapper.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper Resources/config/object_mapper.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service, tagged_locator,
};
use symfony_dependency_injection::{InvalidBehavior, Result};

const CACHE_CLASS_METADATA_FACTORY: &str =
    "Symfony\\Component\\ObjectMapper\\Metadata\\CacheClassMetadataFactory";
const CACHE_ITEM_POOL_INTERFACE: &str = "Psr\\Cache\\CacheItemPoolInterface";
const CACHE_PROPERTY_METADATA_FACTORY: &str =
    "Symfony\\Component\\ObjectMapper\\Metadata\\CachePropertyMetadataFactory";
const CACHE_PROPERTY_NAME_COLLECTION_FACTORY: &str =
    "Symfony\\Component\\ObjectMapper\\Metadata\\CachePropertyNameCollectionFactory";
const ENUM_MAPPING_METADATA_FACTORY: &str =
    "Symfony\\Component\\ObjectMapper\\Metadata\\EnumMappingMetadataFactory";
const OBJECT_MAPPER: &str = "Symfony\\Component\\ObjectMapper\\ObjectMapper";
const OBJECT_MAPPER_CACHE_WARMER: &str =
    "Symfony\\Component\\ObjectMapper\\CacheWarmer\\ObjectMapperCacheWarmer";
const OBJECT_MAPPER_INTERFACE: &str = "Symfony\\Component\\ObjectMapper\\ObjectMapperInterface";
const OBJECT_MAPPER_METADATA_FACTORY_INTERFACE: &str =
    "Symfony\\Component\\ObjectMapper\\Metadata\\ObjectMapperMetadataFactoryInterface";
const PHP_ARRAY_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\PhpArrayAdapter";
const PROPERTY_READ_INFO_EXTRACTOR_INTERFACE: &str =
    "Symfony\\Component\\PropertyInfo\\PropertyReadInfoExtractorInterface";
const PROPERTY_TYPE_MAPPING_METADATA_FACTORY: &str =
    "Symfony\\Component\\ObjectMapper\\Metadata\\PropertyTypeMappingMetadataFactory";
const PROPERTY_WRITE_INFO_EXTRACTOR_INTERFACE: &str =
    "Symfony\\Component\\PropertyInfo\\PropertyWriteInfoExtractorInterface";
const REFLECTION_CLASS_METADATA_FACTORY: &str =
    "Symfony\\Component\\ObjectMapper\\Metadata\\ReflectionClassMetadataFactory";
const REFLECTION_OBJECT_MAPPER_METADATA_FACTORY: &str =
    "Symfony\\Component\\ObjectMapper\\Metadata\\ReflectionObjectMapperMetadataFactory";
const REFLECTION_PROPERTY_METADATA_FACTORY: &str =
    "Symfony\\Component\\ObjectMapper\\Metadata\\ReflectionPropertyMetadataFactory";
const REFLECTION_PROPERTY_NAME_COLLECTION_FACTORY: &str =
    "Symfony\\Component\\ObjectMapper\\Metadata\\ReflectionPropertyNameCollectionFactory";
const REVERSE_CLASS_OBJECT_MAPPER_METADATA_FACTORY: &str =
    "Symfony\\Component\\ObjectMapper\\Metadata\\ReverseClassObjectMapperMetadataFactory";

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    container.parameters().set(
        "object_mapper.metadata.cache.file",
        "%kernel.build_dir%/object_mapper.php",
    )?;
    services.set(
        Some("object_mapper.metadata_factory"),
        Some(REFLECTION_OBJECT_MAPPER_METADATA_FACTORY),
    )?;
    services.alias(
        OBJECT_MAPPER_METADATA_FACTORY_INTERFACE,
        "object_mapper.metadata_factory",
    )?;
    services
        .set(
            Some("object_mapper.metadata_factory.reverse_class"),
            Some(REVERSE_CLASS_OBJECT_MAPPER_METADATA_FACTORY),
        )?
        .decorate(
            Some("object_mapper.metadata_factory"),
            None,
            0,
            InvalidBehavior::Exception,
        )?
        .args(php_array![service(".inner"), abstract_arg("class_map")])?;
    services
        .set(
            Some("object_mapper.metadata_factory.enum"),
            Some(ENUM_MAPPING_METADATA_FACTORY),
        )?
        .decorate(
            Some("object_mapper.metadata_factory"),
            None,
            0,
            InvalidBehavior::Exception,
        )?
        .args(php_array![
            service(".inner"),
            service("property_accessor").ignore_on_invalid(),
            service(PROPERTY_READ_INFO_EXTRACTOR_INTERFACE).ignore_on_invalid(),
            service(PROPERTY_WRITE_INFO_EXTRACTOR_INTERFACE).ignore_on_invalid()
        ])?;
    services
        .set(
            Some("object_mapper.metadata_factory.property_type"),
            Some(PROPERTY_TYPE_MAPPING_METADATA_FACTORY),
        )?
        .decorate(
            Some("object_mapper.metadata_factory"),
            None,
            0,
            InvalidBehavior::Exception,
        )?
        .args(php_array![service(".inner")])?;
    services
        .set(
            Some("object_mapper.class_metadata_factory"),
            Some(REFLECTION_CLASS_METADATA_FACTORY),
        )?
        .args(php_array![service("object_mapper.metadata_factory")])?;
    services.set(
        Some("object_mapper.property_name_collection_factory"),
        Some(REFLECTION_PROPERTY_NAME_COLLECTION_FACTORY),
    )?;
    services
        .set(
            Some("object_mapper.property_metadata_factory"),
            Some(REFLECTION_PROPERTY_METADATA_FACTORY),
        )?
        .args(php_array![
            service("object_mapper.metadata_factory"),
            service("object_mapper.class_metadata_factory"),
            service("property_accessor").ignore_on_invalid(),
            service(PROPERTY_READ_INFO_EXTRACTOR_INTERFACE).ignore_on_invalid(),
            service(PROPERTY_WRITE_INFO_EXTRACTOR_INTERFACE).ignore_on_invalid()
        ])?;
    services
        .set(
            Some("object_mapper.metadata.cache_warmer"),
            Some(OBJECT_MAPPER_CACHE_WARMER),
        )?
        .args(php_array![
            abstract_arg("class_map"),
            param("object_mapper.metadata.cache.file"),
            service("object_mapper.metadata_factory"),
            service("property_accessor").ignore_on_invalid(),
            service(PROPERTY_READ_INFO_EXTRACTOR_INTERFACE).ignore_on_invalid(),
            service(PROPERTY_WRITE_INFO_EXTRACTOR_INTERFACE).ignore_on_invalid()
        ])?
        .tag("kernel.cache_warmer", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "cache.system"],
        )?;
    services
        .set(Some("cache.object_mapper"), None)?
        .parent("cache.system")?
        .private()?
        .tag("cache.pool", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "cache.system"],
        )?;
    services
        .set(
            Some("object_mapper.metadata.cache.symfony"),
            Some(CACHE_ITEM_POOL_INTERFACE),
        )?
        .factory(php_array![PHP_ARRAY_ADAPTER, "create"])?
        .args(php_array![
            param("object_mapper.metadata.cache.file"),
            service("cache.object_mapper")
        ])?;
    services
        .set(
            Some("object_mapper.metadata.cache_class_metadata_factory"),
            Some(CACHE_CLASS_METADATA_FACTORY),
        )?
        .decorate(
            Some("object_mapper.class_metadata_factory"),
            None,
            0,
            InvalidBehavior::Exception,
        )?
        .args(php_array![
            service(".inner"),
            service("object_mapper.metadata.cache.symfony")
        ])?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "cache.system"],
        )?;
    services
        .set(
            Some("object_mapper.metadata.cache_property_name_collection_factory"),
            Some(CACHE_PROPERTY_NAME_COLLECTION_FACTORY),
        )?
        .decorate(
            Some("object_mapper.property_name_collection_factory"),
            None,
            0,
            InvalidBehavior::Exception,
        )?
        .args(php_array![
            service(".inner"),
            service("object_mapper.metadata.cache.symfony")
        ])?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "cache.system"],
        )?;
    services
        .set(
            Some("object_mapper.metadata.cache_property_metadata_factory"),
            Some(CACHE_PROPERTY_METADATA_FACTORY),
        )?
        .decorate(
            Some("object_mapper.property_metadata_factory"),
            None,
            0,
            InvalidBehavior::Exception,
        )?
        .args(php_array![
            service(".inner"),
            service("object_mapper.metadata.cache.symfony"),
            service("object_mapper.property_name_collection_factory")
        ])?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "cache.system"],
        )?;
    services
        .set(Some("object_mapper"), Some(OBJECT_MAPPER))?
        .args(php_array![
            service("object_mapper.metadata_factory"),
            service("property_accessor").ignore_on_invalid(),
            tagged_locator(
                "object_mapper.transform_callable",
                None,
                PhpArray::new(),
                true
            ),
            tagged_locator(
                "object_mapper.condition_callable",
                None,
                PhpArray::new(),
                true
            ),
            Value::Null,
            service("object_mapper.class_metadata_factory"),
            service("object_mapper.property_name_collection_factory"),
            service("object_mapper.property_metadata_factory")
        ])?;
    services.alias(OBJECT_MAPPER_INTERFACE, "object_mapper")?;

    Ok(())
}
