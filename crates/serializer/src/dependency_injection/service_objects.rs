//! The serializer services as PHP objects (feature
//! `dependency-injection`): the constructors a container's class registry
//! gives the classes of `FrameworkBundle`'s `serializer.php`, and the
//! objects they create, which the services that take them read with
//! [`ComponentObject::of`] and [`Shared::of`].
//!
//! Only the classes this crate ports get a constructor; a container that
//! creates another one (a `UidNormalizer`, a `DataUriNormalizer`, ...)
//! fails as for any class with no constructor.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Thrown, Value};
use psr_cache::CacheItemInterface;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::Error;
use symfony_property_access::dependency_injection::PropertyAccessorObject;
use symfony_property_info::dependency_injection::extractor_objects::{
    PropertyInfoExtractorObject, SharedPropertyInfo,
};
use symfony_property_info::dependency_injection::extractor_service::ExtractorService;

use super::component_of;
use super::constructor_parameters::with_constructor_parameters;
use crate::Component;
use crate::cache_warmer::{SERIALIZER_CACHE_WARMER, SerializerCacheWarmer};
pub use crate::component_object::ComponentObject;
use crate::encoder::{JsonDecode, JsonEncode, JsonEncoder};
use crate::mapping::factory::{
    CacheClassMetadataFactory, ClassMetadataFactory, ClassMetadataFactoryInterface, MetadataCache,
    SharedClassMetadataFactory,
};
use crate::mapping::loader::{AttributeLoader, LoaderChain, LoaderInterface};
use crate::mapping::objects::{GivenObjects, ObjectMethods};
use crate::mapping::{ClassDiscriminatorFromClassMetadata, ClassDiscriminatorResolverInterface};
use crate::name_converter::{
    CamelCaseToSnakeCaseNameConverter, MetadataAwareNameConverter, NameConverterInterface,
    SnakeCaseToCamelCaseNameConverter,
};
use crate::name_converter_object::{NAME_CONVERTER_INTERFACE, NameConverterObject};
use crate::normalizer::object_normalizer::ObjectInfoExtractor;
use crate::normalizer::{
    ArrayDenormalizer, BackedEnumNormalizer, DateTimeNormalizer, DateTimeZoneNormalizer,
    JsonSerializableNormalizer, ObjectNormalizer, ObjectNormalizerArgs, ProblemNormalizer,
    TranslatableNormalizer, UnwrappingDenormalizer,
};
use crate::property_info::SerializerExtractor;
use crate::serializer::Serializer;

/// `Symfony\Component\Serializer\Serializer`.
pub const SERIALIZER: &str = "Symfony\\Component\\Serializer\\Serializer";
/// `Symfony\Component\Serializer\Normalizer\ObjectNormalizer`.
pub const OBJECT_NORMALIZER: &str = "Symfony\\Component\\Serializer\\Normalizer\\ObjectNormalizer";
/// `Symfony\Component\Serializer\Normalizer\ArrayDenormalizer`.
pub const ARRAY_DENORMALIZER: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\ArrayDenormalizer";
/// `Symfony\Component\Serializer\Normalizer\BackedEnumNormalizer`.
pub const BACKED_ENUM_NORMALIZER: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\BackedEnumNormalizer";
/// `Symfony\Component\Serializer\Normalizer\DateTimeNormalizer`.
pub const DATE_TIME_NORMALIZER: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\DateTimeNormalizer";
/// `Symfony\Component\Serializer\Normalizer\DateTimeZoneNormalizer`.
pub const DATE_TIME_ZONE_NORMALIZER: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\DateTimeZoneNormalizer";
/// `Symfony\Component\Serializer\Normalizer\JsonSerializableNormalizer`.
pub const JSON_SERIALIZABLE_NORMALIZER: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\JsonSerializableNormalizer";
/// `Symfony\Component\Serializer\Normalizer\ProblemNormalizer`.
pub const PROBLEM_NORMALIZER: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\ProblemNormalizer";
/// `Symfony\Component\Serializer\Normalizer\TranslatableNormalizer`.
pub const TRANSLATABLE_NORMALIZER: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\TranslatableNormalizer";
/// `Symfony\Component\Serializer\Normalizer\UnwrappingDenormalizer`.
pub const UNWRAPPING_DENORMALIZER: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\UnwrappingDenormalizer";
/// `Symfony\Component\Serializer\Encoder\CsvEncoder`.
pub const CSV_ENCODER: &str = "Symfony\\Component\\Serializer\\Encoder\\CsvEncoder";
/// `Symfony\Component\Serializer\Normalizer\NumberNormalizer`.
pub const NUMBER_NORMALIZER: &str = "Symfony\\Component\\Serializer\\Normalizer\\NumberNormalizer";
/// `Symfony\Component\Serializer\Normalizer\DateIntervalNormalizer`.
pub const DATE_INTERVAL_NORMALIZER: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\DateIntervalNormalizer";
/// `Symfony\Component\Serializer\Normalizer\ConstraintViolationListNormalizer`.
pub const CONSTRAINT_VIOLATION_LIST_NORMALIZER: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\ConstraintViolationListNormalizer";
/// `Symfony\Component\Serializer\Normalizer\FormErrorNormalizer`.
pub const FORM_ERROR_NORMALIZER: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\FormErrorNormalizer";
/// `Symfony\Component\Serializer\Normalizer\UidNormalizer`.
pub const UID_NORMALIZER: &str = "Symfony\\Component\\Serializer\\Normalizer\\UidNormalizer";
/// `DataUriNormalizer::class`.
pub const DATA_URI_NORMALIZER: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\DataUriNormalizer";
/// `Symfony\Component\Serializer\Normalizer\PropertyNormalizer`.
pub const PROPERTY_NORMALIZER: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\PropertyNormalizer";
/// `Symfony\Component\Serializer\Normalizer\GetSetMethodNormalizer`.
pub const GET_SET_METHOD_NORMALIZER: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\GetSetMethodNormalizer";
/// `Symfony\Component\Serializer\Normalizer\MimeMessageNormalizer`.
pub const MIME_MESSAGE_NORMALIZER: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\MimeMessageNormalizer";
/// `Symfony\Component\Serializer\Encoder\XmlEncoder`.
pub const XML_ENCODER: &str = "Symfony\\Component\\Serializer\\Encoder\\XmlEncoder";
/// `Symfony\Component\Serializer\Normalizer\CustomNormalizer`.
pub const CUSTOM_NORMALIZER: &str = "Symfony\\Component\\Serializer\\Normalizer\\CustomNormalizer";
/// `Symfony\Component\Serializer\Encoder\YamlEncoder`.
pub const YAML_ENCODER: &str = "Symfony\\Component\\Serializer\\Encoder\\YamlEncoder";
/// `Symfony\Component\Serializer\Encoder\JsonDecode`.
pub const JSON_DECODE: &str = "Symfony\\Component\\Serializer\\Encoder\\JsonDecode";
/// `Symfony\Component\Serializer\Encoder\JsonEncode`.
pub const JSON_ENCODE: &str = "Symfony\\Component\\Serializer\\Encoder\\JsonEncode";
/// `Symfony\Component\Serializer\Encoder\JsonEncoder`.
pub const JSON_ENCODER: &str = "Symfony\\Component\\Serializer\\Encoder\\JsonEncoder";
/// `Symfony\Component\Serializer\Mapping\Factory\ClassMetadataFactory`.
pub const CLASS_METADATA_FACTORY: &str =
    "Symfony\\Component\\Serializer\\Mapping\\Factory\\ClassMetadataFactory";
/// `Symfony\Component\Serializer\Mapping\Factory\CacheClassMetadataFactory`.
pub const CACHE_CLASS_METADATA_FACTORY: &str =
    "Symfony\\Component\\Serializer\\Mapping\\Factory\\CacheClassMetadataFactory";
/// `Symfony\Component\Serializer\Mapping\Factory\SharedClassMetadataFactory`.
pub const SHARED_CLASS_METADATA_FACTORY: &str =
    "Symfony\\Component\\Serializer\\Mapping\\Factory\\SharedClassMetadataFactory";
/// `Symfony\Component\Serializer\Mapping\Loader\LoaderChain`.
pub const LOADER_CHAIN: &str = "Symfony\\Component\\Serializer\\Mapping\\Loader\\LoaderChain";
/// `Symfony\Component\Serializer\Mapping\Loader\AttributeLoader`.
pub const ATTRIBUTE_LOADER: &str =
    "Symfony\\Component\\Serializer\\Mapping\\Loader\\AttributeLoader";
/// `Symfony\Component\Serializer\Mapping\ClassDiscriminatorFromClassMetadata`.
pub const CLASS_DISCRIMINATOR_FROM_CLASS_METADATA: &str =
    "Symfony\\Component\\Serializer\\Mapping\\ClassDiscriminatorFromClassMetadata";
/// `Symfony\Component\Serializer\NameConverter\CamelCaseToSnakeCaseNameConverter`.
pub const CAMEL_CASE_TO_SNAKE_CASE: &str =
    "Symfony\\Component\\Serializer\\NameConverter\\CamelCaseToSnakeCaseNameConverter";
/// `Symfony\Component\Serializer\NameConverter\SnakeCaseToCamelCaseNameConverter`.
pub const SNAKE_CASE_TO_CAMEL_CASE: &str =
    "Symfony\\Component\\Serializer\\NameConverter\\SnakeCaseToCamelCaseNameConverter";
/// `Symfony\Component\Serializer\NameConverter\MetadataAwareNameConverter`.
pub const METADATA_AWARE_NAME_CONVERTER: &str =
    "Symfony\\Component\\Serializer\\NameConverter\\MetadataAwareNameConverter";

fn is_one_of(types: &[&str], class: &str) -> bool {
    let class = class.trim_start_matches('\\');
    types.iter().any(|c| c.eq_ignore_ascii_case(class))
}

/// A shared object of the component that is not a normalizer or an
/// encoder (a metadata factory, a loader, a
/// discriminator resolver) as a PHP object of `class`.
pub struct Shared<T: ?Sized + ObjectMethods + 'static> {
    types: &'static [&'static str],
    value: Arc<T>,
    given: GivenObjects,
}

impl<T: ?Sized + ObjectMethods + 'static> fmt::Debug for Shared<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Shared")
            .field("class", &self.types.first())
            .finish_non_exhaustive()
    }
}

impl<T: ?Sized + ObjectMethods + 'static> Shared<T> {
    /// `value` as an object of `types[0]`, an instance of every class
    /// and interface in `types`.
    pub fn value(types: &'static [&'static str], value: Arc<T>) -> Value {
        Value::new_object(Self {
            types,
            value,
            given: GivenObjects::default(),
        })
    }

    /// The shared value of a value that holds a `Shared<T>`, or the
    /// object of an application's own class.
    #[must_use]
    pub fn of(value: &Value) -> Option<Arc<T>> {
        let object = value.as_object()?;
        match object.downcast_ref::<Self>() {
            Some(object) => Some(Arc::clone(&object.value)),
            None => T::own(object),
        }
    }
}

impl<T: ?Sized + ObjectMethods + 'static> PhpObject for Shared<T> {
    fn class(&self) -> &str {
        self.types.first().copied().unwrap_or_default()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(self.types, class)
    }

    fn methods(&self) -> Vec<String> {
        T::METHODS.iter().map(|&name| name.to_owned()).collect()
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        let name = name.to_ascii_lowercase();
        self.value.call(&name, arguments, &self.given)
    }
}

const CLASS_METADATA_FACTORY_TYPES: &[&str] = &[
    CLASS_METADATA_FACTORY,
    "Symfony\\Component\\Serializer\\Mapping\\Factory\\ClassMetadataFactoryInterface",
];
const CACHE_CLASS_METADATA_FACTORY_TYPES: &[&str] = &[
    CACHE_CLASS_METADATA_FACTORY,
    "Symfony\\Component\\Serializer\\Mapping\\Factory\\ClassMetadataFactoryInterface",
];
const SHARED_CLASS_METADATA_FACTORY_TYPES: &[&str] = &[
    SHARED_CLASS_METADATA_FACTORY,
    "Symfony\\Component\\Serializer\\Mapping\\Factory\\ClassMetadataFactoryInterface",
];
const LOADER_CHAIN_TYPES: &[&str] = &[
    LOADER_CHAIN,
    "Symfony\\Component\\Serializer\\Mapping\\Loader\\LoaderInterface",
];
#[cfg(feature = "yaml")]
const YAML_FILE_LOADER: &str = "Symfony\\Component\\Serializer\\Mapping\\Loader\\YamlFileLoader";
#[cfg(feature = "yaml")]
const YAML_FILE_LOADER_TYPES: &[&str] = &[
    YAML_FILE_LOADER,
    "Symfony\\Component\\Serializer\\Mapping\\Loader\\FileLoader",
    "Symfony\\Component\\Serializer\\Mapping\\Loader\\LoaderInterface",
];
#[cfg(feature = "xml-mapping")]
const XML_FILE_LOADER: &str = "Symfony\\Component\\Serializer\\Mapping\\Loader\\XmlFileLoader";
#[cfg(feature = "xml-mapping")]
const XML_FILE_LOADER_TYPES: &[&str] = &[
    XML_FILE_LOADER,
    "Symfony\\Component\\Serializer\\Mapping\\Loader\\FileLoader",
    "Symfony\\Component\\Serializer\\Mapping\\Loader\\LoaderInterface",
];
const ATTRIBUTE_LOADER_TYPES: &[&str] = &[
    ATTRIBUTE_LOADER,
    "Symfony\\Component\\Serializer\\Mapping\\Loader\\LoaderInterface",
];
const CLASS_DISCRIMINATOR_TYPES: &[&str] = &[
    CLASS_DISCRIMINATOR_FROM_CLASS_METADATA,
    "Symfony\\Component\\Serializer\\Mapping\\ClassDiscriminatorResolverInterface",
];
const CAMEL_CASE_TO_SNAKE_CASE_TYPES: &[&str] =
    &[CAMEL_CASE_TO_SNAKE_CASE, NAME_CONVERTER_INTERFACE];
const SNAKE_CASE_TO_CAMEL_CASE_TYPES: &[&str] =
    &[SNAKE_CASE_TO_CAMEL_CASE, NAME_CONVERTER_INTERFACE];
const METADATA_AWARE_TYPES: &[&str] = &[
    METADATA_AWARE_NAME_CONVERTER,
    "Symfony\\Component\\Serializer\\NameConverter\\AdvancedNameConverterInterface",
    NAME_CONVERTER_INTERFACE,
];

/// A loader's value (`LoaderChain` or `AttributeLoader`).
type LoaderValue = Arc<dyn LoaderInterface>;
/// A name converter's value.
type NameConverterValue = Arc<dyn NameConverterInterface>;

/// The argument at `position` or named `$name`, unless `null`.
fn argument<'a>(arguments: &'a PhpArray, position: i64, name: &str) -> Option<&'a Value> {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(format!("${name}").as_str())))
        .filter(|value| !value.is_null())
}

/// A service this port cannot pass on.
fn not_ported(class: &str, name: &str, value: &Value) -> Error {
    let given = value
        .as_object()
        .map_or_else(|| value.debug_type(), |object| object.class().to_owned());
    Error::logic(format!("{class} takes no {given} as ${name} in this port."))
}

/// An optional object argument read with `cast`.
fn object_argument<T: ?Sized>(
    arguments: &PhpArray,
    (class, position, name): (&str, i64, &str),
    cast: impl Fn(&Value) -> Option<Arc<T>>,
) -> Result<Option<Arc<T>>> {
    argument(arguments, position, name)
        .map(|value| cast(value).ok_or_else(|| not_ported(class, name, value)))
        .transpose()
}

/// An array argument, `[]` when it is missing.
fn array_argument(arguments: &PhpArray, position: i64, name: &str) -> PhpArray {
    match argument(arguments, position, name) {
        Some(Value::Array(array)) => array.clone(),
        _ => PhpArray::new(),
    }
}

/// A list of components (`iterable $normalizers`).
fn components(arguments: &PhpArray, (position, name): (i64, &str)) -> Result<Vec<Component>> {
    array_argument(arguments, position, name)
        .values()
        .map(|value| component_of(value).ok_or_else(|| not_ported(SERIALIZER, name, value)))
        .collect()
}

fn serializer_error(error: &crate::Error) -> Error {
    Error::logic(error.get_message().to_owned())
}

fn class_metadata_factory(value: &Value) -> Option<Arc<dyn ClassMetadataFactoryInterface>> {
    Shared::<dyn ClassMetadataFactoryInterface>::of(value)
}

fn name_converter(value: &Value) -> Option<NameConverterValue> {
    NameConverterObject::of(value)
}

/// `new Serializer($normalizers, $encoders, $defaultContext,
/// $sharedCacheKey)`.
fn construct_serializer(arguments: &PhpArray) -> Result<Value> {
    let normalizers = components(arguments, (0, "normalizers"))?;
    let encoders = components(arguments, (1, "encoders"))?;
    let default_context = array_argument(arguments, 2, "defaultContext");
    let shared_cache_key = argument(arguments, 3, "sharedCacheKey").map(super::string_of);
    let serializer = Serializer::with_shared_cache_key(
        normalizers,
        encoders,
        default_context,
        shared_cache_key.as_deref(),
    )
    .map_err(|error| serializer_error(&error))?;
    Ok(ComponentObject::value(serializer as Component))
}

/// `new ObjectNormalizer(...)`.
fn construct_object_normalizer(arguments: &PhpArray) -> Result<Value> {
    let class = OBJECT_NORMALIZER;
    let property_info = |value: &Value| PropertyInfoExtractorObject::of(value);
    let args = ObjectNormalizerArgs {
        class_metadata_factory: object_argument(
            arguments,
            (class, 0, "classMetadataFactory"),
            class_metadata_factory,
        )?,
        name_converter: object_argument(arguments, (class, 1, "nameConverter"), name_converter)?,
        property_accessor: object_argument(arguments, (class, 2, "propertyAccessor"), |value| {
            PropertyAccessorObject::of(value)
                .map(|a| a as crate::normalizer::object_normalizer::SharedPropertyAccessor)
        })?,
        property_type_extractor: object_argument(
            arguments,
            (class, 3, "propertyTypeExtractor"),
            |value| {
                property_info(value)
                    .map(|e| e as Arc<dyn symfony_property_info::PropertyTypeExtractor>)
            },
        )?,
        class_discriminator_resolver: object_argument(
            arguments,
            (class, 4, "classDiscriminatorResolver"),
            Shared::<dyn ClassDiscriminatorResolverInterface>::of,
        )?,
        object_class_resolver: argument(arguments, 5, "objectClassResolver").cloned(),
        default_context: array_argument(arguments, 6, "defaultContext"),
        property_info_extractor: object_argument(
            arguments,
            (class, 7, "propertyInfoExtractor"),
            |value| {
                property_info(value).map(|extractor| {
                    let shared: Arc<dyn ObjectInfoExtractor> =
                        Arc::new(SharedPropertyInfo(extractor));
                    shared
                })
            },
        )?,
    };
    let normalizer = ObjectNormalizer::new(args).map_err(|error| serializer_error(&error))?;
    Ok(ComponentObject::value(Arc::new(normalizer) as Component))
}

/// `new ArrayDenormalizer()`.
#[expect(clippy::unnecessary_wraps, reason = "a class registry constructor")]
fn construct_array_denormalizer(_: &PhpArray) -> Result<Value> {
    Ok(ComponentObject::value(
        Arc::new(ArrayDenormalizer::new()) as Component
    ))
}

/// `new BackedEnumNormalizer()`.
#[expect(clippy::unnecessary_wraps, reason = "a class registry constructor")]
fn construct_backed_enum_normalizer(_: &PhpArray) -> Result<Value> {
    Ok(ComponentObject::value(
        Arc::new(BackedEnumNormalizer) as Component
    ))
}

/// `new DateTimeNormalizer($defaultContext)`.
#[expect(clippy::unnecessary_wraps, reason = "a class registry constructor")]
fn construct_date_time_normalizer(arguments: &PhpArray) -> Result<Value> {
    let default_context = array_argument(arguments, 0, "defaultContext");
    Ok(ComponentObject::value(
        Arc::new(DateTimeNormalizer::new(&default_context)) as Component,
    ))
}

/// `new DateTimeZoneNormalizer()`.
#[expect(clippy::unnecessary_wraps, reason = "a class registry constructor")]
fn construct_date_time_zone_normalizer(_: &PhpArray) -> Result<Value> {
    Ok(ComponentObject::value(
        Arc::new(DateTimeZoneNormalizer) as Component
    ))
}

/// `new JsonSerializableNormalizer($classMetadataFactory, $nameConverter,
/// $defaultContext)`.
fn construct_json_serializable_normalizer(arguments: &PhpArray) -> Result<Value> {
    let class = JSON_SERIALIZABLE_NORMALIZER;
    let normalizer = JsonSerializableNormalizer::new(
        object_argument(
            arguments,
            (class, 0, "classMetadataFactory"),
            class_metadata_factory,
        )?,
        object_argument(arguments, (class, 1, "nameConverter"), name_converter)?,
        &array_argument(arguments, 2, "defaultContext"),
    )
    .map_err(|error| serializer_error(&error))?;
    Ok(ComponentObject::value(Arc::new(normalizer) as Component))
}

/// `new ProblemNormalizer($debug, $defaultContext, $translator)`: the
/// translator is any object with a `trans()` method.
#[expect(clippy::unnecessary_wraps, reason = "a class registry constructor")]
fn construct_problem_normalizer(arguments: &PhpArray) -> Result<Value> {
    let debug = argument(arguments, 0, "debug").is_some_and(Value::is_truthy);
    let default_context = array_argument(arguments, 1, "defaultContext");
    let translator = argument(arguments, 2, "translator")
        .and_then(Value::as_object)
        .cloned();
    Ok(ComponentObject::value(
        Arc::new(ProblemNormalizer::new(debug, default_context, translator)) as Component,
    ))
}

/// `new TranslatableNormalizer($translator, $defaultContext)`: the
/// translator is any object; the translatables' `trans()` gets it.
fn construct_translatable_normalizer(arguments: &PhpArray) -> Result<Value> {
    let Some(translator) = argument(arguments, 0, "translator").and_then(Value::as_object) else {
        let value = argument(arguments, 0, "translator")
            .cloned()
            .unwrap_or(Value::Null);
        return Err(not_ported(TRANSLATABLE_NORMALIZER, "translator", &value));
    };
    let default_context = array_argument(arguments, 1, "defaultContext");
    Ok(ComponentObject::value(
        Arc::new(TranslatableNormalizer::new(
            translator.clone(),
            &default_context,
        )) as Component,
    ))
}

/// `new UnwrappingDenormalizer($propertyAccessor)`.
fn construct_unwrapping_denormalizer(arguments: &PhpArray) -> Result<Value> {
    let property_accessor = object_argument(
        arguments,
        (UNWRAPPING_DENORMALIZER, 0, "propertyAccessor"),
        |value| {
            PropertyAccessorObject::of(value)
                .map(|a| a as crate::normalizer::object_normalizer::SharedPropertyAccessor)
        },
    )?;
    Ok(ComponentObject::value(
        Arc::new(UnwrappingDenormalizer::new(property_accessor)) as Component,
    ))
}

/// `new JsonEncode($defaultContext)`.
#[expect(clippy::unnecessary_wraps, reason = "a class registry constructor")]
fn construct_json_encode(arguments: &PhpArray) -> Result<Value> {
    let default_context = array_argument(arguments, 0, "defaultContext");
    let encode = Arc::new(JsonEncode::new(&default_context));
    Ok(ComponentObject::value(encode as Component))
}

/// `new JsonDecode($defaultContext)`.
#[expect(clippy::unnecessary_wraps, reason = "a class registry constructor")]
fn construct_json_decode(arguments: &PhpArray) -> Result<Value> {
    let default_context = array_argument(arguments, 0, "defaultContext");
    let decode = Arc::new(JsonDecode::new(&default_context));
    Ok(ComponentObject::value(decode as Component))
}

/// `new JsonEncoder($encodingImpl, $decodingImpl, $defaultContext)`.
fn construct_json_encoder(arguments: &PhpArray) -> Result<Value> {
    // what a `JsonEncode` or a `JsonDecode` holds is its default context
    let settings = |position: i64, name: &str, class: &str| {
        let Some(value) = argument(arguments, position, name) else {
            return Ok(None);
        };
        let component = ComponentObject::of(value);
        let component = component.filter(|component| component.debug_type() == class);
        let component = component.ok_or_else(|| not_ported(JSON_ENCODER, name, value));
        component.map(|component| component.default_context())
    };
    let encoder = JsonEncoder::new(
        settings(0, "encodingImpl", JSON_ENCODE)?.map(|settings| JsonEncode::new(&settings)),
        settings(1, "decodingImpl", JSON_DECODE)?.map(|settings| JsonDecode::new(&settings)),
        &array_argument(arguments, 2, "defaultContext"),
    );
    Ok(ComponentObject::value(Arc::new(encoder) as Component))
}

/// `new CsvEncoder($defaultContext)`.
#[expect(clippy::unnecessary_wraps, reason = "a class registry constructor")]
fn construct_csv_encoder(arguments: &PhpArray) -> Result<Value> {
    let default_context = array_argument(arguments, 0, "defaultContext");
    Ok(ComponentObject::value(
        Arc::new(crate::encoder::csv_encoder::CsvEncoder::new(
            &default_context,
        )) as Component,
    ))
}

/// `new XmlEncoder($defaultContext)`.
#[expect(clippy::unnecessary_wraps, reason = "a class registry constructor")]
fn construct_xml_encoder(arguments: &PhpArray) -> Result<Value> {
    let default_context = array_argument(arguments, 0, "defaultContext");
    Ok(ComponentObject::value(
        Arc::new(crate::encoder::xml_encoder::XmlEncoder::new(
            &default_context,
        )) as Component,
    ))
}

/// `new NumberNormalizer()`.
#[expect(clippy::unnecessary_wraps, reason = "a class registry constructor")]
fn construct_number_normalizer(_: &PhpArray) -> Result<Value> {
    Ok(ComponentObject::value(
        Arc::new(crate::normalizer::NumberNormalizer) as Component,
    ))
}

/// `new DateIntervalNormalizer($defaultContext)`.
#[expect(clippy::unnecessary_wraps, reason = "a class registry constructor")]
fn construct_date_interval_normalizer(arguments: &PhpArray) -> Result<Value> {
    let default_context = array_argument(arguments, 0, "defaultContext");
    Ok(ComponentObject::value(
        Arc::new(crate::normalizer::DateIntervalNormalizer::new(
            &default_context,
        )) as Component,
    ))
}

/// `new ConstraintViolationListNormalizer($defaultContext, $nameConverter)`.
fn construct_constraint_violation_list_normalizer(arguments: &PhpArray) -> Result<Value> {
    let class = CONSTRAINT_VIOLATION_LIST_NORMALIZER;
    let default_context = array_argument(arguments, 0, "defaultContext");
    let name_converter = object_argument(arguments, (class, 1, "nameConverter"), name_converter)?;
    Ok(ComponentObject::value(
        Arc::new(crate::normalizer::ConstraintViolationListNormalizer::new(
            default_context,
            name_converter,
        )) as Component,
    ))
}

/// `new FormErrorNormalizer()`.
#[expect(clippy::unnecessary_wraps, reason = "a class registry constructor")]
fn construct_form_error_normalizer(_: &PhpArray) -> Result<Value> {
    Ok(ComponentObject::value(
        Arc::new(crate::normalizer::FormErrorNormalizer) as Component,
    ))
}

/// `new UidNormalizer($defaultContext)`.
#[expect(clippy::unnecessary_wraps, reason = "a class registry constructor")]
fn construct_uid_normalizer(arguments: &PhpArray) -> Result<Value> {
    let default_context = array_argument(arguments, 0, "defaultContext");
    Ok(ComponentObject::value(
        Arc::new(crate::normalizer::UidNormalizer::new(&default_context)) as Component,
    ))
}

/// `new DataUriNormalizer($mimeTypeGuesser)`: any object with
/// `guessMimeType()` (the `mime_types` service), or none.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the container calls constructors as fallible"
)]
fn construct_data_uri_normalizer(arguments: &PhpArray) -> Result<Value> {
    let guesser = argument(arguments, 0, "mimeTypeGuesser")
        .filter(|g| !g.is_null())
        .cloned();
    Ok(ComponentObject::value(
        Arc::new(crate::normalizer::DataUriNormalizer::new(guesser)) as Component,
    ))
}

/// `new PropertyNormalizer($classMetadataFactory, $nameConverter,
/// $propertyTypeExtractor, $classDiscriminatorResolver,
/// $objectClassResolver, $defaultContext)`.
fn construct_property_normalizer(arguments: &PhpArray) -> Result<Value> {
    let class = PROPERTY_NORMALIZER;
    let property_info = |value: &Value| PropertyInfoExtractorObject::of(value);
    let args = crate::normalizer::PropertyNormalizerArgs {
        class_metadata_factory: object_argument(
            arguments,
            (class, 0, "classMetadataFactory"),
            class_metadata_factory,
        )?,
        name_converter: object_argument(arguments, (class, 1, "nameConverter"), name_converter)?,
        property_type_extractor: object_argument(
            arguments,
            (class, 2, "propertyTypeExtractor"),
            |value| {
                property_info(value)
                    .map(|e| e as Arc<dyn symfony_property_info::PropertyTypeExtractor>)
            },
        )?,
        class_discriminator_resolver: object_argument(
            arguments,
            (class, 3, "classDiscriminatorResolver"),
            Shared::<dyn ClassDiscriminatorResolverInterface>::of,
        )?,
        object_class_resolver: argument(arguments, 4, "objectClassResolver").cloned(),
        default_context: array_argument(arguments, 5, "defaultContext"),
    };
    let normalizer = crate::normalizer::PropertyNormalizer::new(args)
        .map_err(|error| serializer_error(&error))?;
    Ok(ComponentObject::value(Arc::new(normalizer) as Component))
}

/// `new GetSetMethodNormalizer(...)`.
fn construct_get_set_method_normalizer(arguments: &PhpArray) -> Result<Value> {
    let class = GET_SET_METHOD_NORMALIZER;
    let property_info = |value: &Value| PropertyInfoExtractorObject::of(value);
    let args = crate::normalizer::GetSetMethodNormalizerArgs {
        class_metadata_factory: object_argument(
            arguments,
            (class, 0, "classMetadataFactory"),
            class_metadata_factory,
        )?,
        name_converter: object_argument(arguments, (class, 1, "nameConverter"), name_converter)?,
        property_type_extractor: object_argument(
            arguments,
            (class, 2, "propertyTypeExtractor"),
            |value| {
                property_info(value)
                    .map(|e| e as Arc<dyn symfony_property_info::PropertyTypeExtractor>)
            },
        )?,
        class_discriminator_resolver: object_argument(
            arguments,
            (class, 3, "classDiscriminatorResolver"),
            Shared::<dyn ClassDiscriminatorResolverInterface>::of,
        )?,
        object_class_resolver: argument(arguments, 4, "objectClassResolver").cloned(),
        default_context: array_argument(arguments, 5, "defaultContext"),
    };
    let normalizer = crate::normalizer::GetSetMethodNormalizer::new(args)
        .map_err(|error| serializer_error(&error))?;
    Ok(ComponentObject::value(Arc::new(normalizer) as Component))
}

/// `new MimeMessageNormalizer($normalizer)`: the `PropertyNormalizer`
/// service.
fn construct_mime_message_normalizer(arguments: &PhpArray) -> Result<Value> {
    let value = argument(arguments, 0, "normalizer")
        .cloned()
        .unwrap_or(Value::Null);
    let Some(normalizer) = ComponentObject::of(&value) else {
        return Err(not_ported(MIME_MESSAGE_NORMALIZER, "normalizer", &value));
    };
    let normalizer = crate::normalizer::MimeMessageNormalizer::new(normalizer)
        .map_err(|error| serializer_error(&error))?;
    Ok(ComponentObject::value(Arc::new(normalizer) as Component))
}

/// `new CustomNormalizer()`.
#[expect(clippy::unnecessary_wraps, reason = "a class registry constructor")]
fn construct_custom_normalizer(_: &PhpArray) -> Result<Value> {
    Ok(ComponentObject::value(
        Arc::new(crate::normalizer::CustomNormalizer::new()) as Component,
    ))
}

/// `new YamlEncoder($dumper, $parser, $defaultContext)`: only the default
/// dumper and parser (feature `yaml`).
#[cfg(feature = "yaml")]
fn construct_yaml_encoder(arguments: &PhpArray) -> Result<Value> {
    for (position, name) in [(0, "dumper"), (1, "parser")] {
        if let Some(value) = argument(arguments, position, name) {
            return Err(not_ported(YAML_ENCODER, name, value));
        }
    }
    let default_context = array_argument(arguments, 2, "defaultContext");
    let encoder = crate::encoder::yaml_encoder::YamlEncoder::new(&default_context)
        .map_err(|error| serializer_error(&error))?;
    Ok(ComponentObject::value(Arc::new(encoder) as Component))
}

/// `new ClassMetadataFactory($loader)`.
fn construct_class_metadata_factory(arguments: &PhpArray) -> Result<Value> {
    let loader = object_argument(
        arguments,
        (CLASS_METADATA_FACTORY, 0, "loader"),
        Shared::<dyn LoaderInterface>::of,
    )?
    .ok_or_else(|| Error::logic("ClassMetadataFactory needs a $loader.".to_owned()))?;
    let factory: Arc<dyn ClassMetadataFactoryInterface> =
        Arc::new(ClassMetadataFactory::new(loader));
    Ok(Shared::value(CLASS_METADATA_FACTORY_TYPES, factory))
}

/// A pool service of symfony/cache as the metadata cache.
struct PoolMetadataCache(Arc<dyn symfony_cache::AdapterInterface>);

fn pool_error(error: &psr_cache::Throwable) -> crate::Error {
    crate::Error::php(php2rs_compatibility_tools::value::Thrown::new(
        "Psr\\Cache\\InvalidArgumentException",
        error.to_string(),
        0,
    ))
}

impl MetadataCache for PoolMetadataCache {
    fn fetch(&self, key: &[u8]) -> crate::Result<Option<Value>> {
        let item = self.0.get_item(key).map_err(|e| pool_error(&e))?;
        Ok(item.is_hit().then(|| item.get()))
    }

    fn store(&self, key: &[u8], value: Value) -> crate::Result<bool> {
        let mut item = self.0.get_item(key).map_err(|e| pool_error(&e))?;
        item.set(value);
        Ok(self.0.save(&item))
    }
}

/// `new CacheClassMetadataFactory($decorated, $cacheItemPool)`.
fn construct_cache_class_metadata_factory(arguments: &PhpArray) -> Result<Value> {
    let decorated = object_argument(
        arguments,
        (CACHE_CLASS_METADATA_FACTORY, 0, "decorated"),
        Shared::<dyn ClassMetadataFactoryInterface>::of,
    )?
    .ok_or_else(|| {
        Error::logic("CacheClassMetadataFactory needs a $decorated factory.".to_owned())
    })?;
    let pool = object_argument(
        arguments,
        (CACHE_CLASS_METADATA_FACTORY, 1, "cacheItemPool"),
        symfony_cache::dependency_injection::pool_of,
    )?
    .ok_or_else(|| Error::logic("CacheClassMetadataFactory needs a $cacheItemPool.".to_owned()))?;
    let factory: Arc<dyn ClassMetadataFactoryInterface> = Arc::new(CacheClassMetadataFactory::new(
        decorated,
        Arc::new(PoolMetadataCache(pool)),
    ));
    Ok(Shared::value(CACHE_CLASS_METADATA_FACTORY_TYPES, factory))
}

/// `new SharedClassMetadataFactory($decorated, $key)`.
fn construct_shared_class_metadata_factory(arguments: &PhpArray) -> Result<Value> {
    let decorated = object_argument(
        arguments,
        (SHARED_CLASS_METADATA_FACTORY, 0, "decorated"),
        class_metadata_factory,
    )?
    .ok_or_else(|| {
        Error::logic("SharedClassMetadataFactory needs a $decorated factory.".to_owned())
    })?;
    let key = argument(arguments, 1, "key").map_or_default(super::string_of);
    let factory: Arc<dyn ClassMetadataFactoryInterface> =
        Arc::new(SharedClassMetadataFactory::new(decorated, key));
    Ok(Shared::value(SHARED_CLASS_METADATA_FACTORY_TYPES, factory))
}

/// `new LoaderChain($loaders, $mappedClasses)`.
fn construct_loader_chain(arguments: &PhpArray) -> Result<Value> {
    let loaders = array_argument(arguments, 0, "loaders")
        .values()
        .map(|value| {
            Shared::<dyn LoaderInterface>::of(value)
                .ok_or_else(|| not_ported(LOADER_CHAIN, "loaders", value))
        })
        .collect::<Result<Vec<LoaderValue>>>()?;
    let keys: Vec<Key> = array_argument(arguments, 0, "loaders")
        .keys()
        .cloned()
        .collect();
    let mapped_classes = array_argument(arguments, 1, "mappedClasses")
        .iter()
        .map(|(key, classes)| {
            let position = keys.iter().position(|k| k == key).ok_or_else(|| {
                serializer_error(&LoaderChain::not_in_chain(&super::string_of(
                    &key.to_value(),
                )))
            })?;
            let classes: Vec<String> = classes
                .as_array()
                .into_iter()
                .flat_map(PhpArray::iter)
                .filter(|(_, mapped)| !mapped.is_null())
                .map(|(class, _)| super::string_of(&class.to_value()))
                .collect();
            Ok((position, classes))
        })
        .collect::<Result<Vec<_>>>()?;
    let chain: LoaderValue = Arc::new(
        LoaderChain::with_mapped_classes(loaders, mapped_classes)
            .map_err(|error| serializer_error(&error))?,
    );
    Ok(Shared::value(LOADER_CHAIN_TYPES, chain))
}

/// `new YamlFileLoader($file)`.
#[cfg(feature = "yaml")]
fn construct_yaml_file_loader(arguments: &PhpArray) -> Result<Value> {
    let file = argument(arguments, 0, "file").map_or_default(super::string_of);
    let loader: LoaderValue = Arc::new(
        crate::mapping::loader::YamlFileLoader::new(file)
            .map_err(|error| serializer_error(&error))?,
    );
    Ok(Shared::value(YAML_FILE_LOADER_TYPES, loader))
}

/// `new XmlFileLoader($file)`.
#[cfg(feature = "xml-mapping")]
fn construct_xml_file_loader(arguments: &PhpArray) -> Result<Value> {
    let file = argument(arguments, 0, "file").map_or_default(super::string_of);
    let loader: LoaderValue = Arc::new(
        crate::mapping::loader::XmlFileLoader::new(file)
            .map_err(|error| serializer_error(&error))?,
    );
    Ok(Shared::value(XML_FILE_LOADER_TYPES, loader))
}

/// `new AttributeLoader($allowAnyClass, $mappedClasses,
/// $discriminatorMapTypes)`.
#[expect(clippy::unnecessary_wraps, reason = "a class registry constructor")]
fn construct_attribute_loader(arguments: &PhpArray) -> Result<Value> {
    let allow_any_class = argument(arguments, 0, "allowAnyClass").is_none_or(Value::is_truthy);
    let mapped_classes = array_argument(arguments, 1, "mappedClasses")
        .iter()
        .map(|(class, sources)| {
            let sources = match sources {
                Value::Array(sources) => sources.values().map(super::string_of).collect(),
                other => vec![super::string_of(other)],
            };
            (super::string_of(&class.to_value()), sources)
        })
        .collect();
    let strings = |value: &Value| {
        value
            .as_array()
            .into_iter()
            .flat_map(PhpArray::iter)
            .map(|(ty, class)| (super::string_of(&ty.to_value()), super::string_of(class)))
            .collect::<Vec<_>>()
    };
    let discriminator_map_types = match argument(arguments, 2, "discriminatorMapTypes") {
        Some(Value::Array(classes)) => Some(
            classes
                .iter()
                .map(|(class, types)| (super::string_of(&class.to_value()), strings(types)))
                .collect(),
        ),
        _ => None,
    };
    let loader: LoaderValue = Arc::new(
        AttributeLoader::new(allow_any_class, mapped_classes)
            .with_discriminator_map_types(discriminator_map_types),
    );
    Ok(Shared::value(ATTRIBUTE_LOADER_TYPES, loader))
}

/// `new SerializerExtractor($classMetadataFactory)`, a list extractor of
/// the `property_info` service.
fn construct_serializer_extractor(arguments: &PhpArray) -> Result<Value> {
    let factory = object_argument(
        arguments,
        (SerializerExtractor::CLASS, 0, "classMetadataFactory"),
        class_metadata_factory,
    )?
    .ok_or_else(|| Error::logic("SerializerExtractor needs a $classMetadataFactory.".to_owned()))?;
    Ok(ExtractorService {
        class: SerializerExtractor::CLASS.to_owned(),
        list: Some(Arc::new(SerializerExtractor::new(factory))),
        ..ExtractorService::default()
    }
    .into_value())
}

/// `new ClassDiscriminatorFromClassMetadata($classMetadataFactory)`.
fn construct_class_discriminator(arguments: &PhpArray) -> Result<Value> {
    let factory = object_argument(
        arguments,
        (
            CLASS_DISCRIMINATOR_FROM_CLASS_METADATA,
            0,
            "classMetadataFactory",
        ),
        class_metadata_factory,
    )?
    .ok_or_else(|| {
        Error::logic(
            "ClassDiscriminatorFromClassMetadata needs a $classMetadataFactory.".to_owned(),
        )
    })?;
    let resolver: Arc<dyn ClassDiscriminatorResolverInterface> =
        Arc::new(ClassDiscriminatorFromClassMetadata::new(factory));
    Ok(Shared::value(CLASS_DISCRIMINATOR_TYPES, resolver))
}

/// The `$attributes` and `$lowerCamelCase` arguments of the case name
/// converters.
fn case_arguments(arguments: &PhpArray) -> (Option<Vec<String>>, bool) {
    let attributes = match argument(arguments, 0, "attributes") {
        Some(Value::Array(attributes)) => Some(attributes.values().map(super::string_of).collect()),
        _ => None,
    };
    let lower_camel_case = argument(arguments, 1, "lowerCamelCase").is_none_or(Value::is_truthy);
    (attributes, lower_camel_case)
}

/// `new CamelCaseToSnakeCaseNameConverter($attributes, $lowerCamelCase)`.
#[expect(clippy::unnecessary_wraps, reason = "a class registry constructor")]
fn construct_camel_case_to_snake_case(arguments: &PhpArray) -> Result<Value> {
    let (attributes, lower_camel_case) = case_arguments(arguments);
    let converter: NameConverterValue = Arc::new(CamelCaseToSnakeCaseNameConverter::new(
        attributes,
        lower_camel_case,
    ));
    Ok(NameConverterObject::value(
        CAMEL_CASE_TO_SNAKE_CASE_TYPES,
        converter,
    ))
}

/// `new SnakeCaseToCamelCaseNameConverter($attributes, $lowerCamelCase)`.
#[expect(clippy::unnecessary_wraps, reason = "a class registry constructor")]
fn construct_snake_case_to_camel_case(arguments: &PhpArray) -> Result<Value> {
    let (attributes, lower_camel_case) = case_arguments(arguments);
    let converter: NameConverterValue = Arc::new(SnakeCaseToCamelCaseNameConverter::new(
        attributes,
        lower_camel_case,
    ));
    Ok(NameConverterObject::value(
        SNAKE_CASE_TO_CAMEL_CASE_TYPES,
        converter,
    ))
}

/// `new MetadataAwareNameConverter($metadataFactory,
/// $fallbackNameConverter, $sharedCacheKey)`.
fn construct_metadata_aware_name_converter(arguments: &PhpArray) -> Result<Value> {
    let class = METADATA_AWARE_NAME_CONVERTER;
    let factory = object_argument(
        arguments,
        (class, 0, "metadataFactory"),
        class_metadata_factory,
    )?
    .ok_or_else(|| {
        Error::logic("MetadataAwareNameConverter needs a $metadataFactory.".to_owned())
    })?;
    let fallback = object_argument(
        arguments,
        (class, 1, "fallbackNameConverter"),
        name_converter,
    )?;
    let shared_cache_key = argument(arguments, 2, "sharedCacheKey").map(super::string_of);
    let converter: NameConverterValue = Arc::new(
        MetadataAwareNameConverter::new(factory, fallback).with_shared_cache_key(shared_cache_key),
    );
    Ok(NameConverterObject::value(METADATA_AWARE_TYPES, converter))
}

/// `new SerializerCacheWarmer($loaders, $phpArrayFile, $classProviders,
/// $fallbackPool)`.
fn construct_cache_warmer(arguments: &PhpArray) -> Result<Value> {
    let class = SERIALIZER_CACHE_WARMER;
    let loaders = array_argument(arguments, 0, "loaders")
        .values()
        .map(|value| {
            Shared::<dyn LoaderInterface>::of(value)
                .ok_or_else(|| not_ported(class, "loaders", value))
        })
        .collect::<Result<Vec<LoaderValue>>>()?;
    let file = argument(arguments, 1, "phpArrayFile").map_or_default(super::string_of);
    let class_providers = argument(arguments, 2, "classProviders")
        .cloned()
        .unwrap_or_default();
    let fallback_pool = object_argument(
        arguments,
        (class, 3, "fallbackPool"),
        symfony_cache::dependency_injection::pool_of,
    )?;
    Ok(Value::new_object(SerializerCacheWarmer::new(
        loaders,
        file,
        class_providers,
        fallback_pool,
    )))
}

/// `Symfony\Component\Serializer\DataCollector\SerializerDataCollector`.
#[cfg(feature = "data-collector")]
pub const SERIALIZER_DATA_COLLECTOR: &str =
    "Symfony\\Component\\Serializer\\DataCollector\\SerializerDataCollector";
/// `Symfony\Component\Serializer\Debug\TraceableNormalizer`.
#[cfg(feature = "data-collector")]
pub const TRACEABLE_NORMALIZER: &str = "Symfony\\Component\\Serializer\\Debug\\TraceableNormalizer";
/// `Symfony\Component\Serializer\Debug\TraceableEncoder`.
#[cfg(feature = "data-collector")]
pub const TRACEABLE_ENCODER: &str = "Symfony\\Component\\Serializer\\Debug\\TraceableEncoder";
/// `Symfony\Component\Serializer\Debug\TraceableSerializer`.
#[cfg(feature = "data-collector")]
pub const TRACEABLE_SERIALIZER: &str = "Symfony\\Component\\Serializer\\Debug\\TraceableSerializer";
#[cfg(feature = "data-collector")]
impl ObjectMethods for crate::data_collector::SerializerDataCollector {
    const METHODS: &'static [&'static str] = &[];

    fn call(
        &self,
        _: &str,
        _: &[Value],
        _: &GivenObjects,
    ) -> Option<std::result::Result<Value, Thrown>> {
        None
    }

    fn own(_: &Object) -> Option<Arc<Self>> {
        None
    }
}

#[cfg(feature = "data-collector")]
const SERIALIZER_DATA_COLLECTOR_TYPES: &[&str] = &[
    SERIALIZER_DATA_COLLECTOR,
    "Symfony\\Component\\HttpKernel\\DataCollector\\DataCollector",
    "Symfony\\Component\\HttpKernel\\DataCollector\\DataCollectorInterface",
    "Symfony\\Component\\HttpKernel\\DataCollector\\LateDataCollectorInterface",
    "Symfony\\Contracts\\Service\\ResetInterface",
];

/// `new SerializerDataCollector()`: a [`Shared`] data collector, which
/// the traceable services read with [`Shared::of`].
#[cfg(feature = "data-collector")]
#[expect(clippy::unnecessary_wraps, reason = "a class registry constructor")]
fn construct_serializer_data_collector(_: &PhpArray) -> Result<Value> {
    let collector = Arc::new(crate::data_collector::SerializerDataCollector::new());
    Ok(symfony_http_kernel::profiler::services::collector_value(
        SERIALIZER_DATA_COLLECTOR,
        symfony_http_kernel::profiler::collector::collector(Box::new(
            crate::data_collector::ProfiledSerializerDataCollector(collector),
        )),
        &SERIALIZER_DATA_COLLECTOR_TYPES[1..],
        Vec::new(),
        None,
    ))
}

/// The serializer data collector a value holds: a [`Shared`] one, or the
/// profiler's collector service.
#[cfg(feature = "data-collector")]
fn serializer_data_collector_of(
    value: &Value,
) -> Option<Arc<crate::data_collector::SerializerDataCollector>> {
    if let Some(collector) = Shared::<crate::data_collector::SerializerDataCollector>::of(value) {
        return Some(collector);
    }
    let collector = symfony_http_kernel::profiler::services::collector_of(value)?;
    let collector = collector
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    collector
        .as_any()
        .downcast_ref::<crate::data_collector::ProfiledSerializerDataCollector>()
        .map(|profiled| Arc::clone(&profiled.0))
}

/// The arguments of the three traceable classes: `($inner,
/// SerializerDataCollector $dataCollector, string $serializerName =
/// 'default')`.
#[cfg(feature = "data-collector")]
fn traceable_arguments(
    arguments: &PhpArray,
    (class, inner): (&str, &str),
) -> Result<(
    Component,
    Arc<dyn crate::data_collector::TraceCollector>,
    String,
)> {
    let missing = |name: &str| Error::logic(format!("{class} takes a ${name} in this port."));
    let component = argument(arguments, 0, inner).ok_or_else(|| missing(inner))?;
    let component = component_of(component).ok_or_else(|| not_ported(class, inner, component))?;
    let collector =
        argument(arguments, 1, "dataCollector").ok_or_else(|| missing("dataCollector"))?;
    let collector = serializer_data_collector_of(collector)
        .ok_or_else(|| not_ported(class, "dataCollector", collector))?;
    let name = argument(arguments, 2, "serializerName")
        .and_then(Value::to_php_string)
        .map_or_else(
            || "default".to_owned(),
            |name| name.to_string_lossy().into_owned(),
        );
    Ok((component, collector, name))
}

/// `new TraceableNormalizer($normalizer, $dataCollector, $serializerName)`.
#[cfg(feature = "data-collector")]
fn construct_traceable_normalizer(arguments: &PhpArray) -> Result<Value> {
    let (normalizer, collector, name) =
        traceable_arguments(arguments, (TRACEABLE_NORMALIZER, "normalizer"))?;
    let traceable = crate::debug::TraceableNormalizer::new(normalizer, collector, &name);
    Ok(ComponentObject::value(Arc::new(traceable) as Component))
}

/// `new TraceableEncoder($encoder, $dataCollector, $serializerName)`.
#[cfg(feature = "data-collector")]
fn construct_traceable_encoder(arguments: &PhpArray) -> Result<Value> {
    let (encoder, collector, name) =
        traceable_arguments(arguments, (TRACEABLE_ENCODER, "encoder"))?;
    let traceable = crate::debug::TraceableEncoder::new(encoder, collector, &name);
    Ok(ComponentObject::value(Arc::new(traceable) as Component))
}

/// `new TraceableSerializer($serializer, $dataCollector, $serializerName)`.
#[cfg(feature = "data-collector")]
fn construct_traceable_serializer(arguments: &PhpArray) -> Result<Value> {
    let (serializer, collector, name) =
        traceable_arguments(arguments, (TRACEABLE_SERIALIZER, "serializer"))?;
    let traceable = crate::debug::TraceableSerializer::new(serializer, collector, &name)
        .map_err(|error| serializer_error(&error))?;
    Ok(ComponentObject::value(Arc::new(traceable) as Component))
}

/// A service constructor.
type Constructor = fn(&PhpArray) -> Result<Value>;

/// The constructors of the services, by class.
const CONSTRUCTORS: &[(&str, Constructor)] = &[
    (SerializerExtractor::CLASS, construct_serializer_extractor),
    (SERIALIZER, construct_serializer),
    (OBJECT_NORMALIZER, construct_object_normalizer),
    (ARRAY_DENORMALIZER, construct_array_denormalizer),
    (BACKED_ENUM_NORMALIZER, construct_backed_enum_normalizer),
    (DATE_TIME_NORMALIZER, construct_date_time_normalizer),
    (
        DATE_TIME_ZONE_NORMALIZER,
        construct_date_time_zone_normalizer,
    ),
    (
        JSON_SERIALIZABLE_NORMALIZER,
        construct_json_serializable_normalizer,
    ),
    (PROBLEM_NORMALIZER, construct_problem_normalizer),
    (TRANSLATABLE_NORMALIZER, construct_translatable_normalizer),
    (UNWRAPPING_DENORMALIZER, construct_unwrapping_denormalizer),
    (JSON_DECODE, construct_json_decode),
    (JSON_ENCODE, construct_json_encode),
    (JSON_ENCODER, construct_json_encoder),
    (CSV_ENCODER, construct_csv_encoder),
    (XML_ENCODER, construct_xml_encoder),
    (CUSTOM_NORMALIZER, construct_custom_normalizer),
    (NUMBER_NORMALIZER, construct_number_normalizer),
    (DATE_INTERVAL_NORMALIZER, construct_date_interval_normalizer),
    (
        CONSTRAINT_VIOLATION_LIST_NORMALIZER,
        construct_constraint_violation_list_normalizer,
    ),
    (FORM_ERROR_NORMALIZER, construct_form_error_normalizer),
    (UID_NORMALIZER, construct_uid_normalizer),
    (DATA_URI_NORMALIZER, construct_data_uri_normalizer),
    (PROPERTY_NORMALIZER, construct_property_normalizer),
    (
        GET_SET_METHOD_NORMALIZER,
        construct_get_set_method_normalizer,
    ),
    (MIME_MESSAGE_NORMALIZER, construct_mime_message_normalizer),
    #[cfg(feature = "yaml")]
    (YAML_ENCODER, construct_yaml_encoder),
    (CLASS_METADATA_FACTORY, construct_class_metadata_factory),
    (
        SHARED_CLASS_METADATA_FACTORY,
        construct_shared_class_metadata_factory,
    ),
    (LOADER_CHAIN, construct_loader_chain),
    (
        CACHE_CLASS_METADATA_FACTORY,
        construct_cache_class_metadata_factory,
    ),
    (ATTRIBUTE_LOADER, construct_attribute_loader),
    #[cfg(feature = "yaml")]
    (YAML_FILE_LOADER, construct_yaml_file_loader),
    #[cfg(feature = "xml-mapping")]
    (XML_FILE_LOADER, construct_xml_file_loader),
    (
        CLASS_DISCRIMINATOR_FROM_CLASS_METADATA,
        construct_class_discriminator,
    ),
    (CAMEL_CASE_TO_SNAKE_CASE, construct_camel_case_to_snake_case),
    (SNAKE_CASE_TO_CAMEL_CASE, construct_snake_case_to_camel_case),
    (
        METADATA_AWARE_NAME_CONVERTER,
        construct_metadata_aware_name_converter,
    ),
    (SERIALIZER_CACHE_WARMER, construct_cache_warmer),
    #[cfg(feature = "data-collector")]
    (
        SERIALIZER_DATA_COLLECTOR,
        construct_serializer_data_collector,
    ),
    #[cfg(feature = "data-collector")]
    (TRACEABLE_NORMALIZER, construct_traceable_normalizer),
    #[cfg(feature = "data-collector")]
    (TRACEABLE_ENCODER, construct_traceable_encoder),
    #[cfg(feature = "data-collector")]
    (TRACEABLE_SERIALIZER, construct_traceable_serializer),
];

/// The classes of optional packages that `SerializerBundle` looks for.
const INSTALLED_CLASSES: &[&str] = &[
    #[cfg(feature = "yaml")]
    "Symfony\\Component\\Yaml\\Yaml",
    #[cfg(feature = "mime")]
    "Symfony\\Component\\Mime\\Header\\Headers",
    #[cfg(feature = "jsonlint")]
    "Seld\\JsonLint\\JsonParser",
];

/// Gives `registry` the constructors of the serializer services. A class
/// the registry already has keeps its metadata.
pub fn register_classes(registry: &mut ClassRegistry) {
    for (class, construct) in CONSTRUCTORS {
        let metadata = registry
            .class(class)
            .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
            .with_constructor(*construct);
        registry.add_class(with_constructor_parameters(metadata));
    }
    for class in INSTALLED_CLASSES {
        if registry.class(class).is_none() {
            registry.add_class(ClassMetadata::class(class));
        }
    }
    // A stored profile's collector, read back.
    #[cfg(feature = "data-collector")]
    symfony_http_kernel::profiler::services::register_collector_class(
        SERIALIZER_DATA_COLLECTOR,
        Arc::new(|data| {
            Box::new(crate::data_collector::ProfiledSerializerDataCollector(
                Arc::new(crate::data_collector::SerializerDataCollector::from_serialized(data)),
            ))
        }),
    );
}
