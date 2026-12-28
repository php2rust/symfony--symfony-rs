//! The service definitions of `Resources/config/json_schema.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-schema Resources/config/json_schema.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, service, tagged_iterator,
};

const ATTRIBUTE_PROPERTY_SCHEMA_ENRICHER: &str =
    "Symfony\\Component\\JsonSchema\\PropertySchemaEnricher\\AttributePropertySchemaEnricher";
const NATIVE_CLASS_SCHEMA_RESOLVER: &str =
    "Symfony\\Component\\JsonSchema\\ClassSchemaResolver\\NativeClassSchemaResolver";
const SCHEMA_GENERATOR: &str = "Symfony\\Component\\JsonSchema\\SchemaGenerator";
const SCHEMA_GENERATOR_INTERFACE: &str = "Symfony\\Component\\JsonSchema\\SchemaGeneratorInterface";
const SHORT_NAME_DEFINITION_POLICY: &str =
    "Symfony\\Component\\JsonSchema\\DefinitionPolicy\\ShortNameDefinitionPolicy";
const VALIDATOR_PROPERTY_SCHEMA_ENRICHER: &str =
    "Symfony\\Component\\JsonSchema\\PropertySchemaEnricher\\ValidatorPropertySchemaEnricher";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(Some("json_schema.generator"), Some(SCHEMA_GENERATOR))?
        .args(php_array![
            service("property_info"),
            service("json_schema.definition_policy"),
            tagged_iterator(
                "json_schema.class_schema_resolver",
                None,
                PhpArray::new(),
                true
            ),
            tagged_iterator(
                "json_schema.property_schema_provider",
                None,
                PhpArray::new(),
                true
            ),
            tagged_iterator(
                "json_schema.property_schema_enricher",
                None,
                PhpArray::new(),
                true
            ),
            tagged_iterator(
                "json_schema.definition_processor",
                None,
                PhpArray::new(),
                true
            ),
            service("serializer.name_converter.metadata_aware").ignore_on_invalid(),
            service("serializer.mapping.class_metadata_factory").ignore_on_invalid(),
            service("serializer.mapping.class_discriminator_resolver").ignore_on_invalid(),
            service("type_info.resolver").ignore_on_invalid()
        ])?;
    services.alias(SCHEMA_GENERATOR_INTERFACE, "json_schema.generator")?;
    services.set(
        Some("json_schema.definition_policy"),
        Some(SHORT_NAME_DEFINITION_POLICY),
    )?;
    services
        .set(
            Some("json_schema.class_schema_resolver.native"),
            Some(NATIVE_CLASS_SCHEMA_RESOLVER),
        )?
        .args(php_array![
            PhpArray::new(),
            service("serializer.mapping.class_metadata_factory").ignore_on_invalid()
        ])?
        .tag(
            "json_schema.class_schema_resolver",
            php_array!["priority" => -1000],
        )?;
    services
        .set(
            Some("json_schema.property_schema_enricher.validator"),
            Some(VALIDATOR_PROPERTY_SCHEMA_ENRICHER),
        )?
        .args(php_array![service(
            "validator.mapping.class_metadata_factory"
        )])?
        .tag(
            "json_schema.property_schema_enricher",
            php_array!["priority" => 100],
        )?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "validator.mapping.class_metadata_factory"],
        )?;
    services
        .set(
            Some("json_schema.property_schema_enricher.attribute"),
            Some(ATTRIBUTE_PROPERTY_SCHEMA_ENRICHER),
        )?
        .tag(
            "json_schema.property_schema_enricher",
            php_array!["priority" => -100],
        )?;

    Ok(())
}
