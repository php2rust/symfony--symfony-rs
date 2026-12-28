//! The run-time constructors of the services of `SemaphoreBundle`
//! (feature `dependency-injection`): `SemaphoreFactory` with its
//! `setLogger()` call, and `StoreFactory::createStore()` for a DSN or a
//! `LockFactory` service (feature `lock`).
//!
//! Upstream: none

use std::sync::{Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::bundle_support::service::{
    Service, add_class, argument, type_error,
};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::exception::{Error, ErrorKind};
use symfony_dependency_injection::logger_object::logger_of;

use crate::store::store_factory::{Connection, StoreFactory};
use crate::{Exception, SemaphoreFactory, Store};

/// `SemaphoreFactory::class`.
pub const SEMAPHORE_FACTORY: &str = "Symfony\\Component\\Semaphore\\SemaphoreFactory";
/// `PersistingStoreInterface::class`.
pub const PERSISTING_STORE_INTERFACE: &str =
    "Symfony\\Component\\Semaphore\\PersistingStoreInterface";
/// `StoreFactory::class`.
pub const STORE_FACTORY: &str = "Symfony\\Component\\Semaphore\\Store\\StoreFactory";

/// The component's exception as the container's error.
fn error(e: &Exception) -> Error {
    Error::new(ErrorKind::Other(e.class_name().to_owned()), e.message())
}

/// The store `store` as a PHP object. It has the method `close()` when its
/// class does; the kernel calls it at shutdown.
pub fn store_value(store: Store) -> Value {
    let methods: &[&str] = if store.as_closeable().is_some() {
        &["close"]
    } else {
        &[]
    };
    Service::new(store.debug_type(), store)
        .implementing(&[PERSISTING_STORE_INTERFACE])
        .with_methods(methods, |store, _, _| {
            store.as_closeable()?.close();
            Some(Ok(Value::Null))
        })
        .into_value()
}

/// The semaphore factory a PHP value holds, if it is a `SemaphoreFactory`
/// service.
pub fn semaphore_factory_of(value: &Value) -> Option<SemaphoreFactory> {
    Service::<Mutex<SemaphoreFactory>>::of(value).map(|factory| {
        factory
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    })
}

/// `new SemaphoreFactory($store)`.
fn new_semaphore_factory(arguments: &PhpArray) -> Result<Value> {
    let store = argument(arguments, 0, "store");
    let store = Service::<Store>::of(&store).cloned().ok_or_else(|| {
        type_error(
            SEMAPHORE_FACTORY,
            0,
            "store",
            PERSISTING_STORE_INTERFACE,
            &store,
        )
    })?;
    Ok(
        Service::new(SEMAPHORE_FACTORY, Mutex::new(SemaphoreFactory::new(store)))
            .with_methods(&["setLogger"], |factory, _, arguments| {
                Some(set_logger(factory, arguments))
            })
            .into_value(),
    )
}

/// `setLogger($logger)`.
fn set_logger(
    factory: &Mutex<SemaphoreFactory>,
    arguments: &[Value],
) -> std::result::Result<Value, Thrown> {
    let logger = arguments.first().cloned().unwrap_or_default();
    let Some(logger) = logger_of(&logger) else {
        return Err(Thrown::new(
            "TypeError",
            format!(
                "{SEMAPHORE_FACTORY}::setLogger(): Argument #1 ($logger) must be of type Psr\\Log\\LoggerInterface, {} given",
                logger.debug_type()
            ),
            0,
        ));
    };
    factory
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .set_logger(logger);
    Ok(Value::Null)
}

/// `StoreFactory::createStore($connection)`: a DSN, or a `LockFactory`
/// service. The container has no other connection object.
fn create_store(arguments: &PhpArray) -> Result<Value> {
    let connection = argument(arguments, 0, "connection");
    #[cfg(feature = "lock")]
    if let Some(factory) = symfony_lock::dependency_injection::lock_factory_of(&connection) {
        return StoreFactory::create_store(Connection::LockFactory(factory))
            .map(store_value)
            .map_err(|e| error(&e));
    }
    if connection.as_object().is_some() {
        return Err(error(&Exception::invalid_argument(format!(
            "Unsupported Connection: \"{}\".",
            connection.debug_type()
        ))));
    }
    let dsn = connection.to_php_string().unwrap_or_default();
    StoreFactory::create_store(Connection::Dsn(&dsn.to_string_lossy()))
        .map(store_value)
        .map_err(|e| error(&e))
}

/// Declares to `registry` the constructors of `SemaphoreFactory` and of the
/// key normalizer, and `StoreFactory::createStore()`.
pub fn register_classes(registry: &mut ClassRegistry) {
    let mut factory = registry
        .class(STORE_FACTORY)
        .map_or_else(|| ClassMetadata::class(STORE_FACTORY), |c| (*c).clone());
    factory
        .methods
        .retain(|method| !method.name.eq_ignore_ascii_case("createStore"));
    registry.add_class(
        factory.with_method(
            MethodMetadata::public("createStore")
                .with_static(true)
                .with_return_type(PERSISTING_STORE_INTERFACE)
                .with_implementation(create_store),
        ),
    );
    add_class(registry, SEMAPHORE_FACTORY, &[], new_semaphore_factory);
    #[cfg(feature = "serializer")]
    add_class(registry, crate::serializer::CLASS, &[], |_| {
        Ok(
            symfony_serializer::component_object::ComponentObject::value(std::sync::Arc::new(
                crate::serializer::SemaphoreKeyNormalizer,
            )),
        )
    });
}
