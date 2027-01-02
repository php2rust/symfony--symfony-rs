//! The run-time constructors of what `JsonSchemaBundle` registers, and the
//! service values of an application's own extensions
//! ([`class_schema_resolver_value`] and the others).
//!
//! The extensions of the generator are read when it is made: they are the
//! tagged services, in the order of their priority.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::argument::RewindableGenerator;
use symfony_dependency_injection::bundle_support::Service;
use symfony_dependency_injection::bundle_support::service::{
    add_class, add_interfaces, argument, type_error,
};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::object::downcast;
use symfony_property_info::dependency_injection::extractor_objects::{
    PropertyInfoExtractorObject, SharedPropertyInfo,
};
use symfony_type_info::services::resolver_of;

use crate::class_schema_resolver::{ClassSchemaResolverInterface, NativeClassSchemaResolver};
use crate::definition_policy::{DefinitionPolicyInterface, ShortNameDefinitionPolicy};
use crate::definition_processor::DefinitionProcessorInterface;
use crate::property_schema_enricher::{
    AttributePropertySchemaEnricher, PropertySchemaEnricherInterface,
};
use crate::property_schema_provider::PropertySchemaProviderInterface;
use crate::{Extractor, GeneratorOptions, SchemaGenerator, SchemaGeneratorInterface};

/// `ClassSchemaResolverInterface::class`.
pub const CLASS_SCHEMA_RESOLVER_INTERFACE: &str =
    "Symfony\\Component\\JsonSchema\\ClassSchemaResolver\\ClassSchemaResolverInterface";
/// `PropertySchemaProviderInterface::class`.
pub const PROPERTY_SCHEMA_PROVIDER_INTERFACE: &str =
    "Symfony\\Component\\JsonSchema\\PropertySchemaProvider\\PropertySchemaProviderInterface";
/// `PropertySchemaEnricherInterface::class`.
pub const PROPERTY_SCHEMA_ENRICHER_INTERFACE: &str =
    "Symfony\\Component\\JsonSchema\\PropertySchemaEnricher\\PropertySchemaEnricherInterface";
/// `DefinitionProcessorInterface::class`.
pub const DEFINITION_PROCESSOR_INTERFACE: &str =
    "Symfony\\Component\\JsonSchema\\DefinitionProcessor\\DefinitionProcessorInterface";
/// `DefinitionPolicyInterface::class`.
pub const DEFINITION_POLICY_INTERFACE: &str =
    "Symfony\\Component\\JsonSchema\\DefinitionPolicy\\DefinitionPolicyInterface";
/// `SchemaGeneratorInterface::class`.
pub const SCHEMA_GENERATOR_INTERFACE: &str =
    "Symfony\\Component\\JsonSchema\\SchemaGeneratorInterface";

const SCHEMA_GENERATOR: &str = "Symfony\\Component\\JsonSchema\\SchemaGenerator";
const NATIVE_CLASS_SCHEMA_RESOLVER: &str =
    "Symfony\\Component\\JsonSchema\\ClassSchemaResolver\\NativeClassSchemaResolver";
const SHORT_NAME_DEFINITION_POLICY: &str =
    "Symfony\\Component\\JsonSchema\\DefinitionPolicy\\ShortNameDefinitionPolicy";
const ATTRIBUTE_PROPERTY_SCHEMA_ENRICHER: &str =
    "Symfony\\Component\\JsonSchema\\PropertySchemaEnricher\\AttributePropertySchemaEnricher";
#[cfg(feature = "validator")]
const VALIDATOR_PROPERTY_SCHEMA_ENRICHER: &str =
    "Symfony\\Component\\JsonSchema\\PropertySchemaEnricher\\ValidatorPropertySchemaEnricher";

type Resolver = Arc<dyn ClassSchemaResolverInterface>;
type Provider = Arc<dyn PropertySchemaProviderInterface>;
type Enricher = Arc<dyn PropertySchemaEnricherInterface>;
type Processor = Arc<dyn DefinitionProcessorInterface>;
type Policy = Arc<dyn DefinitionPolicyInterface>;
type Generator = Arc<dyn SchemaGeneratorInterface>;

/// A class schema resolver of the class `class` as a service value.
pub fn class_schema_resolver_value(class: impl Into<String>, resolver: Resolver) -> Value {
    Service::new(class, resolver)
        .implementing(&[CLASS_SCHEMA_RESOLVER_INTERFACE])
        .into_value()
}

/// A property schema provider of the class `class` as a service value.
pub fn property_schema_provider_value(class: impl Into<String>, provider: Provider) -> Value {
    Service::new(class, provider)
        .implementing(&[PROPERTY_SCHEMA_PROVIDER_INTERFACE])
        .into_value()
}

/// A property schema enricher of the class `class` as a service value.
pub fn property_schema_enricher_value(class: impl Into<String>, enricher: Enricher) -> Value {
    Service::new(class, enricher)
        .implementing(&[PROPERTY_SCHEMA_ENRICHER_INTERFACE])
        .into_value()
}

/// A definition processor of the class `class` as a service value.
pub fn definition_processor_value(class: impl Into<String>, processor: Processor) -> Value {
    Service::new(class, processor)
        .implementing(&[DEFINITION_PROCESSOR_INTERFACE])
        .into_value()
}

/// A definition policy as a service value.
pub fn definition_policy_value(policy: Policy) -> Value {
    Service::new(policy.class().to_owned(), policy)
        .implementing(&[DEFINITION_POLICY_INTERFACE])
        .into_value()
}

/// The schema generator a service value holds.
pub fn generator_of(value: &Value) -> Option<Generator> {
    Service::<Generator>::of(value).cloned()
}

/// The services of the `iterable<$interface>` argument at `position`.
fn services<T: Clone + Send + Sync + 'static>(
    arguments: &PhpArray,
    position: i64,
    name: &str,
    interface: &str,
) -> Result<Vec<T>> {
    let given = argument(arguments, position, name);
    let values: Vec<Value> = if let Some(generator) = downcast::<RewindableGenerator>(&given) {
        generator
            .get_iterator()
            .map(|pair| pair.map(|(_, value)| value))
            .collect::<Result<_>>()?
    } else if let Some(array) = given.as_array() {
        array.values().cloned().collect()
    } else if given.is_null() {
        Vec::new()
    } else {
        return Err(type_error(
            SCHEMA_GENERATOR,
            position,
            name,
            "iterable",
            &given,
        ));
    };
    values
        .iter()
        .map(|value| {
            Service::<T>::of(value)
                .cloned()
                .ok_or_else(|| type_error(SCHEMA_GENERATOR, position, name, interface, value))
        })
        .collect()
}

/// The nullable argument at `position`, read by `of`.
fn optional<T>(
    arguments: &PhpArray,
    (class, position, name): (&str, i64, &str),
    interface: &str,
    of: impl FnOnce(&Value) -> Option<T>,
) -> Result<Option<T>> {
    let given = argument(arguments, position, name);
    if given.is_null() {
        return Ok(None);
    }
    of(&given)
        .map(Some)
        .ok_or_else(|| type_error(class, position, name, &format!("?{interface}"), &given))
}

/// The argument at `position`, read by `of`.
fn required<T>(
    arguments: &PhpArray,
    (class, position, name): (&str, i64, &str),
    interface: &str,
    of: impl FnOnce(&Value) -> Option<T>,
) -> Result<T> {
    let given = argument(arguments, position, name);
    of(&given).ok_or_else(|| type_error(class, position, name, interface, &given))
}

#[cfg(feature = "serializer")]
mod serializer {
    //! The serializer's mapping services.

    use std::sync::Arc;

    use php2rs_compatibility_tools::value::{PhpArray, Value};
    use symfony_dependency_injection::Result;
    use symfony_serializer::dependency_injection::service_objects::Shared;
    use symfony_serializer::mapping::ClassDiscriminatorResolverInterface;
    use symfony_serializer::mapping::factory::ClassMetadataFactoryInterface;
    use symfony_serializer::mapping::objects::ObjectMethods;
    use symfony_serializer::name_converter_object::{
        NAME_CONVERTER_INTERFACE, NameConverterObject,
    };

    use super::{SCHEMA_GENERATOR, optional};
    use crate::GeneratorOptions;

    fn shared<T: ?Sized + ObjectMethods + 'static>(value: &Value) -> Option<Arc<T>> {
        Shared::<T>::of(value)
    }

    /// `?ClassMetadataFactoryInterface $classMetadataFactory` of `class`.
    pub(super) fn class_metadata_factory(
        arguments: &PhpArray,
        class: &str,
        position: i64,
    ) -> Result<Option<Arc<dyn ClassMetadataFactoryInterface>>> {
        optional(
            arguments,
            (class, position, "classMetadataFactory"),
            "Symfony\\Component\\Serializer\\Mapping\\Factory\\ClassMetadataFactoryInterface",
            shared::<dyn ClassMetadataFactoryInterface>,
        )
    }

    /// Arguments 6 to 8 of `SchemaGenerator::__construct()`.
    pub(super) fn set_options(options: &mut GeneratorOptions, arguments: &PhpArray) -> Result<()> {
        options.name_converter = optional(
            arguments,
            (SCHEMA_GENERATOR, 6, "nameConverter"),
            NAME_CONVERTER_INTERFACE,
            NameConverterObject::of,
        )?;
        options.class_metadata_factory = class_metadata_factory(arguments, SCHEMA_GENERATOR, 7)?;
        options.class_discriminator_resolver = optional(
            arguments,
            (SCHEMA_GENERATOR, 8, "classDiscriminatorResolver"),
            "Symfony\\Component\\Serializer\\Mapping\\ClassDiscriminatorResolverInterface",
            shared::<dyn ClassDiscriminatorResolverInterface>,
        )?;
        Ok(())
    }
}

/// `new SchemaGenerator($propertyInfoExtractor, $definitionPolicy,
/// $classSchemaResolvers, $propertySchemaProviders,
/// $propertySchemaEnrichers, $definitionProcessors, $nameConverter,
/// $classMetadataFactory, $classDiscriminatorResolver, $typeResolver)`.
fn new_schema_generator(arguments: &PhpArray) -> Result<Value> {
    let extractor = required(
        arguments,
        (SCHEMA_GENERATOR, 0, "propertyInfoExtractor"),
        "Symfony\\Component\\PropertyInfo\\PropertyInfoExtractorInterface",
        PropertyInfoExtractorObject::of,
    )?;
    let extractor = Extractor::with_initializable(Arc::new(SharedPropertyInfo(extractor)));
    #[cfg_attr(
        not(feature = "serializer"),
        expect(unused_mut, reason = "the serializer's options")
    )]
    let mut options = GeneratorOptions {
        definition_policy: optional(
            arguments,
            (SCHEMA_GENERATOR, 1, "definitionPolicy"),
            DEFINITION_POLICY_INTERFACE,
            |value| Service::<Policy>::of(value).cloned(),
        )?,
        class_schema_resolvers: services::<Resolver>(
            arguments,
            2,
            "classSchemaResolvers",
            CLASS_SCHEMA_RESOLVER_INTERFACE,
        )?,
        property_schema_providers: services::<Provider>(
            arguments,
            3,
            "propertySchemaProviders",
            PROPERTY_SCHEMA_PROVIDER_INTERFACE,
        )?,
        property_schema_enrichers: services::<Enricher>(
            arguments,
            4,
            "propertySchemaEnrichers",
            PROPERTY_SCHEMA_ENRICHER_INTERFACE,
        )?,
        definition_processors: services::<Processor>(
            arguments,
            5,
            "definitionProcessors",
            DEFINITION_PROCESSOR_INTERFACE,
        )?,
        type_resolver: optional(
            arguments,
            (SCHEMA_GENERATOR, 9, "typeResolver"),
            "Symfony\\Component\\TypeInfo\\TypeResolver\\TypeResolverInterface",
            resolver_of,
        )?,
        ..GeneratorOptions::default()
    };
    #[cfg(feature = "serializer")]
    serializer::set_options(&mut options, arguments)?;

    let generator: Generator = Arc::new(SchemaGenerator::new(extractor, options));
    Ok(Service::new(SCHEMA_GENERATOR, generator)
        .implementing(&[SCHEMA_GENERATOR_INTERFACE])
        .into_value())
}

/// `new NativeClassSchemaResolver($defaultContext,
/// $classMetadataFactory)`.
fn new_native_resolver(arguments: &PhpArray) -> Result<Value> {
    let default_context = match argument(arguments, 0, "defaultContext") {
        Value::Array(context) => context,
        Value::Null => PhpArray::new(),
        given => {
            return Err(type_error(
                NATIVE_CLASS_SCHEMA_RESOLVER,
                0,
                "defaultContext",
                "array",
                &given,
            ));
        }
    };
    let resolver = NativeClassSchemaResolver::new(default_context);
    #[cfg(feature = "serializer")]
    let resolver =
        match serializer::class_metadata_factory(arguments, NATIVE_CLASS_SCHEMA_RESOLVER, 1)? {
            Some(factory) => resolver.with_class_metadata_factory(factory),
            None => resolver,
        };
    Ok(class_schema_resolver_value(
        NATIVE_CLASS_SCHEMA_RESOLVER,
        Arc::new(resolver),
    ))
}

/// `new ValidatorPropertySchemaEnricher($metadataFactory)`.
#[cfg(feature = "validator")]
fn new_validator_enricher(arguments: &PhpArray) -> Result<Value> {
    use symfony_validator::dependency_injection::validator_services::ValidatorObject;

    let factory = required(
        arguments,
        (VALIDATOR_PROPERTY_SCHEMA_ENRICHER, 0, "metadataFactory"),
        "Symfony\\Component\\Validator\\Mapping\\Factory\\MetadataFactoryInterface",
        ValidatorObject::metadata_factory_of,
    )?;
    Ok(property_schema_enricher_value(
        VALIDATOR_PROPERTY_SCHEMA_ENRICHER,
        Arc::new(crate::property_schema_enricher::ValidatorPropertySchemaEnricher::new(factory)),
    ))
}

/// Declares the classes to `registry`.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_interfaces(
        registry,
        &[
            CLASS_SCHEMA_RESOLVER_INTERFACE,
            PROPERTY_SCHEMA_PROVIDER_INTERFACE,
            PROPERTY_SCHEMA_ENRICHER_INTERFACE,
            DEFINITION_PROCESSOR_INTERFACE,
            DEFINITION_POLICY_INTERFACE,
            SCHEMA_GENERATOR_INTERFACE,
        ],
    );
    add_class(
        registry,
        SCHEMA_GENERATOR,
        &[SCHEMA_GENERATOR_INTERFACE],
        new_schema_generator,
    );
    add_class(
        registry,
        SHORT_NAME_DEFINITION_POLICY,
        &[DEFINITION_POLICY_INTERFACE],
        |_| {
            Ok(definition_policy_value(Arc::new(
                ShortNameDefinitionPolicy::new(),
            )))
        },
    );
    add_class(
        registry,
        NATIVE_CLASS_SCHEMA_RESOLVER,
        &[CLASS_SCHEMA_RESOLVER_INTERFACE],
        new_native_resolver,
    );
    #[cfg(feature = "validator")]
    add_class(
        registry,
        VALIDATOR_PROPERTY_SCHEMA_ENRICHER,
        &[PROPERTY_SCHEMA_ENRICHER_INTERFACE],
        new_validator_enricher,
    );
    add_class(
        registry,
        ATTRIBUTE_PROPERTY_SCHEMA_ENRICHER,
        &[PROPERTY_SCHEMA_ENRICHER_INTERFACE],
        |_| {
            Ok(property_schema_enricher_value(
                ATTRIBUTE_PROPERTY_SCHEMA_ENRICHER,
                Arc::new(AttributePropertySchemaEnricher),
            ))
        },
    );
}
