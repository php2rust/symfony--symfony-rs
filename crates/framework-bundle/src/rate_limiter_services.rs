//! The constructors of the run-time rate limiter services
//! (`Resources/config/rate_limiter.php` and the `limiter.*` services
//! `FrameworkExtension` makes): `CacheStorage`, `InMemoryStorage`,
//! `RateLimiterFactory` and `RateLimitAttributeListener`.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::{Key, PhpArray, Value};
use symfony_cache::adapter::SharedAdapter;
use symfony_cache::dependency_injection::pool_of;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_event_dispatcher::dependency_injection::CallableObject;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::rate_limit_attribute_listener::{
    self, RateLimitAttributeListener, RateLimiterProvider,
};
use symfony_http_kernel::services::arc_of;
use symfony_lock::dependency_injection::lock_factory_of;
use symfony_rate_limiter::service_object::{
    CACHE_STORAGE, IN_MEMORY_STORAGE, RATE_LIMITER_FACTORY, RateLimiterFactoryObject, StorageObject,
};
use symfony_rate_limiter::state_classes::StateClasses;
use symfony_rate_limiter::storage::cache_storage::CacheStorage;
use symfony_rate_limiter::storage::in_memory_storage::InMemoryStorage;
use symfony_rate_limiter::{LimiterLockFactory, RateLimiterFactory, RateLimiterFactoryInterface};

/// The limiters of the attribute listener: the locator of the services
/// tagged `rate_limiter`.
struct LocatedLimiters(Arc<ServiceLocator>);

impl RateLimiterProvider for LocatedLimiters {
    fn has(&self, id: &str) -> bool {
        self.0.has(id)
    }

    fn get(
        &self,
        id: &str,
    ) -> std::result::Result<Arc<dyn RateLimiterFactoryInterface>, Throwable> {
        let service = self.0.get(id).map_err(|e| Arc::new(e) as Throwable)?;
        RateLimiterFactoryObject::of(&service).ok_or_else(|| {
            Arc::new(Error::new(
                ErrorKind::Other("TypeError".to_owned()),
                format!(
                    "The service \"{id}\" must be a Symfony\\Component\\RateLimiter\\RateLimiterFactoryInterface, {} given",
                    service.debug_type()
                ),
            )) as Throwable
        })
    }

    fn provided_services(&self) -> Vec<String> {
        self.0
            .get_provided_services()
            .into_iter()
            .map(|(id, _)| id)
            .collect()
    }
}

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
    // `new RateLimitAttributeListener($limiters, $expressionLanguage)`: the
    // listener makes its own `ExpressionLanguage`; the container's (with a
    // cache pool) only caches the parsed expressions.
    add(
        registry,
        rate_limit_attribute_listener::CLASS,
        |arguments| {
            let given = argument(arguments, 0, "limiters");
            let limiters = arc_of::<ServiceLocator>(&given).ok_or_else(|| {
                type_error(
                    rate_limit_attribute_listener::CLASS,
                    0,
                    "limiters",
                    "Symfony\\Contracts\\Service\\ServiceProviderInterface",
                    &given,
                )
            })?;
            let listener =
                RateLimitAttributeListener::new(Arc::new(LocatedLimiters(limiters)), None);
            Ok(CallableObject::subscriber(Arc::new(listener)).into_value())
        },
    );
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
        let given = argument(arguments, 2, "lockFactory");
        let lock_factory = lock_factory_of(&given);
        if lock_factory.is_none() && !given.is_null() {
            return Err(type_error(
                RATE_LIMITER_FACTORY,
                2,
                "lockFactory",
                "?Symfony\\Component\\Lock\\LockFactory",
                &given,
            ));
        }
        let factory = RateLimiterFactory::new(&config, storage)
            .map_err(|e| Error::new(ErrorKind::Other(e.class().to_owned()), e.message()))?
            .with_lock_factory(lock_factory.map(|f| Arc::new(f) as Arc<dyn LimiterLockFactory>));
        Ok(RateLimiterFactoryObject::value(
            RATE_LIMITER_FACTORY,
            Arc::new(factory),
        ))
    });
}
