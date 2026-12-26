//! The run-time constructors of the lock classes a container builds
//! (feature `dependency-injection`): `FrameworkBundle`'s `lock.php`
//! (`LockFactory` with its `setLogger()` call, `FlockStore` and the
//! `StoreFactory::createStore()` factory of the `lock.store` services)
//! and `InMemoryStore`.
//!
//! A store service is a [`StoreObject`], a factory a
//! [`LockFactoryObject`].
//!
//! Upstream: none

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php_value::{Key, PhpArray, PhpObject, Thrown, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::logger_object::logger_of;
use symfony_dependency_injection::{Error, ErrorKind, Result};

use crate::LockInterface;
use crate::exception::Exception;
use crate::lock::Store;
use crate::lock_factory::LockFactory;
use crate::store::store_factory::StoreFactory;
use crate::store::{FlockStore, InMemoryStore};

/// `LockFactory::class`.
pub const LOCK_FACTORY: &str = "Symfony\\Component\\Lock\\LockFactory";
/// `PersistingStoreInterface::class`.
pub const PERSISTING_STORE_INTERFACE: &str = "Symfony\\Component\\Lock\\PersistingStoreInterface";

/// `Lock::class`.
pub const LOCK: &str = "Symfony\\Component\\Lock\\Lock";

/// `LockInterface::class`.
pub const LOCK_INTERFACE: &str = "Symfony\\Component\\Lock\\LockInterface";

/// `SharedLockInterface::class`.
const SHARED_LOCK_INTERFACE: &str = "Symfony\\Component\\Lock\\SharedLockInterface";

/// `StoreFactory::class`.
pub const STORE_FACTORY: &str = "Symfony\\Component\\Lock\\Store\\StoreFactory";

/// A lock store service.
pub struct StoreObject {
    class: String,
    store: Store,
}

impl fmt::Debug for StoreObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("StoreObject").field(&self.class).finish()
    }
}

impl StoreObject {
    /// The store `store` of the class `class`, as a PHP value.
    pub fn value(class: impl Into<String>, store: Store) -> Value {
        Value::new_object(Self {
            class: class.into(),
            store,
        })
    }
}

impl PhpObject for StoreObject {
    fn class(&self) -> &str {
        &self.class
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

/// A `LockFactory` service: `setLogger($logger)` and
/// `createLock($resource, $ttl, $autoRelease)`.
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
        vec!["setLogger".to_owned(), "createLock".to_owned()]
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("createLock") {
            return Some(self.create_lock(arguments));
        }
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

impl LockFactoryObject {
    /// `createLock($resource, $ttl = 300.0, $autoRelease = true)`.
    fn create_lock(&self, arguments: &[Value]) -> std::result::Result<Value, Thrown> {
        let refused = |position: usize, name: &str, ty: &str, given: &Value| {
            Thrown::new(
                "TypeError",
                format!(
                    "{LOCK_FACTORY}::createLock(): Argument #{position} (${name}) must be of type {ty}, {} given",
                    given.debug_type()
                ),
                0,
            )
        };
        let resource = match arguments.first() {
            Some(Value::String(resource)) => resource.to_string_lossy().into_owned(),
            other => {
                let given = other.cloned().unwrap_or_default();
                return Err(refused(1, "resource", "string", &given));
            }
        };
        let ttl = match arguments.get(1) {
            None => crate::lock_factory::DEFAULT_TTL,
            Some(Value::Null) => None,
            Some(ttl @ (Value::Int(_) | Value::Float(_))) => Some(php_value::ops::to_float(ttl)),
            Some(other) => return Err(refused(2, "ttl", "?float", other)),
        };
        let auto_release = arguments.get(2).is_none_or(Value::is_truthy);
        let lock = self.factory().create_lock(&resource, ttl, auto_release);
        Ok(LockObject::value(Arc::new(lock)))
    }
}

/// A `Lock` that `LockFactory::createLock()` gives in a container.
pub struct LockObject(Arc<dyn LockInterface>);

impl fmt::Debug for LockObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("LockObject").finish_non_exhaustive()
    }
}

impl LockObject {
    /// The lock `lock` as a PHP value.
    pub fn value(lock: Arc<dyn LockInterface>) -> Value {
        Value::new_object(Self(lock))
    }
}

impl PhpObject for LockObject {
    fn class(&self) -> &str {
        LOCK
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [LOCK_INTERFACE, SHARED_LOCK_INTERFACE]
            .iter()
            .any(|interface| interface.eq_ignore_ascii_case(class))
    }
}

/// The lock a PHP value holds, if it is a lock service.
pub fn lock_of(value: &Value) -> Option<Arc<dyn LockInterface>> {
    let object = value.as_object()?.downcast_ref::<LockObject>()?;
    Some(Arc::clone(&object.0))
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

/// The store's exception as the container's error.
fn error(e: &Exception) -> Error {
    Error::new(ErrorKind::Other(e.class_name().to_owned()), e.message())
}

/// `StoreFactory::createStore(object|string $connection)`: a DSN, or a
/// connection object that `connection_of` makes a store for.
///
/// This crate knows no connection object of a container. A crate that has
/// one (the Doctrine bundle) gives `connection_of` and declares its own
/// `createStore()` with [`with_create_store`].
///
/// # Errors
///
/// The exception of the store factory.
pub fn create_store(
    arguments: &PhpArray,
    connection_of: impl FnOnce(&Value) -> Option<crate::exception::Result<Store>>,
) -> Result<Value> {
    let connection = argument(arguments, 0, "connection");
    let store = if let Some(store) = connection_of(&connection) {
        store
    } else if connection.as_object().is_some() {
        Err(Exception::invalid_argument(format!(
            "Unsupported Connection: \"{}\".",
            connection.debug_type()
        )))
    } else {
        let dsn = connection.to_php_string().unwrap_or_default();
        StoreFactory::create_store(&dsn.to_string_lossy())
    };
    let store = store.map_err(|e| error(&e))?;
    Ok(StoreObject::value(store.debug_type(), store))
}

/// Declares `StoreFactory` to `registry` with `create_store` as its
/// static `createStore()`, in place of the one it may have.
pub fn with_create_store(
    registry: &mut ClassRegistry,
    create_store: impl Fn(&PhpArray) -> Result<Value> + Send + Sync + 'static,
) {
    let mut metadata = registry
        .class(STORE_FACTORY)
        .map_or_else(|| ClassMetadata::class(STORE_FACTORY), |c| (*c).clone());
    metadata
        .methods
        .retain(|method| !method.name.eq_ignore_ascii_case("createStore"));
    registry.add_class(
        metadata.with_method(
            MethodMetadata::public("createStore")
                .with_static(true)
                .with_return_type(PERSISTING_STORE_INTERFACE)
                .with_implementation(create_store),
        ),
    );
}

/// `new FlockStore($lockPath)`.
fn new_flock_store(arguments: &PhpArray) -> Result<Value> {
    let path = match argument(arguments, 0, "lockPath") {
        Value::Null => None,
        value => value
            .to_php_string()
            .map(|path| path.to_string_lossy().into_owned()),
    };
    let store = FlockStore::new(path.as_deref()).map_err(|e| error(&e))?;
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
/// `FlockStore` and `InMemoryStore`, and `StoreFactory::createStore()`.
pub fn register_classes(registry: &mut ClassRegistry) {
    with_create_store(registry, |arguments| create_store(arguments, |_| None));
    add(registry, LOCK_FACTORY, new_lock_factory);
    add(registry, crate::store::flock_store::CLASS, new_flock_store);
    add(registry, crate::store::in_memory_store::CLASS, |_| {
        Ok(StoreObject::value(
            crate::store::in_memory_store::CLASS,
            Arc::new(InMemoryStore::new()),
        ))
    });
}
