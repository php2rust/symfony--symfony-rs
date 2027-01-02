//! Symfony\Bridge\Doctrine\IdGenerator: ORM id generators of uids.
//!
//! The generators extend the ORM's `AbstractIdGenerator`: they implement
//! [`AbstractIdGenerator`], whose `generateId()` gives the uid object.
//! [`register`] gives the ORM their `new $class()` (no factory), for an
//! entity's `#[CustomIdGenerator(class: UlidGenerator::class)]`;
//! [`register_classes`] gives a container their constructors (the
//! `doctrine.ulid_generator` and `doctrine.uuid_generator` services, with
//! the `ulid.factory` and `uuid.factory` services), whose service is an
//! [`IdGeneratorObject`].
//!
//! Upstream: none

pub mod ulid_generator;
pub mod uuid_generator;

use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use php2rust_doctrine_orm::id::{AbstractIdGenerator, IdGeneratorObject};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error, Result};
use symfony_uid::factory::{ULID_FACTORY, UUID_FACTORY, UlidFactory, UuidArg, UuidFactory};
use symfony_uid::uuid::UuidClass;
use symfony_uid::value::{Uid, UidValue};
pub use ulid_generator::{UlidFactoryInterface, UlidGenerator};
pub use uuid_generator::{UuidFactoryInterface, UuidGenerator};

/// A symfony/uid exception, thrown.
fn thrown(error: &symfony_uid::Error) -> Thrown {
    Thrown::new(error.class().name(), error.message(), 0)
}

/// A symfony/uid exception, as the container's error.
fn container_error(error: &symfony_uid::Error) -> Error {
    symfony_dependency_injection::exception::from_thrown(error.class().name(), error.message())
}

/// Registers the generators' `new $class()` with the ORM, once:
/// `new UlidGenerator()` and `new UuidGenerator()`, without a factory.
pub fn register() {
    static REGISTER: Once = Once::new();
    REGISTER.call_once(|| {
        php2rust_doctrine_orm::id::register_custom_generator_class(ulid_generator::CLASS, || {
            Arc::new(UlidGenerator::default())
        });
        php2rust_doctrine_orm::id::register_custom_generator_class(uuid_generator::CLASS, || {
            Arc::new(UuidGenerator::default())
        });
        // `cache.system` keeps the generator with the metadata of its entity.
        php2rust_doctrine_orm::id::register_serialized_generator(
            uuid_generator::CLASS,
            &[UUID_FACTORY],
            uuid_generator::from_serialized,
        );
    });
}

/// The argument at `position`, or of the parameter `name` (`$name`).
fn argument<'a>(arguments: &'a PhpArray, position: i64, name: &str) -> Option<&'a Value> {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(format!("${name}").as_str())))
        .or_else(|| arguments.get(&Key::from(name)))
        .filter(|value| !value.is_null())
}

/// A `TypeError` for an argument of `$class::__construct()`.
fn type_error(class: &str, position: i64, name: &str, expected: &str, given: &Value) -> Error {
    symfony_dependency_injection::exception::from_thrown(
        "TypeError",
        &format!(
            "{class}::__construct(): Argument #{} (${name}) must be of type {expected}, {} given",
            position + 1,
            given.value_name()
        ),
    )
}

/// `string|int $class` of `new UuidFactory()`.
fn uuid_class_argument(
    arguments: &PhpArray,
    position: i64,
    name: &str,
    default: UuidClass,
) -> Result<UuidClass> {
    let Some(value) = argument(arguments, position, name) else {
        return Ok(default);
    };
    let class = match value {
        Value::Int(version) => version.to_string(),
        Value::String(text) => text.to_string_lossy().into_owned(),
        other => {
            return Err(type_error(
                UUID_FACTORY,
                position,
                name,
                "string|int",
                other,
            ));
        }
    };
    symfony_uid::factory::uuid_class(&class).map_err(|e| container_error(&e))
}

/// `Uuid|string|null $uuid` of `new UuidFactory()`.
fn uuid_argument(arguments: &PhpArray, position: i64, name: &str) -> Result<Option<UuidArg>> {
    let Some(value) = argument(arguments, position, name) else {
        return Ok(None);
    };
    match (value, UidValue::of(value)) {
        (_, Some(Uid::Uuid(uuid))) => Ok(Some(UuidArg::Uuid(uuid))),
        (Value::String(text), _) => Ok(Some(UuidArg::String(text.to_string_lossy().into_owned()))),
        (other, _) => Err(type_error(
            UUID_FACTORY,
            position,
            name,
            "Symfony\\Component\\Uid\\Uuid|string|null",
            other,
        )),
    }
}

/// `new UuidFactory($defaultClass, $timeBasedClass, $nameBasedClass,
/// $randomBasedClass, $timeBasedNode, $nameBasedNamespace)`.
fn new_uuid_factory(arguments: &PhpArray) -> Result<UuidFactory> {
    UuidFactory::new(
        uuid_class_argument(arguments, 0, "defaultClass", UuidClass::V7)?,
        uuid_class_argument(arguments, 1, "timeBasedClass", UuidClass::V7)?,
        uuid_class_argument(arguments, 2, "nameBasedClass", UuidClass::V5)?,
        uuid_class_argument(arguments, 3, "randomBasedClass", UuidClass::V4)?,
        uuid_argument(arguments, 4, "timeBasedNode")?,
        uuid_argument(arguments, 5, "nameBasedNamespace")?,
    )
    .map_err(|e| container_error(&e))
}

/// `?UlidFactory $factory` of `new UlidGenerator()`.
fn ulid_factory_argument(arguments: &PhpArray) -> Result<Option<Arc<dyn UlidFactoryInterface>>> {
    let Some(value) = argument(arguments, 0, "factory") else {
        return Ok(None);
    };
    match value.as_object() {
        Some(object) if object.downcast_ref::<UlidFactory>().is_some() => {
            Ok(Some(Arc::new(UlidFactory)))
        }
        _ => Err(type_error(
            ulid_generator::CLASS,
            0,
            "factory",
            &format!("?{ULID_FACTORY}"),
            value,
        )),
    }
}

/// `?UuidFactory $factory` of `new UuidGenerator()`.
fn uuid_factory_argument(arguments: &PhpArray) -> Result<Option<Arc<dyn UuidFactoryInterface>>> {
    let Some(value) = argument(arguments, 0, "factory") else {
        return Ok(None);
    };
    match value
        .as_object()
        .and_then(|object| object.downcast_ref::<UuidFactory>())
    {
        Some(factory) => Ok(Some(Arc::new(factory.clone()))),
        None => Err(type_error(
            uuid_generator::CLASS,
            0,
            "factory",
            &format!("?{UUID_FACTORY}"),
            value,
        )),
    }
}

fn add_class(
    registry: &mut ClassRegistry,
    class: &'static str,
    constructor: impl Fn(&PhpArray) -> Result<Value> + Send + Sync + 'static,
) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(constructor);
    registry.add_class(metadata);
}

/// The constructors of the generators and of the uid factories they take
/// (`new UlidFactory()`, `new UuidFactory(...)`: symfony/uid declares no
/// container classes). A generator's service is an [`IdGeneratorObject`]
/// of its class, `instanceof AbstractIdGenerator`.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_class(registry, ULID_FACTORY, |_| {
        Ok(Value::new_object(UlidFactory))
    });
    add_class(registry, UUID_FACTORY, |arguments| {
        Ok(Value::new_object(new_uuid_factory(arguments)?))
    });
    add_class(registry, ulid_generator::CLASS, |arguments| {
        let generator: Arc<dyn AbstractIdGenerator> =
            Arc::new(UlidGenerator::new(ulid_factory_argument(arguments)?));
        Ok(IdGeneratorObject::value(ulid_generator::CLASS, generator))
    });
    add_class(registry, uuid_generator::CLASS, |arguments| {
        let generator: Arc<dyn AbstractIdGenerator> =
            Arc::new(UuidGenerator::new(uuid_factory_argument(arguments)?));
        Ok(IdGeneratorObject::value(uuid_generator::CLASS, generator))
    });
}
