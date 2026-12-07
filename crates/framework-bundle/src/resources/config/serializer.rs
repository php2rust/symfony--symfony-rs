//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\serializer.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/serializer.php

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, inline_service, param, service,
};
use symfony_dependency_injection::{InvalidBehavior, Result};

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    container.parameters().set(
        "serializer.mapping.cache.file",
        "%kernel.build_dir%/serialization.php",
    )?;
    let services = container.services()?;
    services
        .set(
            Some("serializer"),
            Some("Symfony\\Component\\Serializer\\Serializer"),
        )?
        .args(php_array![
            PhpArray::new(),
            PhpArray::new(),
            PhpArray::new()
        ])?;
    services.alias(
        "Symfony\\Component\\Serializer\\SerializerInterface",
        "serializer",
    )?;
    services.alias(
        "Symfony\\Component\\Serializer\\Normalizer\\NormalizerInterface",
        "serializer",
    )?;
    services.alias(
        "Symfony\\Component\\Serializer\\Normalizer\\DenormalizerInterface",
        "serializer",
    )?;
    services.alias(
        "Symfony\\Component\\Serializer\\Encoder\\EncoderInterface",
        "serializer",
    )?;
    services.alias(
        "Symfony\\Component\\Serializer\\Encoder\\DecoderInterface",
        "serializer",
    )?;
    services.alias("serializer.property_accessor", "property_accessor")?;
    // Discriminator Map
    services
        .set(
            Some("serializer.mapping.class_discriminator_resolver"),
            Some("Symfony\\Component\\Serializer\\Mapping\\ClassDiscriminatorFromClassMetadata"),
        )?
        .args(php_array![service(
            "serializer.mapping.class_metadata_factory"
        ),])?;
    services.alias(
        "Symfony\\Component\\Serializer\\Mapping\\ClassDiscriminatorResolverInterface",
        "serializer.mapping.class_discriminator_resolver",
    )?;
    // Normalizer
    services
        .set(
            Some("serializer.normalizer.constraint_violation_list"),
            Some("Symfony\\Component\\Serializer\\Normalizer\\ConstraintViolationListNormalizer"),
        )?
        .args(php_array![
            1 => service("serializer.name_converter.metadata_aware"),
        ])?
        .autowire(true)?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -915],
        )?;
    services
        .set(
            Some("serializer.normalizer.mime_message"),
            Some("Symfony\\Component\\Serializer\\Normalizer\\MimeMessageNormalizer"),
        )?
        .args(php_array![service("serializer.normalizer.property")])?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -915],
        )?;
    services
        .set(
            Some("serializer.normalizer.datetimezone"),
            Some("Symfony\\Component\\Serializer\\Normalizer\\DateTimeZoneNormalizer"),
        )?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -915],
        )?;
    services
        .set(
            Some("serializer.normalizer.dateinterval"),
            Some("Symfony\\Component\\Serializer\\Normalizer\\DateIntervalNormalizer"),
        )?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -915],
        )?;
    services
        .set(
            Some("serializer.normalizer.data_uri"),
            Some("Symfony\\Component\\Serializer\\Normalizer\\DataUriNormalizer"),
        )?
        .args(php_array![service("mime_types").null_on_invalid()])?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -920],
        )?;
    services
        .set(
            Some("serializer.normalizer.datetime"),
            Some("Symfony\\Component\\Serializer\\Normalizer\\DateTimeNormalizer"),
        )?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -910],
        )?;
    services
        .set(
            Some("serializer.normalizer.json_serializable"),
            Some("Symfony\\Component\\Serializer\\Normalizer\\JsonSerializableNormalizer"),
        )?
        .args(php_array![Value::Null, Value::Null])?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -950],
        )?;
    services
        .set(
            Some("serializer.normalizer.problem"),
            Some("Symfony\\Component\\Serializer\\Normalizer\\ProblemNormalizer"),
        )?
        .args(php_array![
            0 => param("kernel.debug"),
            "$translator" => service("translator").null_on_invalid(),
        ])?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -890],
        )?;
    services
        .set(
            Some("serializer.denormalizer.unwrapping"),
            Some("Symfony\\Component\\Serializer\\Normalizer\\UnwrappingDenormalizer"),
        )?
        .args(php_array![service("serializer.property_accessor")])?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => 1000],
        )?;
    services
        .set(
            Some("serializer.normalizer.uid"),
            Some("Symfony\\Component\\Serializer\\Normalizer\\UidNormalizer"),
        )?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -890],
        )?;
    services
        .set(
            Some("serializer.normalizer.translatable"),
            Some("Symfony\\Component\\Serializer\\Normalizer\\TranslatableNormalizer"),
        )?
        .args(php_array!["$translator" => service("translator")])?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -920],
        )?;
    services
        .set(
            Some("serializer.normalizer.form_error"),
            Some("Symfony\\Component\\Serializer\\Normalizer\\FormErrorNormalizer"),
        )?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -915],
        )?;
    services
        .set(
            Some("serializer.normalizer.object"),
            Some("Symfony\\Component\\Serializer\\Normalizer\\ObjectNormalizer"),
        )?
        .args(php_array![
            service("serializer.mapping.class_metadata_factory"),
            service("serializer.name_converter.metadata_aware"),
            service("serializer.property_accessor"),
            service("property_info").ignore_on_invalid(),
            service("serializer.mapping.class_discriminator_resolver").ignore_on_invalid(),
            Value::Null,
            abstract_arg("default context, set in the SerializerPass"),
            service("property_info").ignore_on_invalid(),
        ])?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -1000],
        )?;
    services
        .set(
            Some("serializer.normalizer.property"),
            Some("Symfony\\Component\\Serializer\\Normalizer\\PropertyNormalizer"),
        )?
        .args(php_array![
            service("serializer.mapping.class_metadata_factory"),
            service("serializer.name_converter.metadata_aware"),
            service("property_info").ignore_on_invalid(),
            service("serializer.mapping.class_discriminator_resolver").ignore_on_invalid(),
            Value::Null,
        ])?;
    services
        .set(
            Some("serializer.denormalizer.array"),
            Some("Symfony\\Component\\Serializer\\Normalizer\\ArrayDenormalizer"),
        )?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -990],
        )?;
    // Loader
    services
        .set(
            Some("serializer.mapping.chain_loader"),
            Some("Symfony\\Component\\Serializer\\Mapping\\Loader\\LoaderChain"),
        )?
        .args(php_array![PhpArray::new()])?;
    services
        .set(
            Some("serializer.mapping.attribute_loader"),
            Some("Symfony\\Component\\Serializer\\Mapping\\Loader\\AttributeLoader"),
        )?
        .args(php_array![true, PhpArray::new()])?;
    // Class Metadata Factory
    services
        .set(
            Some("serializer.mapping.class_metadata_factory"),
            Some("Symfony\\Component\\Serializer\\Mapping\\Factory\\ClassMetadataFactory"),
        )?
        .args(php_array![service("serializer.mapping.chain_loader")])?;
    services.alias(
        "Symfony\\Component\\Serializer\\Mapping\\Factory\\ClassMetadataFactoryInterface",
        "serializer.mapping.class_metadata_factory",
    )?;
    // Cache
    services
        .set(
            Some("serializer.mapping.cache_warmer"),
            Some("Symfony\\Bundle\\FrameworkBundle\\CacheWarmer\\SerializerCacheWarmer"),
        )?
        .args(php_array![
            abstract_arg("The serializer metadata loaders"),
            param("serializer.mapping.cache.file"),
        ])?
        .tag("kernel.cache_warmer", PhpArray::new())?;
    services
        .set(
            Some("serializer.mapping.cache.symfony"),
            Some("Psr\\Cache\\CacheItemPoolInterface"),
        )?
        .factory(php_array![
            "Symfony\\Component\\Cache\\Adapter\\PhpArrayAdapter",
            "create",
        ])?
        .args(php_array![
            param("serializer.mapping.cache.file"),
            service("cache.serializer"),
        ])?;
    services
        .set(
            Some("serializer.mapping.cache_class_metadata_factory"),
            Some("Symfony\\Component\\Serializer\\Mapping\\Factory\\CacheClassMetadataFactory"),
        )?
        .decorate(
            Some("serializer.mapping.class_metadata_factory"),
            None,
            0,
            InvalidBehavior::Exception,
        )?
        .args(php_array![
            service("serializer.mapping.cache_class_metadata_factory.inner"),
            service("serializer.mapping.cache.symfony"),
        ])?;
    // Encoders
    services
        .set(
            Some("serializer.encoder.xml"),
            Some("Symfony\\Component\\Serializer\\Encoder\\XmlEncoder"),
        )?
        .tag("serializer.encoder", php_array!["built_in" => true])?;
    services
        .set(
            Some("serializer.encoder.json"),
            Some("Symfony\\Component\\Serializer\\Encoder\\JsonEncoder"),
        )?
        .args(php_array![Value::Null, Value::Null])?
        .tag("serializer.encoder", php_array!["built_in" => true])?;
    services
        .set(
            Some("serializer.encoder.yaml"),
            Some("Symfony\\Component\\Serializer\\Encoder\\YamlEncoder"),
        )?
        .args(php_array![Value::Null, Value::Null])?
        .tag("serializer.encoder", php_array!["built_in" => true])?;
    services
        .set(
            Some("serializer.encoder.csv"),
            Some("Symfony\\Component\\Serializer\\Encoder\\CsvEncoder"),
        )?
        .tag("serializer.encoder", php_array!["built_in" => true])?;
    // Name converters
    services.set(
        Some("serializer.name_converter.camel_case_to_snake_case"),
        Some("Symfony\\Component\\Serializer\\NameConverter\\CamelCaseToSnakeCaseNameConverter"),
    )?;
    services.set(
        Some("serializer.name_converter.snake_case_to_camel_case"),
        Some("Symfony\\Component\\Serializer\\NameConverter\\SnakeCaseToCamelCaseNameConverter"),
    )?;
    services
        .set(
            Some("serializer.name_converter.metadata_aware.abstract"),
            Some("Symfony\\Component\\Serializer\\NameConverter\\MetadataAwareNameConverter"),
        )?
        .r#abstract(true)?
        .args(php_array![service(
            "serializer.mapping.class_metadata_factory"
        ),])?;
    services
        .set(Some("serializer.name_converter.metadata_aware"), None)?
        .parent("serializer.name_converter.metadata_aware.abstract")?;
    // PropertyInfo extractor
    services
        .set(
            Some("property_info.serializer_extractor"),
            Some("Symfony\\Component\\PropertyInfo\\Extractor\\SerializerExtractor"),
        )?
        .args(php_array![service(
            "serializer.mapping.class_metadata_factory"
        ),])?
        .tag(
            "property_info.list_extractor",
            php_array!["priority" => -999],
        )?;
    // ErrorRenderer integration
    services.alias("error_renderer", "error_renderer.serializer")?;
    services.alias(
        "error_renderer.serializer",
        "error_handler.error_renderer.serializer",
    )?;
    services
        .set(
            Some("error_handler.error_renderer.serializer"),
            Some("Symfony\\Component\\ErrorHandler\\ErrorRenderer\\SerializerErrorRenderer"),
        )?
        .args(php_array![
            service("serializer"),
            inline_service(None)
                .factory(php_array![
                    "Symfony\\Component\\ErrorHandler\\ErrorRenderer\\SerializerErrorRenderer",
                    "getPreferredFormat",
                ])?
                .args(php_array![service("request_stack")])?,
            inline_service(Some(
                "Symfony\\Component\\ErrorHandler\\ErrorRenderer\\ErrorRendererInterface"
            ))
            .factory(php_array!["Closure", "fromCallable"])?
            .args(php_array![php_array![
                service("error_renderer.default"),
                "render",
            ],])?
            .lazy(true)?,
            inline_service(None)
                .factory(php_array![
                    "Symfony\\Component\\ErrorHandler\\ErrorRenderer\\HtmlErrorRenderer",
                    "isDebug",
                ])?
                .args(php_array![service("request_stack"), param("kernel.debug"),])?,
        ])?;
    services
        .set(
            Some("serializer.normalizer.backed_enum"),
            Some("Symfony\\Component\\Serializer\\Normalizer\\BackedEnumNormalizer"),
        )?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -915],
        )?;
    services
        .set(
            Some("serializer.normalizer.number"),
            Some("Symfony\\Component\\Serializer\\Normalizer\\NumberNormalizer"),
        )?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -915],
        )?;

    Ok(())
}
