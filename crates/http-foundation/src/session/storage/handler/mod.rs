//! `Symfony\Component\HttpFoundation\Session\Storage\Handler`, and PHP's
//! session handler interfaces they implement (`\SessionHandlerInterface`,
//! `\SessionUpdateTimestampHandlerInterface`, `\SessionIdInterface`),
//! written from the PHP manual.
//!
//! A handler's methods may throw anything, so they return a
//! [`Throwable`]. `read()`'s `string|false` is `Option`, `gc()`'s
//! `int|false` too. The `instanceof` checks Symfony makes become methods:
//! [`SessionHandlerInterface::as_update_timestamp`] and
//! [`SessionHandlerInterface::is_native`] (`\SessionHandler`, PHP's own
//! handler).
//!
//! Upstream: none

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{PhpString, Thrown, Value};

use crate::exception::Error;
use crate::streamed_response::Throwable;

pub mod abstract_session_handler;
pub mod clearable_session_handler_interface;
pub mod identity_marshaller;
pub mod marshaller_interface;
pub mod marshalling_session_handler;
pub mod migrating_session_handler;
#[cfg(feature = "mongodb")]
pub mod mongo_db_session_handler;
pub mod native_file_session_handler;
pub mod null_session_handler;
#[cfg(feature = "pdo")]
pub mod pdo_session_handler;
pub mod session_handler_factory;
pub mod strict_session_handler;

pub use clearable_session_handler_interface::ClearableSessionHandlerInterface;

/// What a handler method returns, or what it threw.
/// `?string $existingSessionId`: the id of the session that existed when it
/// was read. A session destroyed after it was read, for example by a
/// concurrent logout, must not be recreated by a write.
#[derive(Debug, Default)]
pub struct ExistingSession(Mutex<Option<Vec<u8>>>);

impl ExistingSession {
    fn id(&self) -> MutexGuard<'_, Option<Vec<u8>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// After a read: the session exists when it has data.
    pub fn set_read(&self, session_id: &[u8], data: &[u8]) {
        *self.id() = (!data.is_empty()).then(|| session_id.to_vec());
    }

    /// Before the session is destroyed.
    pub fn forget(&self, session_id: &[u8]) {
        self.id().take_if(|id| id == session_id);
    }

    /// `$sessionId === $this->existingSessionId`.
    pub fn is(&self, session_id: &[u8]) -> bool {
        self.id().as_deref() == Some(session_id)
    }
}

/// The `ttl` option: seconds, or a `\Closure` that returns them.
#[derive(Clone)]
pub enum Ttl {
    /// An `int`.
    Seconds(i64),
    /// A `\Closure`, called at each write.
    Callback(Arc<dyn Fn() -> i64 + Send + Sync>),
}

impl fmt::Debug for Ttl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Seconds(seconds) => f.debug_tuple("Seconds").field(seconds).finish(),
            Self::Callback(_) => f.write_str("Callback(..)"),
        }
    }
}

impl Ttl {
    /// The seconds: the callback's answer for a `\Closure`.
    pub fn seconds(&self) -> i64 {
        match self {
            Self::Seconds(seconds) => *seconds,
            Self::Callback(callback) => callback(),
        }
    }
}

/// `(int) ($ttl ?? ini_get('session.gc_maxlifetime'))`: the lifetime of a
/// written session.
pub fn max_lifetime(ttl: Option<&Ttl>) -> i64 {
    ttl.map_or_else(
        || {
            php2rs_compatibility_tools::value::numeric::int_cast(&Value::String(
                crate::php_session::ini_get("gc_maxlifetime").unwrap_or_default(),
            ))
        },
        Ttl::seconds,
    )
}

pub type HandlerResult<T> = Result<T, Throwable>;

/// What a handler throws, with its PHP class and message.
#[must_use]
pub fn thrown(e: &Throwable) -> Thrown {
    if let Some(e) = e.downcast_ref::<Error>() {
        return Thrown::new(e.class().name(), e.message().clone(), 0);
    }
    #[cfg(feature = "pdo")]
    if let Some(e) = e.downcast_ref::<symfony_php_pdo::PdoException>() {
        return Thrown::new("PDOException", e.message.as_str(), e.code);
    }
    #[cfg(feature = "pdo")]
    if let Some(e) = e.downcast_ref::<php2rust_doctrine_dbal::Exception>() {
        return Thrown::new(e.class(), e.message().clone(), 0);
    }
    Thrown::new("Exception", e.to_string(), 0)
}

/// `\SessionHandlerInterface`.
pub trait SessionHandlerInterface: fmt::Debug + Send + Sync {
    /// `get_debug_type($handler)`.
    fn class(&self) -> String;

    /// `open($savePath, $sessionName)`.
    fn open(&self, save_path: &[u8], session_name: &[u8]) -> HandlerResult<bool>;

    /// `close()`.
    fn close(&self) -> HandlerResult<bool>;

    /// `read($sessionId)`: `None` is `false`.
    fn read(&self, session_id: &[u8]) -> HandlerResult<Option<PhpString>>;

    /// `write($sessionId, $data)`.
    fn write(&self, session_id: &[u8], data: &[u8]) -> HandlerResult<bool>;

    /// `destroy($sessionId)`.
    fn destroy(&self, session_id: &[u8]) -> HandlerResult<bool>;

    /// `gc($maxlifetime)`: `None` is `false`.
    fn gc(&self, max_lifetime: i64) -> HandlerResult<Option<i64>>;

    /// The handler as a `\SessionUpdateTimestampHandlerInterface`, if it
    /// is one.
    fn as_update_timestamp(&self) -> Option<&dyn SessionUpdateTimestampHandlerInterface> {
        None
    }

    /// The class that declares `write()`, which a `TypeError` for its
    /// arguments names (`AbstractSessionHandler` for its subclasses that
    /// keep its `write()`).
    fn write_class(&self) -> String {
        self.class()
    }

    /// The same for `updateTimestamp()`.
    fn update_timestamp_class(&self) -> String {
        self.class()
    }

    /// The handler as a `\SessionIdInterface`, if it is one: PHP then
    /// asks it for new ids (`create_sid()`).
    fn as_session_id(&self) -> Option<&dyn SessionIdInterface> {
        None
    }

    /// The handler as a [`ClearableSessionHandlerInterface`], if it is one.
    fn as_clearable(&self) -> Option<&dyn ClearableSessionHandlerInterface> {
        None
    }

    /// `$handler instanceof \SessionHandler`.
    fn is_native(&self) -> bool {
        false
    }

    /// `$handler instanceof StrictSessionHandler && $handler->isWrapper()`.
    fn is_strict_wrapper(&self) -> bool {
        false
    }

    /// The handler as `Any`, for `$handler instanceof <a handler class>` (a
    /// handler that gives `None` is of no other class).
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        None
    }
}

/// `\SessionUpdateTimestampHandlerInterface`.
pub trait SessionUpdateTimestampHandlerInterface {
    /// `validateId($sessionId)`.
    fn validate_id(&self, session_id: &[u8]) -> HandlerResult<bool>;

    /// `updateTimestamp($sessionId, $data)`.
    fn update_timestamp(&self, session_id: &[u8], data: &[u8]) -> HandlerResult<bool>;
}

/// `\SessionIdInterface`.
pub trait SessionIdInterface {
    /// `create_sid()`.
    fn create_sid(&self) -> HandlerResult<PhpString>;
}

/// `session_create_id() ?: throw new \RuntimeException(...)`, which every
/// handler's `create_sid()` is.
pub fn create_sid() -> HandlerResult<PhpString> {
    match crate::php_session::session_create_id(b"")? {
        Some(id) if Value::String(id.clone()).is_truthy() => Ok(id),
        _ => Err(std::sync::Arc::new(crate::exception::Error::new(
            crate::exception::Class::PhpRuntime,
            "Unable to create a session ID.",
        )) as Throwable),
    }
}
