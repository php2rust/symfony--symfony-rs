//! The run-time constructors of the object mapper's services
//! (`FrameworkBundle`'s `object_mapper.php`): `object_mapper`, its metadata
//! factories, `MapCollection`, and `ReverseMappingPass`. A container's
//! class registry gives them to the classes it declares.
//!
//! Upstream: none

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Value};
use symfony_dependency_injection::bundle_support::service::add_class;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::compiler::Pass;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_dependency_injection::{Error as DiError, ErrorKind, Result as DiResult};

use super::ReverseMappingPass;
use super::factory_services::{self, class_factory_of, names_factory_of, property_factory_of};
use crate::metadata::reverse_class_object_mapper_metadata_factory::class_map_from_value;
use crate::metadata::{
    ObjectMapperMetadataFactoryInterface, PropertyTypeMappingMetadataFactory,
    ReflectionObjectMapperMetadataFactory, ReverseClassObjectMapperMetadataFactory,
};
use crate::object_mapper::{Config, Locator};
use crate::object_mapper_interface::{mapper_of, mapper_value};
use crate::transform::MapCollection;
use crate::{
    ObjectMapper, object_mapper, object_mapper_aware_interface, transform_callable_interface,
};

/// `Symfony\Component\DependencyInjection\Compiler\CompilerPassInterface`.
const COMPILER_PASS_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\Compiler\\CompilerPassInterface";

/// `ObjectMapperMetadataFactoryInterface`.
const METADATA_FACTORY_INTERFACE: &str =
    "Symfony\\Component\\ObjectMapper\\Metadata\\ObjectMapperMetadataFactoryInterface";

/// `ReflectionObjectMapperMetadataFactory`.
const REFLECTION_FACTORY: &str =
    "Symfony\\Component\\ObjectMapper\\Metadata\\ReflectionObjectMapperMetadataFactory";

/// `ReverseClassObjectMapperMetadataFactory`.
const REVERSE_CLASS_FACTORY: &str =
    "Symfony\\Component\\ObjectMapper\\Metadata\\ReverseClassObjectMapperMetadataFactory";

/// `EnumMappingMetadataFactory`.
const ENUM_FACTORY: &str = "Symfony\\Component\\ObjectMapper\\Metadata\\EnumMappingMetadataFactory";

/// `PropertyTypeMappingMetadataFactory`.
const PROPERTY_TYPE_FACTORY: &str =
    "Symfony\\Component\\ObjectMapper\\Metadata\\PropertyTypeMappingMetadataFactory";

/// A metadata factory service as a PHP object.
#[derive(Clone)]
pub struct MetadataFactoryObject {
    class: &'static str,
    /// The factory.
    pub factory: Arc<dyn ObjectMapperMetadataFactoryInterface>,
}

impl std::fmt::Debug for MetadataFactoryObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.class)
    }
}

impl MetadataFactoryObject {
    /// The factory a value holds.
    pub fn of(value: &Value) -> Option<Arc<dyn ObjectMapperMetadataFactoryInterface>> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(Arc::clone(&object.factory))
    }
}

impl PhpObject for MetadataFactoryObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(self.class)
            || class.eq_ignore_ascii_case(METADATA_FACTORY_INTERFACE)
    }
}

fn argument(arguments: &PhpArray, position: i64, name: &str) -> Value {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
        .unwrap_or_default()
}

/// PHP's `TypeError` for argument `position` (from 0) of `method`.
fn type_error(method: &str, position: i64, name: &str, expected: &str, given: &Value) -> DiError {
    DiError::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{method}(): Argument #{} (${name}) must be of type {expected}, {} given",
            position + 1,
            given.debug_type()
        ),
    )
}

/// The PSR-11 container a locator argument holds (`null`: none).
fn locator(value: &Value, method: &str, position: i64, name: &str) -> DiResult<Option<Locator>> {
    match value {
        Value::Null => Ok(None),
        Value::Object(object) => {
            let any: Arc<dyn Any + Send + Sync> = object.clone();
            any.downcast::<ServiceLocator>()
                .map(|l| Some(l as Locator))
                .map_err(|_| {
                    type_error(
                        method,
                        position,
                        name,
                        "?Psr\\Container\\ContainerInterface",
                        value,
                    )
                })
        }
        other => Err(type_error(
            method,
            position,
            name,
            "?Psr\\Container\\ContainerInterface",
            other,
        )),
    }
}

fn metadata_factory(
    value: &Value,
    method: &str,
    position: i64,
    name: &str,
) -> DiResult<Arc<dyn ObjectMapperMetadataFactoryInterface>> {
    MetadataFactoryObject::of(value)
        .ok_or_else(|| type_error(method, position, name, METADATA_FACTORY_INTERFACE, value))
}

/// The `$propertyAccessor` argument (`null`: none).
#[cfg(feature = "property-access")]
fn property_accessor(value: &Value) -> DiResult<Option<crate::object_mapper::PropertyAccessor>> {
    if value.is_null() {
        return Ok(None);
    }
    symfony_property_access::dependency_injection::PropertyAccessorObject::of(value)
        .map(|a| Some(a as crate::object_mapper::PropertyAccessor))
        .ok_or_else(|| {
            type_error(
                OBJECT_MAPPER_CONSTRUCT,
                1,
                "propertyAccessor",
                "?Symfony\\Component\\PropertyAccess\\PropertyAccessorInterface",
                value,
            )
        })
}

const OBJECT_MAPPER_CONSTRUCT: &str = "Symfony\\Component\\ObjectMapper\\ObjectMapper::__construct";

/// A factory argument of `ObjectMapper` (`null`: the default one).
fn optional<T>(
    arguments: &PhpArray,
    (position, name, interface): (i64, &str, &str),
    of: fn(&Value) -> Option<T>,
) -> DiResult<Option<T>> {
    let value = argument(arguments, position, name);
    if value.is_null() {
        return Ok(None);
    }
    let interface = format!("?Symfony\\Component\\ObjectMapper\\Metadata\\{interface}");
    of(&value)
        .map(Some)
        .ok_or_else(|| type_error(OBJECT_MAPPER_CONSTRUCT, position, name, &interface, &value))
}

/// `new ObjectMapper($metadataFactory, $propertyAccessor,
/// $transformCallableLocator, $conditionCallableLocator, $objectMapper,
/// $classMetadataFactory, $propertyNameCollectionFactory,
/// $propertyMetadataFactory)`.
fn new_object_mapper(arguments: &PhpArray) -> DiResult<Value> {
    let factory = match argument(arguments, 0, "metadataFactory") {
        Value::Null => None,
        value => Some(metadata_factory(
            &value,
            OBJECT_MAPPER_CONSTRUCT,
            0,
            "metadataFactory",
        )?),
    };
    let config = Config {
        metadata_factory: factory,
        transform_callable_locator: locator(
            &argument(arguments, 2, "transformCallableLocator"),
            OBJECT_MAPPER_CONSTRUCT,
            2,
            "transformCallableLocator",
        )?,
        condition_callable_locator: locator(
            &argument(arguments, 3, "conditionCallableLocator"),
            OBJECT_MAPPER_CONSTRUCT,
            3,
            "conditionCallableLocator",
        )?,
        object_mapper: mapper_of(&argument(arguments, 4, "objectMapper")),
        #[cfg(feature = "property-access")]
        property_accessor: property_accessor(&argument(arguments, 1, "propertyAccessor"))?,
        class_metadata_factory: optional(
            arguments,
            (5, "classMetadataFactory", "ClassMetadataFactoryInterface"),
            class_factory_of,
        )?,
        property_name_collection_factory: optional(
            arguments,
            (
                6,
                "propertyNameCollectionFactory",
                "PropertyNameCollectionFactoryInterface",
            ),
            names_factory_of,
        )?,
        property_metadata_factory: optional(
            arguments,
            (
                7,
                "propertyMetadataFactory",
                "PropertyMetadataFactoryInterface",
            ),
            property_factory_of,
        )?,
    };
    Ok(mapper_value(ObjectMapper::with_config(config)))
}

/// Makes a decorating factory from the inner one and the service's arguments.
type Decorate = fn(
    Arc<dyn ObjectMapperMetadataFactoryInterface>,
    &PhpArray,
) -> DiResult<Arc<dyn ObjectMapperMetadataFactoryInterface>>;

/// A metadata factory whose first argument is the factory it decorates.
fn add_decorator(registry: &mut ClassRegistry, class: &'static str, decorate: Decorate) {
    add_class(
        registry,
        class,
        &[METADATA_FACTORY_INTERFACE],
        move |arguments| {
            let inner = metadata_factory(
                &argument(arguments, 0, "inner"),
                &format!("{class}::__construct"),
                0,
                "inner",
            )?;
            Ok(Value::new_object(MetadataFactoryObject {
                class,
                factory: decorate(inner, arguments)?,
            }))
        },
    );
}

/// Gives `registry` the constructors of the object mapper's classes.
pub fn register_classes(registry: &mut ClassRegistry) {
    factory_services::register_classes(registry);
    add_class(
        registry,
        ReverseMappingPass::CLASS,
        &[COMPILER_PASS_INTERFACE],
        |_| Ok(Pass::new(ReverseMappingPass::new()).to_value()),
    );
    add_class(
        registry,
        REFLECTION_FACTORY,
        &[METADATA_FACTORY_INTERFACE],
        |_| {
            Ok(Value::new_object(MetadataFactoryObject {
                class: REFLECTION_FACTORY,
                factory: Arc::new(ReflectionObjectMapperMetadataFactory::new()),
            }))
        },
    );
    add_class(
        registry,
        REVERSE_CLASS_FACTORY,
        &[METADATA_FACTORY_INTERFACE],
        |arguments| {
            let method = "Symfony\\Component\\ObjectMapper\\Metadata\\ReverseClassObjectMapperMetadataFactory::__construct";
            let inner = metadata_factory(
                &argument(arguments, 0, "objectMapperMetadataFactory"),
                method,
                0,
                "objectMapperMetadataFactory",
            )?;
            let class_map = class_map_from_value(&argument(arguments, 1, "classMap"));
            Ok(Value::new_object(MetadataFactoryObject {
                class: REVERSE_CLASS_FACTORY,
                factory: Arc::new(ReverseClassObjectMapperMetadataFactory::new(
                    inner, class_map,
                )),
            }))
        },
    );
    add_decorator(registry, ENUM_FACTORY, factory_services::new_enum_factory);
    add_decorator(registry, PROPERTY_TYPE_FACTORY, |inner, _| {
        Ok(Arc::new(PropertyTypeMappingMetadataFactory::new(inner)))
    });
    add_class(
        registry,
        object_mapper::CLASS,
        &[
            crate::object_mapper_interface::INTERFACE,
            object_mapper_aware_interface::INTERFACE,
        ],
        new_object_mapper,
    );
    add_class(
        registry,
        crate::transform::map_collection::CLASS,
        &[
            transform_callable_interface::INTERFACE,
            object_mapper_aware_interface::INTERFACE,
        ],
        |arguments| {
            let target = argument(arguments, 1, "targetClass");
            let target = target.to_php_string().filter(|_| !target.is_null());
            Ok(Value::new_object(MapCollection::new(
                mapper_of(&argument(arguments, 0, "objectMapper")),
                target.map(|t| t.to_string_lossy().into_owned()).as_deref(),
            )))
        },
    );
}
