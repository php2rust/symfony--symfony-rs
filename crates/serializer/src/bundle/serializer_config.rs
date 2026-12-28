//! The service definitions of `Resources/config/serializer.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Resources/config/serializer.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, inline_service, param, service, tagged_iterator,
};
use symfony_dependency_injection::{InvalidBehavior, Result};

const ARRAY_COLLECTION: &str = "Doctrine\\Common\\Collections\\ArrayCollection";
const ARRAY_DENORMALIZER: &str = "Symfony\\Component\\Serializer\\Normalizer\\ArrayDenormalizer";
const ATTRIBUTE_LOADER: &str = "Symfony\\Component\\Serializer\\Mapping\\Loader\\AttributeLoader";
const BACKED_ENUM_NORMALIZER: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\BackedEnumNormalizer";
const CACHE_CLASS_METADATA_FACTORY: &str =
    "Symfony\\Component\\Serializer\\Mapping\\Factory\\CacheClassMetadataFactory";
const CACHE_ITEM_POOL_INTERFACE: &str = "Psr\\Cache\\CacheItemPoolInterface";
const CAMEL_CASE_TO_SNAKE_CASE_NAME_CONVERTER: &str =
    "Symfony\\Component\\Serializer\\NameConverter\\CamelCaseToSnakeCaseNameConverter";
const CLASS_DISCRIMINATOR_FROM_CLASS_METADATA: &str =
    "Symfony\\Component\\Serializer\\Mapping\\ClassDiscriminatorFromClassMetadata";
const CLASS_DISCRIMINATOR_RESOLVER_INTERFACE: &str =
    "Symfony\\Component\\Serializer\\Mapping\\ClassDiscriminatorResolverInterface";
const CLASS_METADATA_FACTORY: &str =
    "Symfony\\Component\\Serializer\\Mapping\\Factory\\ClassMetadataFactory";
const CLASS_METADATA_FACTORY_INTERFACE: &str =
    "Symfony\\Component\\Serializer\\Mapping\\Factory\\ClassMetadataFactoryInterface";
const COLLECTION_DENORMALIZER: &str =
    "Symfony\\Bridge\\Doctrine\\Serializer\\Normalizer\\CollectionDenormalizer";
const CONSTRAINT_VIOLATION_LIST_NORMALIZER: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\ConstraintViolationListNormalizer";
const CSV_ENCODER: &str = "Symfony\\Component\\Serializer\\Encoder\\CsvEncoder";
const DATA_URI_NORMALIZER: &str = "Symfony\\Component\\Serializer\\Normalizer\\DataUriNormalizer";
const DATE_INTERVAL_NORMALIZER: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\DateIntervalNormalizer";
const DATE_TIME_NORMALIZER: &str = "Symfony\\Component\\Serializer\\Normalizer\\DateTimeNormalizer";
const DATE_TIME_ZONE_NORMALIZER: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\DateTimeZoneNormalizer";
const DECODER_INTERFACE: &str = "Symfony\\Component\\Serializer\\Encoder\\DecoderInterface";
const DENORMALIZER_INTERFACE: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\DenormalizerInterface";
const ENCODER_INTERFACE: &str = "Symfony\\Component\\Serializer\\Encoder\\EncoderInterface";
const ERROR_RENDERER_INTERFACE: &str =
    "Symfony\\Component\\ErrorHandler\\ErrorRenderer\\ErrorRendererInterface";
const FORM_ERROR_NORMALIZER: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\FormErrorNormalizer";
const HTML_ERROR_RENDERER: &str =
    "Symfony\\Component\\ErrorHandler\\ErrorRenderer\\HtmlErrorRenderer";
const JSON_ENCODER: &str = "Symfony\\Component\\Serializer\\Encoder\\JsonEncoder";
const JSON_SERIALIZABLE_NORMALIZER: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\JsonSerializableNormalizer";
const LOADER_CHAIN: &str = "Symfony\\Component\\Serializer\\Mapping\\Loader\\LoaderChain";
const METADATA_AWARE_NAME_CONVERTER: &str =
    "Symfony\\Component\\Serializer\\NameConverter\\MetadataAwareNameConverter";
const MIME_MESSAGE_NORMALIZER: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\MimeMessageNormalizer";
const NORMALIZER_INTERFACE: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\NormalizerInterface";
const NUMBER_NORMALIZER: &str = "Symfony\\Component\\Serializer\\Normalizer\\NumberNormalizer";
const OBJECT_NORMALIZER: &str = "Symfony\\Component\\Serializer\\Normalizer\\ObjectNormalizer";
const PHP_ARRAY_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\PhpArrayAdapter";
const PROBLEM_NORMALIZER: &str = "Symfony\\Component\\Serializer\\Normalizer\\ProblemNormalizer";
const PROPERTY_NORMALIZER: &str = "Symfony\\Component\\Serializer\\Normalizer\\PropertyNormalizer";
const SERIALIZER: &str = "Symfony\\Component\\Serializer\\Serializer";
const SERIALIZER_CACHE_WARMER: &str =
    "Symfony\\Component\\Serializer\\CacheWarmer\\SerializerCacheWarmer";
const SERIALIZER_ERROR_RENDERER: &str =
    "Symfony\\Component\\ErrorHandler\\ErrorRenderer\\SerializerErrorRenderer";
const SERIALIZER_EXTRACTOR: &str =
    "Symfony\\Component\\PropertyInfo\\Extractor\\SerializerExtractor";
const SERIALIZER_INTERFACE: &str = "Symfony\\Component\\Serializer\\SerializerInterface";
const SNAKE_CASE_TO_CAMEL_CASE_NAME_CONVERTER: &str =
    "Symfony\\Component\\Serializer\\NameConverter\\SnakeCaseToCamelCaseNameConverter";
const TRANSLATABLE_NORMALIZER: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\TranslatableNormalizer";
const UID_NORMALIZER: &str = "Symfony\\Component\\Serializer\\Normalizer\\UidNormalizer";
const UNWRAPPING_DENORMALIZER: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\UnwrappingDenormalizer";
const XML_ENCODER: &str = "Symfony\\Component\\Serializer\\Encoder\\XmlEncoder";
const YAML_ENCODER: &str = "Symfony\\Component\\Serializer\\Encoder\\YamlEncoder";

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    container.parameters().set(
        "serializer.mapping.cache.file",
        "%kernel.build_dir%/serialization.php",
    )?;
    services
        .set(Some("serializer"), Some(SERIALIZER))?
        .args(php_array![
            PhpArray::new(),
            PhpArray::new(),
            PhpArray::new()
        ])?
        .tag(
            "kernel.reset",
            php_array!["method" => "shutdown", "on_invalid" => "ignore", "on_shutdown" => "only"],
        )?;
    services.alias(SERIALIZER_INTERFACE, "serializer")?;
    services.alias(NORMALIZER_INTERFACE, "serializer")?;
    services.alias(DENORMALIZER_INTERFACE, "serializer")?;
    services.alias(ENCODER_INTERFACE, "serializer")?;
    services.alias(DECODER_INTERFACE, "serializer")?;
    services.alias("serializer.property_accessor", "property_accessor")?;
    services
        .set(
            Some("serializer.mapping.class_discriminator_resolver"),
            Some(CLASS_DISCRIMINATOR_FROM_CLASS_METADATA),
        )?
        .args(php_array![service(
            "serializer.mapping.class_metadata_factory"
        )])?;
    services.alias(
        CLASS_DISCRIMINATOR_RESOLVER_INTERFACE,
        "serializer.mapping.class_discriminator_resolver",
    )?;
    services
        .set(
            Some("serializer.normalizer.constraint_violation_list"),
            Some(CONSTRAINT_VIOLATION_LIST_NORMALIZER),
        )?
        .args(php_array![1 => service("serializer.name_converter.metadata_aware")])?
        .autowire(true)?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -915],
        )?;
    services
        .set(
            Some("serializer.normalizer.mime_message"),
            Some(MIME_MESSAGE_NORMALIZER),
        )?
        .args(php_array![service("serializer.normalizer.property")])?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -915],
        )?;
    services
        .set(
            Some("serializer.normalizer.datetimezone"),
            Some(DATE_TIME_ZONE_NORMALIZER),
        )?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -915],
        )?;
    services
        .set(
            Some("serializer.normalizer.dateinterval"),
            Some(DATE_INTERVAL_NORMALIZER),
        )?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -915],
        )?;
    services
        .set(
            Some("serializer.normalizer.data_uri"),
            Some(DATA_URI_NORMALIZER),
        )?
        .args(php_array![service("mime_types").null_on_invalid()])?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -920],
        )?;
    services
        .set(
            Some("serializer.normalizer.datetime"),
            Some(DATE_TIME_NORMALIZER),
        )?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -910],
        )?;
    services
        .set(
            Some("serializer.normalizer.json_serializable"),
            Some(JSON_SERIALIZABLE_NORMALIZER),
        )?
        .args(php_array![Value::Null, Value::Null])?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -950],
        )?;
    services
        .set(
            Some("serializer.normalizer.problem"),
            Some(PROBLEM_NORMALIZER),
        )?
        .args(PhpArray::from_iter([
            (Key::Int(0), param("kernel.debug").into()),
            (
                "$translator".into(),
                service("translator").null_on_invalid().into(),
            ),
        ]))?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -890],
        )?;
    services
        .set(
            Some("serializer.denormalizer.unwrapping"),
            Some(UNWRAPPING_DENORMALIZER),
        )?
        .args(php_array![service("serializer.property_accessor")])?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => 1000],
        )?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "property_accessor"],
        )?;
    services
        .set(Some("serializer.normalizer.uid"), Some(UID_NORMALIZER))?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -890],
        )?;
    services
        .set(
            Some("serializer.normalizer.translatable"),
            Some(TRANSLATABLE_NORMALIZER),
        )?
        .args(php_array!["$translator" => service("translator")])?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -920],
        )?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "translator"],
        )?;
    services
        .set(
            Some("serializer.normalizer.form_error"),
            Some(FORM_ERROR_NORMALIZER),
        )?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -915],
        )?;
    services
        .set(
            Some("serializer.normalizer.object"),
            Some(OBJECT_NORMALIZER),
        )?
        .args(php_array![
            service("serializer.mapping.class_metadata_factory"),
            service("serializer.name_converter.metadata_aware"),
            service("serializer.property_accessor"),
            service("property_info").ignore_on_invalid(),
            service("serializer.mapping.class_discriminator_resolver").ignore_on_invalid(),
            Value::Null,
            abstract_arg("default context, set in the SerializerPass"),
            service("property_info").ignore_on_invalid()
        ])?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -1000],
        )?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "property_accessor"],
        )?
        .tag("kernel.reset", php_array!["method" => "reset"])?;
    services
        .set(
            Some("serializer.normalizer.property"),
            Some(PROPERTY_NORMALIZER),
        )?
        .args(php_array![
            service("serializer.mapping.class_metadata_factory"),
            service("serializer.name_converter.metadata_aware"),
            service("property_info").ignore_on_invalid(),
            service("serializer.mapping.class_discriminator_resolver").ignore_on_invalid(),
            Value::Null
        ])?
        .tag("kernel.reset", php_array!["method" => "reset"])?;
    services
        .set(
            Some("serializer.denormalizer.array"),
            Some(ARRAY_DENORMALIZER),
        )?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -990],
        )?;
    services
        .set(
            Some("serializer.denormalizer.doctrine_collection"),
            Some(COLLECTION_DENORMALIZER),
        )?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -990],
        )?
        .tag(
            "container.remove_if_missing",
            php_array!["class" => COLLECTION_DENORMALIZER],
        )?
        .tag(
            "container.remove_if_missing",
            php_array!["class" => ARRAY_COLLECTION],
        )?;
    services
        .set(Some("serializer.mapping.chain_loader"), Some(LOADER_CHAIN))?
        .args(php_array![PhpArray::new(), PhpArray::new()])?;
    services
        .set(
            Some("serializer.mapping.attribute_loader"),
            Some(ATTRIBUTE_LOADER),
        )?
        .args(php_array![true, PhpArray::new()])?;
    services
        .set(
            Some("serializer.mapping.class_metadata_factory"),
            Some(CLASS_METADATA_FACTORY),
        )?
        .args(php_array![service("serializer.mapping.chain_loader")])?;
    services.alias(
        CLASS_METADATA_FACTORY_INTERFACE,
        "serializer.mapping.class_metadata_factory",
    )?;
    services
        .set(
            Some("serializer.mapping.cache_warmer"),
            Some(SERIALIZER_CACHE_WARMER),
        )?
        .args(php_array![
            abstract_arg("The serializer metadata loaders"),
            param("serializer.mapping.cache.file"),
            tagged_iterator(
                "serializer.warmup_class_provider",
                None,
                PhpArray::new(),
                true
            ),
            service("cache.serializer").ignore_on_invalid()
        ])?
        .tag("kernel.cache_warmer", php_array!["priority" => 50])?;
    services
        .set(Some("cache.serializer"), None)?
        .parent("cache.system")?
        .private()?
        .tag("cache.pool", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "cache.system"],
        )?;
    services
        .set(
            Some("serializer.mapping.cache.symfony"),
            Some(CACHE_ITEM_POOL_INTERFACE),
        )?
        .factory(php_array![PHP_ARRAY_ADAPTER, "create"])?
        .args(php_array![
            param("serializer.mapping.cache.file"),
            service("cache.serializer")
        ])?;
    services
        .set(
            Some("serializer.mapping.cache_class_metadata_factory"),
            Some(CACHE_CLASS_METADATA_FACTORY),
        )?
        .decorate(
            Some("serializer.mapping.class_metadata_factory"),
            None,
            0,
            InvalidBehavior::Exception,
        )?
        .args(php_array![
            service("serializer.mapping.cache_class_metadata_factory.inner"),
            service("serializer.mapping.cache.symfony")
        ])?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "cache.system"],
        )?;
    services
        .set(Some("serializer.encoder.xml"), Some(XML_ENCODER))?
        .tag("serializer.encoder", php_array!["built_in" => true])?;
    services
        .set(Some("serializer.encoder.json"), Some(JSON_ENCODER))?
        .args(php_array![Value::Null, Value::Null])?
        .tag("serializer.encoder", php_array!["built_in" => true])?;
    services
        .set(Some("serializer.encoder.yaml"), Some(YAML_ENCODER))?
        .args(php_array![Value::Null, Value::Null])?
        .tag("serializer.encoder", php_array!["built_in" => true])?;
    services
        .set(Some("serializer.encoder.csv"), Some(CSV_ENCODER))?
        .tag("serializer.encoder", php_array!["built_in" => true])?;
    services.set(
        Some("serializer.name_converter.camel_case_to_snake_case"),
        Some(CAMEL_CASE_TO_SNAKE_CASE_NAME_CONVERTER),
    )?;
    services.set(
        Some("serializer.name_converter.snake_case_to_camel_case"),
        Some(SNAKE_CASE_TO_CAMEL_CASE_NAME_CONVERTER),
    )?;
    services
        .set(
            Some("serializer.name_converter.metadata_aware.abstract"),
            Some(METADATA_AWARE_NAME_CONVERTER),
        )?
        .r#abstract(true)?
        .args(php_array![service(
            "serializer.mapping.class_metadata_factory"
        )])?;
    services
        .set(Some("serializer.name_converter.metadata_aware"), None)?
        .parent("serializer.name_converter.metadata_aware.abstract")?;
    services
        .set(
            Some("property_info.serializer_extractor"),
            Some(SERIALIZER_EXTRACTOR),
        )?
        .args(php_array![service(
            "serializer.mapping.class_metadata_factory"
        )])?
        .tag(
            "property_info.list_extractor",
            php_array!["priority" => -999],
        )?;
    services.alias(
        "error_renderer.serializer",
        "error_handler.error_renderer.serializer",
    )?;
    services
        .set(
            Some("error_handler.error_renderer.serializer"),
            Some(SERIALIZER_ERROR_RENDERER),
        )?
        .args(php_array![
            service("serializer"),
            inline_service(None)
                .factory(php_array![SERIALIZER_ERROR_RENDERER, "getPreferredFormat"])?
                .args(php_array![service("request_stack")])?,
            inline_service(Some(ERROR_RENDERER_INTERFACE))
                .factory(php_array!["Closure", "fromCallable"])?
                .args(php_array![php_array![
                    service("error_renderer.default"),
                    "render"
                ]])?
                .lazy(true)?,
            inline_service(None)
                .factory(php_array![HTML_ERROR_RENDERER, "isDebug"])?
                .args(php_array![service("request_stack"), param("kernel.debug")])?
        ])?;
    services
        .set(
            Some("serializer.normalizer.backed_enum"),
            Some(BACKED_ENUM_NORMALIZER),
        )?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -915],
        )?;
    services
        .set(
            Some("serializer.normalizer.number"),
            Some(NUMBER_NORMALIZER),
        )?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -915],
        )?;

    Ok(())
}
