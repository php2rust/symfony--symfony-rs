//! The constructors of the run-time rate limiter services
//! (`Resources/config/rate_limiter.php` and the `limiter.*` services
//! the bundle makes): `CacheStorage`, `InMemoryStorage`,
//! `RateLimiterFactory`, `CompoundRateLimiterFactory` and
//! `RateLimiterBuilder`.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_cache::adapter::SharedAdapter;
use symfony_cache::dependency_injection::pool_of;
use symfony_dependency_injection::argument::RewindableGenerator;
use symfony_dependency_injection::bundle_support::config;
use symfony_dependency_injection::bundle_support::service::{
    Service, add_class, argument, type_error,
};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};
use symfony_dependency_injection::object::arc_of;
use symfony_lock::dependency_injection::lock_factory_of;
use symfony_rate_limiter::service_object::{
    CACHE_STORAGE, IN_MEMORY_STORAGE, RATE_LIMITER_FACTORY, RATE_LIMITER_FACTORY_INTERFACE,
    RateLimiterFactoryObject, STORAGE_INTERFACE, StorageObject,
};
use symfony_rate_limiter::state_classes::StateClasses;
use symfony_rate_limiter::storage::cache_storage::CacheStorage;
use symfony_rate_limiter::storage::in_memory_storage::InMemoryStorage;
use symfony_rate_limiter::storage::storage_interface::StorageInterface;
use symfony_rate_limiter::{
    CompoundRateLimiterFactory, LimiterLockFactory, RateLimiterBuilder, RateLimiterFactory,
};

/// The storage argument at `position`.
fn storage(arguments: &PhpArray, class: &str, position: i64) -> Result<Arc<dyn StorageInterface>> {
    let given = argument(arguments, position, "storage");
    StorageObject::of(&given)
        .ok_or_else(|| type_error(class, position, "storage", STORAGE_INTERFACE, &given))
}

/// The optional lock factory argument at `position`.
fn limiter_lock_factory(
    arguments: &PhpArray,
    class: &str,
    position: i64,
) -> Result<Option<Arc<dyn LimiterLockFactory>>> {
    let given = argument(arguments, position, "lockFactory");
    if given.is_null() {
        return Ok(None);
    }
    let factory = lock_factory_of(&given).ok_or_else(|| {
        let ty = "?Symfony\\Component\\Lock\\LockFactory";
        type_error(class, position, "lockFactory", ty, &given)
    })?;
    Ok(Some(Arc::new(factory)))
}

/// `new CompoundRateLimiterFactory($rateLimiterFactories, $keys)`.
fn compound_factory(arguments: &PhpArray) -> Result<Value> {
    const CLASS: &str = CompoundRateLimiterFactory::CLASS;
    let given = argument(arguments, 0, "rateLimiterFactories");
    let entries: Vec<(Value, Value)> = match &given {
        Value::Array(array) => array
            .iter()
            .map(|(key, value)| (key.to_value(), value.clone()))
            .collect(),
        _ => match arc_of::<RewindableGenerator>(&given) {
            Some(generator) => generator.get_iterator().collect::<Result<_>>()?,
            None => {
                return Err(type_error(
                    CLASS,
                    0,
                    "rateLimiterFactories",
                    "iterable",
                    &given,
                ));
            }
        },
    };
    let mut factories = Vec::with_capacity(entries.len());
    for (name, factory) in entries {
        let factory = RateLimiterFactoryObject::of(&factory).ok_or_else(|| {
            Error::new(
                ErrorKind::Other("TypeError".to_owned()),
                format!(
                    "{CLASS}: a factory must be of type {RATE_LIMITER_FACTORY_INTERFACE}, {} given",
                    factory.debug_type()
                ),
            )
        })?;
        factories.push((Key::from_value(&name).unwrap_or(Key::Int(0)), factory));
    }
    let keys = argument(arguments, 1, "keys");
    let keys = keys.as_array().into_iter().flatten();
    let keys = keys.map(|(name, key)| (name.clone(), config::string(key)));
    let factory = CompoundRateLimiterFactory::with_keys(factories, keys.collect());
    Ok(RateLimiterFactoryObject::value(CLASS, Arc::new(factory)))
}

/// Declares the constructors to `registry`.
pub fn register_classes(registry: &mut ClassRegistry) {
    // `new CacheStorage($pool)`.
    add_class(registry, CACHE_STORAGE, &[], |arguments| {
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
    add_class(registry, IN_MEMORY_STORAGE, &[], |_| {
        Ok(StorageObject::value(
            IN_MEMORY_STORAGE,
            Arc::new(InMemoryStorage::new()),
        ))
    });
    // `new RateLimiterFactory($config, $storage, $lockFactory)`.
    add_class(registry, RATE_LIMITER_FACTORY, &[], |arguments| {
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
        let storage = storage(arguments, RATE_LIMITER_FACTORY, 1)?;
        let lock_factory = limiter_lock_factory(arguments, RATE_LIMITER_FACTORY, 2)?;
        let factory = RateLimiterFactory::new(&config, storage)
            .map_err(|e| Error::new(ErrorKind::Other(e.class().to_owned()), e.message()))?
            .with_lock_factory(lock_factory);
        Ok(RateLimiterFactoryObject::value(
            RATE_LIMITER_FACTORY,
            Arc::new(factory),
        ))
    });
    add_class(
        registry,
        CompoundRateLimiterFactory::CLASS,
        &[],
        compound_factory,
    );
    // `new RateLimiterBuilder($storage, $lockFactory)`.
    add_class(registry, RateLimiterBuilder::CLASS, &[], |arguments| {
        let storage = storage(arguments, RateLimiterBuilder::CLASS, 0)?;
        let lock_factory = limiter_lock_factory(arguments, RateLimiterBuilder::CLASS, 1)?;
        let builder = RateLimiterBuilder::new(storage, lock_factory);
        Ok(Service::new(RateLimiterBuilder::CLASS, builder).into_value())
    });
}
