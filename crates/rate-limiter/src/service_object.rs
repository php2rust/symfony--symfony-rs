//! The rate limiter services as PHP objects, for the container that
//! makes them: a `RateLimiterFactory` and a limiter storage.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php_value::{PhpArray, PhpObject, Value};

use crate::rate_limiter_factory_interface::RateLimiterFactoryInterface;
use crate::storage::storage_interface::StorageInterface;

/// `RateLimiterFactory::class`.
pub const RATE_LIMITER_FACTORY: &str = "Symfony\\Component\\RateLimiter\\RateLimiterFactory";
/// `RateLimiterFactoryInterface::class`.
pub const RATE_LIMITER_FACTORY_INTERFACE: &str =
    "Symfony\\Component\\RateLimiter\\RateLimiterFactoryInterface";
/// `CacheStorage::class`.
pub const CACHE_STORAGE: &str = "Symfony\\Component\\RateLimiter\\Storage\\CacheStorage";
/// `InMemoryStorage::class`.
pub const IN_MEMORY_STORAGE: &str = "Symfony\\Component\\RateLimiter\\Storage\\InMemoryStorage";
/// `StorageInterface::class`.
pub const STORAGE_INTERFACE: &str = "Symfony\\Component\\RateLimiter\\Storage\\StorageInterface";

/// A rate limiter factory service.
pub struct RateLimiterFactoryObject {
    class: String,
    factory: Arc<dyn RateLimiterFactoryInterface>,
}

impl fmt::Debug for RateLimiterFactoryObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("RateLimiterFactoryObject")
            .field(&self.class)
            .finish()
    }
}

impl RateLimiterFactoryObject {
    /// The factory as an object of `class`.
    pub fn value(class: impl Into<String>, factory: Arc<dyn RateLimiterFactoryInterface>) -> Value {
        Value::new_object(Self {
            class: class.into(),
            factory,
        })
    }

    /// The factory a value holds, if it is one.
    pub fn of(value: &Value) -> Option<Arc<dyn RateLimiterFactoryInterface>> {
        value
            .as_object()?
            .downcast_ref::<Self>()
            .map(|object| Arc::clone(&object.factory))
    }
}

impl PhpObject for RateLimiterFactoryObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        self.class.eq_ignore_ascii_case(class)
            || class.eq_ignore_ascii_case(RATE_LIMITER_FACTORY_INTERFACE)
    }
}

/// A limiter storage service.
pub struct StorageObject {
    class: String,
    storage: Arc<dyn StorageInterface>,
}

impl fmt::Debug for StorageObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("StorageObject").field(&self.class).finish()
    }
}

impl StorageObject {
    /// The storage as an object of `class`.
    pub fn value(class: impl Into<String>, storage: Arc<dyn StorageInterface>) -> Value {
        Value::new_object(Self {
            class: class.into(),
            storage,
        })
    }

    /// The storage a value holds, if it is one.
    pub fn of(value: &Value) -> Option<Arc<dyn StorageInterface>> {
        value
            .as_object()?
            .downcast_ref::<Self>()
            .map(|object| Arc::clone(&object.storage))
    }
}

impl PhpObject for StorageObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        self.class.eq_ignore_ascii_case(class) || class.eq_ignore_ascii_case(STORAGE_INTERFACE)
    }
}
