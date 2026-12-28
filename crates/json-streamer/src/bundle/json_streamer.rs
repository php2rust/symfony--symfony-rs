//! The service definitions of `Resources/config/json_streamer.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer Resources/config/json_streamer.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service, tagged_locator,
};
use symfony_dependency_injection::{InvalidBehavior, Result};

const ATTRIBUTE_PROPERTY_METADATA_LOADER: &str =
    "Symfony\\Component\\JsonStreamer\\Mapping\\Write\\AttributePropertyMetadataLoader";
const BC_MATH_NUMBER_VALUE_OBJECT_TRANSFORMER: &str =
    "Symfony\\Component\\JsonStreamer\\Transformer\\BcMathNumberValueObjectTransformer";
const DATE_INTERVAL_VALUE_OBJECT_TRANSFORMER: &str =
    "Symfony\\Component\\JsonStreamer\\Transformer\\DateIntervalValueObjectTransformer";
const DATE_TIME_TO_STRING_VALUE_TRANSFORMER: &str =
    "Symfony\\Component\\JsonStreamer\\ValueTransformer\\DateTimeToStringValueTransformer";
const DATE_TIME_VALUE_OBJECT_TRANSFORMER: &str =
    "Symfony\\Component\\JsonStreamer\\Transformer\\DateTimeValueObjectTransformer";
const DATE_TIME_ZONE_VALUE_OBJECT_TRANSFORMER: &str =
    "Symfony\\Component\\JsonStreamer\\Transformer\\DateTimeZoneValueObjectTransformer";
const GENERIC_TYPE_PROPERTY_METADATA_LOADER: &str =
    "Symfony\\Component\\JsonStreamer\\Mapping\\GenericTypePropertyMetadataLoader";
const GMP_NUMBER_VALUE_OBJECT_TRANSFORMER: &str =
    "Symfony\\Component\\JsonStreamer\\Transformer\\GmpNumberValueObjectTransformer";
const JSON_STREAM_READER: &str = "Symfony\\Component\\JsonStreamer\\JsonStreamReader";
const JSON_STREAM_WRITER: &str = "Symfony\\Component\\JsonStreamer\\JsonStreamWriter";
const PROPERTY_METADATA_LOADER: &str =
    "Symfony\\Component\\JsonStreamer\\Mapping\\PropertyMetadataLoader";
const READ_ATTRIBUTE_PROPERTY_METADATA_LOADER: &str =
    "Symfony\\Component\\JsonStreamer\\Mapping\\Read\\AttributePropertyMetadataLoader";
const STREAMER_CACHE_WARMER: &str =
    "Symfony\\Component\\JsonStreamer\\CacheWarmer\\StreamerCacheWarmer";
const STREAM_READER_INTERFACE: &str = "Symfony\\Component\\JsonStreamer\\StreamReaderInterface";
const STREAM_WRITER_INTERFACE: &str = "Symfony\\Component\\JsonStreamer\\StreamWriterInterface";
const STRING_TO_DATE_TIME_VALUE_TRANSFORMER: &str =
    "Symfony\\Component\\JsonStreamer\\ValueTransformer\\StringToDateTimeValueTransformer";
const ULID_VALUE_OBJECT_TRANSFORMER: &str =
    "Symfony\\Component\\JsonStreamer\\Transformer\\UlidValueObjectTransformer";
const UUID_VALUE_OBJECT_TRANSFORMER: &str =
    "Symfony\\Component\\JsonStreamer\\Transformer\\UuidValueObjectTransformer";

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("json_streamer.stream_writer"),
            Some(JSON_STREAM_WRITER),
        )?
        .args(php_array![
            abstract_arg("value transformers"),
            service("json_streamer.write.property_metadata_loader"),
            param(".json_streamer.stream_writers_dir"),
            service("config_cache_factory").ignore_on_invalid(),
            param(".json_streamer.default_options")
        ])?;
    services
        .set(
            Some("json_streamer.stream_reader"),
            Some(JSON_STREAM_READER),
        )?
        .args(php_array![
            abstract_arg("value transformers"),
            service("json_streamer.read.property_metadata_loader"),
            param(".json_streamer.stream_readers_dir"),
            service("config_cache_factory").ignore_on_invalid(),
            param(".json_streamer.default_options")
        ])?;
    services.alias(STREAM_WRITER_INTERFACE, "json_streamer.stream_writer")?;
    services.alias(STREAM_READER_INTERFACE, "json_streamer.stream_reader")?;
    services
        .alias(JSON_STREAM_WRITER, "json_streamer.stream_writer")?
        .deprecate(
            "symfony/json-streamer",
            "8.2",
            concat!(
                "The \"%alias_id%\" alias is deprecated, use ",
                "\"Symfony\\Component\\JsonStreamer\\StreamWriterInterface\" ",
                "instead."
            ),
        )?;
    services
        .alias(JSON_STREAM_READER, "json_streamer.stream_reader")?
        .deprecate(
            "symfony/json-streamer",
            "8.2",
            concat!(
                "The \"%alias_id%\" alias is deprecated, use ",
                "\"Symfony\\Component\\JsonStreamer\\StreamReaderInterface\" ",
                "instead."
            ),
        )?;
    services
        .set(
            Some("json_streamer.write.property_metadata_loader"),
            Some(PROPERTY_METADATA_LOADER),
        )?
        .args(php_array![service("type_info.resolver")])?;
    services
        .set(
            Some(".json_streamer.write.property_metadata_loader.generic"),
            Some(GENERIC_TYPE_PROPERTY_METADATA_LOADER),
        )?
        .decorate(
            Some("json_streamer.write.property_metadata_loader"),
            None,
            0,
            InvalidBehavior::Exception,
        )?
        .args(php_array![
            service(".inner"),
            service("type_info.type_context_factory")
        ])?;
    services
        .set(
            Some(".json_streamer.write.property_metadata_loader.attribute"),
            Some(ATTRIBUTE_PROPERTY_METADATA_LOADER),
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
            service("type_info.resolver")
        ])?;
    services
        .set(
            Some("json_streamer.read.property_metadata_loader"),
            Some(PROPERTY_METADATA_LOADER),
        )?
        .args(php_array![service("type_info.resolver")])?;
    services
        .set(
            Some(".json_streamer.read.property_metadata_loader.generic"),
            Some(GENERIC_TYPE_PROPERTY_METADATA_LOADER),
        )?
        .decorate(
            Some("json_streamer.read.property_metadata_loader"),
            None,
            0,
            InvalidBehavior::Exception,
        )?
        .args(php_array![
            service(".inner"),
            service("type_info.type_context_factory")
        ])?;
    services
        .set(
            Some(".json_streamer.read.property_metadata_loader.attribute"),
            Some(READ_ATTRIBUTE_PROPERTY_METADATA_LOADER),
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
            service("type_info.resolver")
        ])?;
    services
        .set(
            Some("json_streamer.value_transformer.date_time_to_string"),
            Some(DATE_TIME_TO_STRING_VALUE_TRANSFORMER),
        )?
        .deprecate(
            "symfony/json-streamer",
            "8.1",
            concat!(
                "The \"%service_id%\" is deprecated. Date times will be ",
                "transformed thanks to ",
                "\"Symfony\\Component\\JsonStreamer\\Transformer\\DateTimeValueObjectTransformer\"",
                " instead."
            ),
        )?;
    services
        .set(
            Some("json_streamer.value_transformer.string_to_date_time"),
            Some(STRING_TO_DATE_TIME_VALUE_TRANSFORMER),
        )?
        .deprecate(
            "symfony/json-streamer",
            "8.1",
            concat!(
                "The \"%service_id%\" is deprecated. Date times will be ",
                "transformed thanks to ",
                "\"Symfony\\Component\\JsonStreamer\\Transformer\\DateTimeValueObjectTransformer\"",
                " instead."
            ),
        )?;
    services
        .set(
            Some(".json_streamer.value_object_transformer.date_time"),
            Some(DATE_TIME_VALUE_OBJECT_TRANSFORMER),
        )?
        .tag("json_streamer.value_object_transformer", PhpArray::new())?;
    services
        .set(
            Some(".json_streamer.value_object_transformer.date_interval"),
            Some(DATE_INTERVAL_VALUE_OBJECT_TRANSFORMER),
        )?
        .tag("json_streamer.value_object_transformer", PhpArray::new())?;
    services
        .set(
            Some(".json_streamer.value_object_transformer.date_time_zone"),
            Some(DATE_TIME_ZONE_VALUE_OBJECT_TRANSFORMER),
        )?
        .tag("json_streamer.value_object_transformer", PhpArray::new())?;
    services
        .set(
            Some(".json_streamer.value_object_transformer.bcmath_number"),
            Some(BC_MATH_NUMBER_VALUE_OBJECT_TRANSFORMER),
        )?
        .tag("json_streamer.value_object_transformer", PhpArray::new())?;
    services
        .set(
            Some(".json_streamer.value_object_transformer.gmp_number"),
            Some(GMP_NUMBER_VALUE_OBJECT_TRANSFORMER),
        )?
        .tag("json_streamer.value_object_transformer", PhpArray::new())?;
    services
        .set(
            Some(".json_streamer.value_object_transformer.uuid"),
            Some(UUID_VALUE_OBJECT_TRANSFORMER),
        )?
        .tag("json_streamer.value_object_transformer", PhpArray::new())?;
    services
        .set(
            Some(".json_streamer.value_object_transformer.ulid"),
            Some(ULID_VALUE_OBJECT_TRANSFORMER),
        )?
        .tag("json_streamer.value_object_transformer", PhpArray::new())?;
    services
        .set(
            Some(".json_streamer.cache_warmer.streamer"),
            Some(STREAMER_CACHE_WARMER),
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
            param(".json_streamer.default_options")
        ])?
        .tag("kernel.cache_warmer", PhpArray::new())?;

    Ok(())
}
