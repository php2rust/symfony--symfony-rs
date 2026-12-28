//! What `LockAttributeListener` and `LockValueResolver` need of
//! symfony/lock: a `SharedLockInterface`, the `LockFactory` that makes one,
//! and the factories by name.
//!
//! symfony-lock implements the first two traits for its types with its
//! feature `http-kernel`. This crate cannot depend on symfony-lock:
//! symfony-lock uses symfony-cache, whose data collector uses this crate.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use symfony_rate_limiter::LockError;

use crate::exception::{PhpClass, PhpException, Throwable, instance_of, to_thrown};

/// `LockInterface::class`.
pub const LOCK_INTERFACE: &str = "Symfony\\Component\\Lock\\LockInterface";
/// `SharedLockInterface::class`.
pub const SHARED_LOCK_INTERFACE: &str = "Symfony\\Component\\Lock\\SharedLockInterface";
/// `LockConflictedException::class`.
pub const LOCK_CONFLICTED_EXCEPTION: &str =
    "Symfony\\Component\\Lock\\Exception\\LockConflictedException";
/// `LockReleasingException::class`.
pub const LOCK_RELEASING_EXCEPTION: &str =
    "Symfony\\Component\\Lock\\Exception\\LockReleasingException";

/// `SharedLockInterface`. An exception of the lock component is a
/// [`LockError`].
pub trait RequestLock: Send + Sync {
    /// `$lock::class`.
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Lock\\Lock"
    }

    /// `acquire($blocking)`.
    ///
    /// # Errors
    ///
    /// What the lock throws.
    fn acquire(&self, blocking: bool) -> Result<bool, Throwable>;

    /// `acquireRead($blocking)`.
    ///
    /// # Errors
    ///
    /// What the lock throws.
    fn acquire_read(&self, blocking: bool) -> Result<bool, Throwable>;

    /// `refresh($ttl)`.
    ///
    /// # Errors
    ///
    /// What the lock throws.
    fn refresh(&self, ttl: Option<f64>) -> Result<(), Throwable>;

    /// `isAcquired()`.
    ///
    /// # Errors
    ///
    /// What the lock throws.
    fn is_acquired(&self) -> Result<bool, Throwable>;

    /// `release()`.
    ///
    /// # Errors
    ///
    /// What the lock throws.
    fn release(&self) -> Result<(), Throwable>;

    /// `isExpired()`.
    fn is_expired(&self) -> bool;

    /// `getRemainingLifetime()`.
    fn get_remaining_lifetime(&self) -> Option<f64>;
}

/// The part of `LockFactory` that the listener calls.
pub trait RequestLockFactory: Send + Sync {
    /// `createLock($resource, $ttl)`.
    fn create_lock(&self, resource: &str, ttl: Option<f64>) -> Arc<dyn RequestLock>;
}

/// The lock factories by name (`ServiceProviderInterface<LockFactory>`).
pub trait LockFactoryProvider: Send + Sync {
    /// `has($id)`.
    fn has(&self, id: &str) -> bool;

    /// `get($id)`.
    ///
    /// # Errors
    ///
    /// The provider's exception for an unknown factory.
    fn get(&self, id: &str) -> Result<Arc<dyn RequestLockFactory>, Throwable>;

    /// `array_keys(getProvidedServices())`.
    fn provided_services(&self) -> Vec<String>;
}

/// A [`LockFactoryProvider`] over named factories.
#[derive(Clone, Default)]
pub struct LockFactories(pub Vec<(String, Arc<dyn RequestLockFactory>)>);

impl LockFactoryProvider for LockFactories {
    fn has(&self, id: &str) -> bool {
        self.0.iter().any(|(name, _)| name == id)
    }

    fn get(&self, id: &str) -> Result<Arc<dyn RequestLockFactory>, Throwable> {
        self.0
            .iter()
            .find(|(name, _)| name == id)
            .map(|(_, factory)| Arc::clone(factory))
            .ok_or_else(|| {
                PhpException::new(
                    PhpClass::InvalidArgumentException,
                    format!("Lock factory \"{id}\" does not exist."),
                )
                .throwable()
            })
    }

    fn provided_services(&self) -> Vec<String> {
        self.0.iter().map(|(name, _)| name.clone()).collect()
    }
}

/// `new LockConflictedException()`.
pub fn lock_conflicted() -> Throwable {
    Arc::new(LockError {
        class: LOCK_CONFLICTED_EXCEPTION.to_owned(),
        message: String::new(),
        parents: [
            "Symfony\\Component\\Lock\\Exception\\ExceptionInterface",
            "RuntimeException",
            "Exception",
            "Throwable",
        ]
        .map(str::to_owned)
        .to_vec(),
    })
}

/// `$e instanceof LockConflictedException`.
pub(crate) fn is_conflicted(e: &Throwable) -> bool {
    instance_of(&**e, LOCK_CONFLICTED_EXCEPTION)
}

/// A lock as a PHP object (a controller argument).
pub struct LockObject(pub Arc<dyn RequestLock>);

impl LockObject {
    /// The lock as a PHP value.
    pub fn value(lock: Arc<dyn RequestLock>) -> Value {
        Value::new_object(Self(lock))
    }

    /// The lock a value holds, if it is one.
    pub fn of(value: &Value) -> Option<&Arc<dyn RequestLock>> {
        value.as_object()?.downcast_ref::<Self>().map(|o| &o.0)
    }
}

impl fmt::Debug for LockObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("LockObject").field(&self.0.class()).finish()
    }
}

impl PhpObject for LockObject {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [self.0.class(), LOCK_INTERFACE, SHARED_LOCK_INTERFACE]
            .iter()
            .any(|known| known.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        [
            "acquire",
            "acquireRead",
            "refresh",
            "isAcquired",
            "release",
            "isExpired",
            "getRemainingLifetime",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let blocking = matches!(arguments.first(), Some(Value::Bool(true)));
        let result = match name.to_ascii_lowercase().as_str() {
            "acquire" => self.0.acquire(blocking).map(Value::Bool),
            "acquireread" => self.0.acquire_read(blocking).map(Value::Bool),
            "refresh" => {
                let ttl = match arguments.first() {
                    Some(Value::Float(ttl)) => Some(*ttl),
                    #[expect(clippy::cast_precision_loss, reason = "PHP converts an int to float")]
                    Some(Value::Int(ttl)) => Some(*ttl as f64),
                    _ => None,
                };
                self.0.refresh(ttl).map(|()| Value::Null)
            }
            "isacquired" => self.0.is_acquired().map(Value::Bool),
            "release" => self.0.release().map(|()| Value::Null),
            "isexpired" => Ok(Value::Bool(self.0.is_expired())),
            "getremaininglifetime" => Ok(self
                .0
                .get_remaining_lifetime()
                .map_or(Value::Null, Value::Float)),
            _ => return None,
        };
        Some(result.map_err(|e| to_thrown(&*e)))
    }
}
