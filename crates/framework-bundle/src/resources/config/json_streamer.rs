//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\json_streamer.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/json_streamer.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service, tagged_locator,
};
use symfony_dependency_injection::{InvalidBehavior, Result};

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    // stream reader/writer
    services
        .set(
            Some("json_streamer.stream_writer"),
            Some("Symfony\\Component\\JsonStreamer\\JsonStreamWriter"),
        )?
        .args(php_array![
            abstract_arg("value transformers"),
            service("json_streamer.write.property_metadata_loader"),
            param(".json_streamer.stream_writers_dir"),
            service("config_cache_factory").ignore_on_invalid(),
            param(".json_streamer.default_options"),
        ])?;
    services
        .set(
            Some("json_streamer.stream_reader"),
            Some("Symfony\\Component\\JsonStreamer\\JsonStreamReader"),
        )?
        .args(php_array![
            abstract_arg("value transformers"),
            service("json_streamer.read.property_metadata_loader"),
            param(".json_streamer.stream_readers_dir"),
            service("config_cache_factory").ignore_on_invalid(),
            param(".json_streamer.default_options"),
        ])?;
    services.alias(
        "Symfony\\Component\\JsonStreamer\\JsonStreamWriter",
        "json_streamer.stream_writer",
    )?;
    services.alias(
        "Symfony\\Component\\JsonStreamer\\JsonStreamReader",
        "json_streamer.stream_reader",
    )?;
    // metadata
    services
        .set(
            Some("json_streamer.write.property_metadata_loader"),
            Some("Symfony\\Component\\JsonStreamer\\Mapping\\PropertyMetadataLoader"),
        )?
        .args(php_array![service("type_info.resolver")])?;
    services
        .set(
            Some(".json_streamer.write.property_metadata_loader.generic"),
            Some("Symfony\\Component\\JsonStreamer\\Mapping\\GenericTypePropertyMetadataLoader"),
        )?
        .decorate(
            Some("json_streamer.write.property_metadata_loader"),
            None,
            0,
            InvalidBehavior::Exception,
        )?
        .args(php_array![
            service(".inner"),
            service("type_info.type_context_factory"),
        ])?;
    services
        .set(Some(".json_streamer.write.property_metadata_loader.date_time"), Some("Symfony\\Component\\JsonStreamer\\Mapping\\Write\\DateTimeTypePropertyMetadataLoader"))?
        .decorate(Some("json_streamer.write.property_metadata_loader"), None, 0, InvalidBehavior::Exception)?
        .args(php_array![service(".inner")])?
        .deprecate("symfony/json-streamer", "8.1", "The \"%service_id%\" is deprecated. Date times are handled as value objects.")?;
    services
        .set(
            Some(".json_streamer.write.property_metadata_loader.attribute"),
            Some(
                "Symfony\\Component\\JsonStreamer\\Mapping\\Write\\AttributePropertyMetadataLoader",
            ),
        )?
        .decorate(
            Some("json_streamer.write.property_metadata_loader"),
            None,
            0,
            InvalidBehavior::Exception,
        )?
        .args(php_array![
            service(".inner"),
            tagged_locator(
                "json_streamer.property_value_transformer",
                None,
                PhpArray::new(),
                true
            ),
            service("type_info.resolver"),
        ])?;
    services
        .set(
            Some("json_streamer.read.property_metadata_loader"),
            Some("Symfony\\Component\\JsonStreamer\\Mapping\\PropertyMetadataLoader"),
        )?
        .args(php_array![service("type_info.resolver")])?;
    services
        .set(
            Some(".json_streamer.read.property_metadata_loader.generic"),
            Some("Symfony\\Component\\JsonStreamer\\Mapping\\GenericTypePropertyMetadataLoader"),
        )?
        .decorate(
            Some("json_streamer.read.property_metadata_loader"),
            None,
            0,
            InvalidBehavior::Exception,
        )?
        .args(php_array![
            service(".inner"),
            service("type_info.type_context_factory"),
        ])?;
    services
        .set(Some(".json_streamer.read.property_metadata_loader.date_time"), Some("Symfony\\Component\\JsonStreamer\\Mapping\\Read\\DateTimeTypePropertyMetadataLoader"))?
        .decorate(Some("json_streamer.read.property_metadata_loader"), None, 0, InvalidBehavior::Exception)?
        .args(php_array![service(".inner")])?
        .deprecate("symfony/json-streamer", "8.1", "The \"%service_id%\" is deprecated. Date times are handled as value objects.")?;
    services
        .set(
            Some(".json_streamer.read.property_metadata_loader.attribute"),
            Some(
                "Symfony\\Component\\JsonStreamer\\Mapping\\Read\\AttributePropertyMetadataLoader",
            ),
        )?
        .decorate(
            Some("json_streamer.read.property_metadata_loader"),
            None,
            0,
            InvalidBehavior::Exception,
        )?
        .args(php_array![
            service(".inner"),
            tagged_locator(
                "json_streamer.property_value_transformer",
                None,
                PhpArray::new(),
                true
            ),
            service("type_info.resolver"),
        ])?;
    // transformers
    services
        .set(Some("json_streamer.value_transformer.date_time_to_string"), Some("Symfony\\Component\\JsonStreamer\\ValueTransformer\\DateTimeToStringValueTransformer"))?
        .tag("json_streamer.value_transformer", PhpArray::new())?
        .deprecate("symfony/json-streamer", "8.1", "The \"%service_id%\" is deprecated. Date times will be transformed thanks to \"Symfony\\Component\\JsonStreamer\\Transformer\\DateTimeValueObjectTransformer\" instead.")?;
    services
        .set(Some("json_streamer.value_transformer.string_to_date_time"), Some("Symfony\\Component\\JsonStreamer\\ValueTransformer\\StringToDateTimeValueTransformer"))?
        .tag("json_streamer.value_transformer", PhpArray::new())?
        .deprecate("symfony/json-streamer", "8.1", "The \"%service_id%\" is deprecated. Date times will be transformed thanks to \"Symfony\\Component\\JsonStreamer\\Transformer\\DateTimeValueObjectTransformer\" instead.")?;
    services
        .set(
            Some(".json_streamer.value_object_transformer.date_time"),
            Some("Symfony\\Component\\JsonStreamer\\Transformer\\DateTimeValueObjectTransformer"),
        )?
        .tag("json_streamer.value_object_transformer", PhpArray::new())?;
    services
        .set(
            Some(".json_streamer.value_object_transformer.date_interval"),
            Some(
                "Symfony\\Component\\JsonStreamer\\Transformer\\DateIntervalValueObjectTransformer",
            ),
        )?
        .tag("json_streamer.value_object_transformer", PhpArray::new())?;
    services
        .set(
            Some(".json_streamer.value_object_transformer.date_time_zone"),
            Some(
                "Symfony\\Component\\JsonStreamer\\Transformer\\DateTimeZoneValueObjectTransformer",
            ),
        )?
        .tag("json_streamer.value_object_transformer", PhpArray::new())?;
    // cache
    services
        .set(
            Some(".json_streamer.cache_warmer.streamer"),
            Some("Symfony\\Component\\JsonStreamer\\CacheWarmer\\StreamerCacheWarmer"),
        )?
        .args(php_array![
            abstract_arg("streamable"),
            service("json_streamer.write.property_metadata_loader"),
            service("json_streamer.read.property_metadata_loader"),
            param(".json_streamer.stream_writers_dir"),
            param(".json_streamer.stream_readers_dir"),
            service("logger").ignore_on_invalid(),
            service("config_cache_factory").ignore_on_invalid(),
            abstract_arg("value transformers"),
        ])?
        .tag("kernel.cache_warmer", PhpArray::new())?;

    Ok(())
}
