//! The run-time constructors of the lock classes a container builds
//! (feature `dependency-injection`): `FrameworkBundle`'s `lock.php`
//! (`LockFactory` with its `setLogger()` call, `FlockStore`) and
//! `InMemoryStore`.
//!
//! A store service is a [`StoreObject`], a factory a
//! [`LockFactoryObject`].
//!
//! Upstream: none

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php_value::{Key, PhpArray, PhpObject, Thrown, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::logger_object::logger_of;
use symfony_dependency_injection::{Error, ErrorKind, Result};

use crate::lock::Store;
use crate::lock_factory::LockFactory;
use crate::store::{FlockStore, InMemoryStore};

/// `LockFactory::class`.
pub const LOCK_FACTORY: &str = "Symfony\\Component\\Lock\\LockFactory";
/// `PersistingStoreInterface::class`.
pub const PERSISTING_STORE_INTERFACE: &str = "Symfony\\Component\\Lock\\PersistingStoreInterface";

/// A lock store service.
pub struct StoreObject {
    class: &'static str,
    store: Store,
}

impl fmt::Debug for StoreObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("StoreObject").field(&self.class).finish()
    }
}

impl StoreObject {
    /// The store `store` of the class `class`, as a PHP value.
    pub fn value(class: &'static str, store: Store) -> Value {
        Value::new_object(Self { class, store })
    }
}

impl PhpObject for StoreObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        PERSISTING_STORE_INTERFACE.eq_ignore_ascii_case(class)
    }
}

/// The store a PHP value holds, if it is a store service.
pub fn store_of(value: &Value) -> Option<Store> {
    let object = value.as_object()?.downcast_ref::<StoreObject>()?;
    Some(Arc::clone(&object.store))
}

/// A `LockFactory` service: `setLogger($logger)`.
pub struct LockFactoryObject(Mutex<LockFactory>);

impl fmt::Debug for LockFactoryObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("LockFactoryObject").finish_non_exhaustive()
    }
}

impl LockFactoryObject {
    /// The factory `factory` as a PHP value.
    pub fn value(factory: LockFactory) -> Value {
        Value::new_object(Self(Mutex::new(factory)))
    }

    fn factory(&self) -> std::sync::MutexGuard<'_, LockFactory> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl PhpObject for LockFactoryObject {
    fn class(&self) -> &str {
        LOCK_FACTORY
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["setLogger".to_owned()]
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case("setLogger") {
            return None;
        }
        let logger = arguments.first().cloned().unwrap_or_default();
        Some(match logger_of(&logger) {
            Some(logger) => {
                self.factory().set_logger(logger);
                Ok(Value::Null)
            }
            None => Err(Thrown::new(
                "TypeError",
                format!(
                    "{LOCK_FACTORY}::setLogger(): Argument #1 ($logger) must be of type Psr\\Log\\LoggerInterface, {} given",
                    logger.debug_type()
                ),
                0,
            )),
        })
    }
}

/// The lock factory a PHP value holds, if it is a `LockFactory` service.
pub fn lock_factory_of(value: &Value) -> Option<LockFactory> {
    let object = value.as_object()?.downcast_ref::<LockFactoryObject>()?;
    Some(object.factory().clone())
}

fn argument(arguments: &PhpArray, position: i64, name: &str) -> Value {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
        .unwrap_or_default()
}

/// `new LockFactory($store)`.
fn new_lock_factory(arguments: &PhpArray) -> Result<Value> {
    let store = argument(arguments, 0, "store");
    let Some(store) = store_of(&store) else {
        return Err(Error::new(
            ErrorKind::Other("TypeError".to_owned()),
            format!(
                "{LOCK_FACTORY}::__construct(): Argument #1 ($store) must be of type {PERSISTING_STORE_INTERFACE}, {} given",
                store.debug_type()
            ),
        ));
    };
    Ok(LockFactoryObject::value(LockFactory::new(store)))
}

/// `new FlockStore($lockPath)`.
fn new_flock_store(arguments: &PhpArray) -> Result<Value> {
    let path = match argument(arguments, 0, "lockPath") {
        Value::Null => None,
        value => value
            .to_php_string()
            .map(|path| path.to_string_lossy().into_owned()),
    };
    let store = FlockStore::new(path.as_deref())
        .map_err(|e| Error::new(ErrorKind::Other(e.class_name().to_owned()), e.message()))?;
    Ok(StoreObject::value(
        crate::store::flock_store::CLASS,
        Arc::new(store),
    ))
}

/// Adds `class` to `registry` with `constructor`, keeping what the
/// registry knows of it.
fn add(registry: &mut ClassRegistry, class: &str, constructor: fn(&PhpArray) -> Result<Value>) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(constructor);
    registry.add_class(metadata);
}

/// Declares to `registry` the constructors of `LockFactory`,
/// `FlockStore` and `InMemoryStore`.
pub fn register_classes(registry: &mut ClassRegistry) {
    add(registry, LOCK_FACTORY, new_lock_factory);
    add(registry, crate::store::flock_store::CLASS, new_flock_store);
    add(registry, crate::store::in_memory_store::CLASS, |_| {
        Ok(StoreObject::value(
            crate::store::in_memory_store::CLASS,
            Arc::new(InMemoryStore::new()),
        ))
    });
}
