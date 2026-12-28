//! The run-time constructors of the services of `UidBundle`
//! (feature `dependency-injection`).
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::bundle_support::service::{Service, add_class, string_argument};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::{Error, ErrorKind, Result};

use crate::factory::{
    NAME_BASED_UUID_FACTORY, RANDOM_BASED_UUID_FACTORY, TIME_BASED_UUID_FACTORY, ULID_FACTORY,
    UUID_FACTORY, UlidFactory, UuidArg, UuidFactory, uuid_class,
};
use crate::uuid47_transformer::Uuid47Transformer;
use crate::value::{Uid, UidValue};
use crate::{Uuid, UuidClass};

/// `Uuid47Transformer::class`.
pub const UUID47_TRANSFORMER: &str = "Symfony\\Component\\Uid\\Uuid47Transformer";

/// The component's exception as the container's error.
fn error(e: &crate::Error) -> Error {
    Error::new(
        ErrorKind::Other(e.class().name().to_owned()),
        e.message().to_owned(),
    )
}

/// `new UuidFactory($defaultClass, $timeBasedClass, $nameBasedClass,
/// $randomBasedClass, $timeBasedNode, $nameBasedNamespace)`.
fn new_uuid_factory(arguments: &PhpArray) -> Result<Value> {
    let class = |position: i64, name: &str, default: &str| {
        let given = string_argument(arguments, position, name);
        uuid_class(given.as_deref().unwrap_or(default)).map_err(|e| error(&e))
    };
    let uuid =
        |position: i64, name: &str| string_argument(arguments, position, name).map(UuidArg::String);
    let factory = UuidFactory::new(
        class(0, "defaultClass", "7")?,
        class(1, "timeBasedClass", "7")?,
        class(2, "nameBasedClass", "5")?,
        class(3, "randomBasedClass", "4")?,
        uuid(4, "timeBasedNode"),
        uuid(5, "nameBasedNamespace"),
    )
    .map_err(|e| error(&e))?;
    Ok(Value::new_object(factory))
}

/// A generated uuid as a value.
fn uuid_value(uuid: crate::Result<Uuid>) -> Result<Value> {
    uuid.map(|uuid| UidValue::value(Uid::Uuid(uuid)))
        .map_err(|e| error(&e))
}

/// Declares `Uuid` with the static methods that generate one, and the
/// constructors of the factories and of `Uuid47Transformer`, to
/// `registry`.
pub fn register_classes(registry: &mut ClassRegistry) {
    type Generator = fn(&PhpArray) -> Result<Value>;

    let mut uuid = ClassMetadata::class(UuidClass::Uuid.name());
    let generators: [(&str, Generator); 4] = [
        ("v1", |_| Ok(UidValue::value(Uid::Uuid(Uuid::v1())))),
        ("v4", |_| Ok(UidValue::value(Uid::Uuid(Uuid::v4())))),
        ("v6", |_| uuid_value(Uuid::v6())),
        ("v7", |_| uuid_value(Uuid::v7())),
    ];
    for (name, generator) in generators {
        uuid = uuid.with_method(
            MethodMetadata::public(name)
                .with_static(true)
                .with_implementation(generator),
        );
    }
    registry.add_implementation(uuid);
    add_class(registry, ULID_FACTORY, &[], |_| {
        Ok(Value::new_object(UlidFactory))
    });
    add_class(registry, UUID_FACTORY, &[], new_uuid_factory);
    // Their services come from the methods of "uuid.factory".
    for class in [
        NAME_BASED_UUID_FACTORY,
        RANDOM_BASED_UUID_FACTORY,
        TIME_BASED_UUID_FACTORY,
    ] {
        registry.add_implementation(
            symfony_dependency_injection::class_metadata::ClassMetadata::class(class),
        );
    }
    add_class(registry, UUID47_TRANSFORMER, &[], |arguments| {
        let secret = string_argument(arguments, 0, "secret").unwrap_or_default();
        let transformer = Uuid47Transformer::new(secret.as_bytes()).map_err(|e| error(&e))?;
        Ok(Service::new(UUID47_TRANSFORMER, transformer).into_value())
    });
}
