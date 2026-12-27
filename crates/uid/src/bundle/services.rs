//! The run-time constructors of the services of `UidBundle`
//! (feature `dependency-injection`).
//!
//! Upstream: none

use php_value::{PhpArray, Value};
use symfony_dependency_injection::bundle_support::service::{Service, add_class, string_argument};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::{Error, ErrorKind, Result};

use crate::factory::{
    NAME_BASED_UUID_FACTORY, RANDOM_BASED_UUID_FACTORY, TIME_BASED_UUID_FACTORY, ULID_FACTORY,
    UUID_FACTORY, UlidFactory, UuidArg, UuidFactory, uuid_class,
};
use crate::uuid47_transformer::Uuid47Transformer;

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

/// Declares the constructors of the factories and of `Uuid47Transformer`
/// to `registry`.
pub fn register_classes(registry: &mut ClassRegistry) {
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
