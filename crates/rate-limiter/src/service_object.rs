//! The rate limiter services as PHP objects, for the container that
//! makes them: a `RateLimiterFactory`, its limiters and a limiter storage.
//!
//! Upstream: none

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

use crate::compound_limiter::CompoundLimiter;
use crate::limiter_interface::LimiterInterface;
use crate::policy::fixed_window_limiter::FixedWindowLimiter;
use crate::policy::no_limiter::NoLimiter;
use crate::policy::sliding_window_limiter::SlidingWindowLimiter;
use crate::policy::token_bucket_limiter::TokenBucketLimiter;
use crate::rate_limit::RateLimit;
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

/// `LimiterInterface::class`.
pub const LIMITER_INTERFACE: &str = "Symfony\\Component\\RateLimiter\\LimiterInterface";

/// `RateLimit::class`.
pub const RATE_LIMIT: &str = "Symfony\\Component\\RateLimiter\\RateLimit";

/// A `RateLimit` as a PHP object.
#[derive(Debug)]
pub struct RateLimitObject(pub RateLimit);

impl RateLimitObject {
    /// The rate limit as a PHP value.
    pub fn value(rate_limit: RateLimit) -> Value {
        Value::new_object(Self(rate_limit))
    }

    /// The rate limit a value holds, if it is one.
    pub fn of(value: &Value) -> Option<&RateLimit> {
        value.as_object()?.downcast_ref::<Self>().map(|o| &o.0)
    }
}

impl PhpObject for RateLimitObject {
    fn class(&self) -> &str {
        RATE_LIMIT
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        ["isAccepted", "getRemainingTokens", "getLimit"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "isaccepted" => Value::Bool(self.0.is_accepted()),
            "getremainingtokens" => Value::Int(self.0.get_remaining_tokens()),
            "getlimit" => Value::Int(self.0.get_limit()),
            _ => return None,
        }))
    }
}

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

    /// `create($key = null)`.
    fn create(&self, arguments: &[Value]) -> Result<Value, Thrown> {
        let key = arguments
            .first()
            .filter(|key| !key.is_null())
            .and_then(Value::to_php_string)
            .map(|key| key.to_string_lossy().into_owned());
        self.factory
            .create(key.as_deref())
            .map(LimiterObject::value)
            .map_err(|e| Thrown::new(e.class(), e.to_string(), 0))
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

    fn methods(&self) -> Vec<String> {
        vec!["create".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("create")
            .then(|| self.create(arguments))
    }
}

/// A limiter service, or what `RateLimiterFactoryInterface::create()`
/// gives to a container.
pub struct LimiterObject(pub Arc<dyn LimiterInterface>);

impl fmt::Debug for LimiterObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("LimiterObject").field(&self.class()).finish()
    }
}

impl LimiterObject {
    /// The limiter as an object of its class.
    pub fn value(limiter: Arc<dyn LimiterInterface>) -> Value {
        Value::new_object(Self(limiter))
    }

    /// The limiter a value holds, if it is one.
    pub fn of(value: &Value) -> Option<Arc<dyn LimiterInterface>> {
        value
            .as_object()?
            .downcast_ref::<Self>()
            .map(|object| Arc::clone(&object.0))
    }
}

impl PhpObject for LimiterObject {
    /// The component's class, or the interface for an application's
    /// limiter.
    fn class(&self) -> &str {
        let limiter: &dyn Any = &*self.0;
        if limiter.is::<CompoundLimiter>() {
            "Symfony\\Component\\RateLimiter\\CompoundLimiter"
        } else if limiter.is::<FixedWindowLimiter>() {
            "Symfony\\Component\\RateLimiter\\Policy\\FixedWindowLimiter"
        } else if limiter.is::<NoLimiter>() {
            "Symfony\\Component\\RateLimiter\\Policy\\NoLimiter"
        } else if limiter.is::<SlidingWindowLimiter>() {
            "Symfony\\Component\\RateLimiter\\Policy\\SlidingWindowLimiter"
        } else if limiter.is::<TokenBucketLimiter>() {
            "Symfony\\Component\\RateLimiter\\Policy\\TokenBucketLimiter"
        } else {
            LIMITER_INTERFACE
        }
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        self.class().eq_ignore_ascii_case(class) || class.eq_ignore_ascii_case(LIMITER_INTERFACE)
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
