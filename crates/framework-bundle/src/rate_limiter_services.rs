//! The constructors of the run-time rate limiter services
//! (`Resources/config/rate_limiter.php` and the `limiter.*` services
//! `FrameworkExtension` makes): `CacheStorage`, `InMemoryStorage` and
//! `RateLimiterFactory`.
//!
//! The rate-limiter crate's `RateLimiterFactory` takes no lock factory:
//! the `$lockFactory` argument is checked, then not used (the limiters
//! of one process do not race).
//!
//! Upstream: none

use std::sync::Arc;

use php_value::{Key, PhpArray, Value};
use symfony_cache::adapter::SharedAdapter;
use symfony_cache::dependency_injection::pool_of;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};
use symfony_rate_limiter::RateLimiterFactory;
use symfony_rate_limiter::service_object::{
    CACHE_STORAGE, IN_MEMORY_STORAGE, RATE_LIMITER_FACTORY, RateLimiterFactoryObject, StorageObject,
};
use symfony_rate_limiter::state_classes::StateClasses;
use symfony_rate_limiter::storage::cache_storage::CacheStorage;
use symfony_rate_limiter::storage::in_memory_storage::InMemoryStorage;

fn add(
    registry: &mut ClassRegistry,
    class: &str,
    constructor: impl Fn(&PhpArray) -> Result<Value> + Send + Sync + 'static,
) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(constructor);
    registry.add_class(metadata);
}

/// The argument at `position`, or named `name`; `null` when not given.
fn argument(arguments: &PhpArray, position: i64, name: &str) -> Value {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
        .unwrap_or_default()
}

/// A constructor argument of the wrong type, as PHP's `TypeError`.
fn type_error(class: &str, position: i64, name: &str, ty: &str, given: &Value) -> Error {
    Error::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{class}::__construct(): Argument #{} (${name}) must be of type {ty}, {} given",
            position + 1,
            given.debug_type()
        ),
    )
}

/// Declares the constructors to `registry`.
pub fn register_classes(registry: &mut ClassRegistry) {
    // `new CacheStorage($pool)`.
    add(registry, CACHE_STORAGE, |arguments| {
        let given = argument(arguments, 0, "pool");
        let pool = pool_of(&given).ok_or_else(|| {
            type_error(
                CACHE_STORAGE,
                0,
                "pool",
                "Psr\\Cache\\CacheItemPoolInterface",
                &given,
            )
        })?;
        // The pool's marshaller reads the states back, as PHP's
        // autoloader finds their classes.
        let classes = StateClasses::new();
        for (class, constructor) in classes.constructors() {
            symfony_cache::marshaller::register_class(class, Arc::clone(constructor));
        }
        Ok(StorageObject::value(
            CACHE_STORAGE,
            Arc::new(CacheStorage::with_classes(SharedAdapter(pool), classes)),
        ))
    });
    // `new InMemoryStorage()`.
    add(registry, IN_MEMORY_STORAGE, |_| {
        Ok(StorageObject::value(
            IN_MEMORY_STORAGE,
            Arc::new(InMemoryStorage::new()),
        ))
    });
    // `new RateLimiterFactory($config, $storage, $lockFactory)`.
    add(registry, RATE_LIMITER_FACTORY, |arguments| {
        let config = match argument(arguments, 0, "config") {
            Value::Array(config) => config,
            given => {
                return Err(type_error(
                    RATE_LIMITER_FACTORY,
                    0,
                    "config",
                    "array",
                    &given,
                ));
            }
        };
        let given = argument(arguments, 1, "storage");
        let storage = StorageObject::of(&given).ok_or_else(|| {
            type_error(
                RATE_LIMITER_FACTORY,
                1,
                "storage",
                "Symfony\\Component\\RateLimiter\\Storage\\StorageInterface",
                &given,
            )
        })?;
        let lock_factory = argument(arguments, 2, "lockFactory");
        if !lock_factory.is_null()
            && !lock_factory.as_object().is_some_and(|o| {
                let class = symfony_lock::dependency_injection::LOCK_FACTORY;
                o.class().eq_ignore_ascii_case(class) || o.instance_of(class)
            })
        {
            return Err(type_error(
                RATE_LIMITER_FACTORY,
                2,
                "lockFactory",
                "?Symfony\\Component\\Lock\\LockFactory",
                &lock_factory,
            ));
        }
        let factory = RateLimiterFactory::new(&config, storage)
            .map_err(|e| Error::new(ErrorKind::Other(e.class().to_owned()), e.message()))?;
        Ok(RateLimiterFactoryObject::value(
            RATE_LIMITER_FACTORY,
            Arc::new(factory),
        ))
    });
}
