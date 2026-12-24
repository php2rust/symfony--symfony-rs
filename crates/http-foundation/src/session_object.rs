//! A session and a session factory as PHP objects: the values a
//! container's `session_factory` service and its `createSession()` give,
//! which Rust code reads with [`SessionObject::session`] and
//! [`SessionFactoryObject::factory`]. The factory object has the method
//! `createSession()`; the session object has no methods yet. A session
//! handler is a [`SessionHandlerObject`]. Not upstream's.
//!
//! PHP knows every class; here a PHP class that implements
//! `SessionInterface` (a subclass of `Session` in an application or a
//! test) is declared with [`declare_session_class`], so that
//! [`is_session_class`] answers `is_subclass_of($type,
//! SessionInterface::class)` without a session at hand.
//!
//! Upstream: none

use std::sync::{Arc, PoisonError, RwLock};

use php_value::value::Thrown;
use php_value::{Object, PhpArray, PhpObject, Value};

use crate::session::session_factory_interface::SessionFactoryInterface;
use crate::session::session_interface::SessionInterface;
use crate::session::storage::handler::SessionHandlerInterface;

/// `Symfony\Component\HttpFoundation\Session\SessionInterface`.
pub const SESSION_INTERFACE: &str = "Symfony\\Component\\HttpFoundation\\Session\\SessionInterface";

/// `Symfony\Component\HttpFoundation\Session\Session`.
pub const SESSION: &str = "Symfony\\Component\\HttpFoundation\\Session\\Session";

/// `Symfony\Component\HttpFoundation\Session\FlashBagAwareSessionInterface`.
pub const FLASH_BAG_AWARE_SESSION_INTERFACE: &str =
    "Symfony\\Component\\HttpFoundation\\Session\\FlashBagAwareSessionInterface";

/// The classes [`declare_session_class`] declared.
static SESSION_CLASSES: RwLock<Vec<String>> = RwLock::new(Vec::new());

/// Declares a PHP class that implements `SessionInterface` (once).
pub fn declare_session_class(class: &str) {
    let class = class.trim_start_matches('\\');
    let mut classes = SESSION_CLASSES
        .write()
        .unwrap_or_else(PoisonError::into_inner);
    if !classes
        .iter()
        .any(|known| known.eq_ignore_ascii_case(class))
    {
        classes.push(class.to_owned());
    }
}

/// `is_subclass_of($type, SessionInterface::class)`: `Session`,
/// `FlashBagAwareSessionInterface` or a declared class.
pub fn is_session_class(class: &str) -> bool {
    let class = class.trim_start_matches('\\');
    class.eq_ignore_ascii_case(SESSION)
        || class.eq_ignore_ascii_case(FLASH_BAG_AWARE_SESSION_INTERFACE)
        || SESSION_CLASSES
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .any(|known| known.eq_ignore_ascii_case(class))
}

/// `Symfony\Component\HttpFoundation\Session\SessionFactoryInterface`.
pub const SESSION_FACTORY_INTERFACE: &str =
    "Symfony\\Component\\HttpFoundation\\Session\\SessionFactoryInterface";

/// `Symfony\Component\HttpFoundation\Session\SessionFactory`.
pub const SESSION_FACTORY: &str = "Symfony\\Component\\HttpFoundation\\Session\\SessionFactory";

fn downcast<T: PhpObject>(value: &Value) -> Option<Arc<T>> {
    let Value::Object(object) = value else {
        return None;
    };
    let any: Arc<dyn std::any::Any + Send + Sync> = Object::clone(object);
    any.downcast::<T>().ok()
}

/// A session.
#[derive(Debug)]
pub struct SessionObject(Arc<dyn SessionInterface>);

impl SessionObject {
    /// The object of `session`, as a value.
    #[must_use]
    pub fn value(session: Arc<dyn SessionInterface>) -> Value {
        Value::Object(Arc::new(Self(session)))
    }

    /// The session a value holds, if it holds a `SessionObject`.
    #[must_use]
    pub fn session(value: &Value) -> Option<Arc<dyn SessionInterface>> {
        downcast::<Self>(value).map(|object| Arc::clone(&object.0))
    }
}

impl PhpObject for SessionObject {
    fn class(&self) -> &str {
        self.0
            .php_classes()
            .first()
            .copied()
            .unwrap_or(SESSION_INTERFACE)
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(SESSION_INTERFACE)
            || self
                .0
                .php_classes()
                .iter()
                .any(|known| known.eq_ignore_ascii_case(class))
    }
}

/// A session factory, and the class it is an instance of.
pub struct SessionFactoryObject {
    class: String,
    factory: Arc<dyn SessionFactoryInterface>,
}

impl std::fmt::Debug for SessionFactoryObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionFactoryObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl SessionFactoryObject {
    /// The object of `factory`, an instance of `class`, as a value.
    #[must_use]
    pub fn value(class: impl Into<String>, factory: Arc<dyn SessionFactoryInterface>) -> Value {
        Value::Object(Arc::new(Self {
            class: class.into(),
            factory,
        }))
    }

    /// The factory a value holds, if it holds a `SessionFactoryObject`.
    #[must_use]
    pub fn factory(value: &Value) -> Option<Arc<dyn SessionFactoryInterface>> {
        downcast::<Self>(value).map(|object| Arc::clone(&object.factory))
    }
}

impl PhpObject for SessionFactoryObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(&self.class)
            || class.eq_ignore_ascii_case(SESSION_FACTORY_INTERFACE)
    }

    fn methods(&self) -> Vec<String> {
        vec!["createSession".to_owned()]
    }

    /// `createSession()`.
    fn call_method(
        &self,
        name: &str,
        _arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case("createSession") {
            return None;
        }
        Some(
            self.factory
                .create_session()
                .map(SessionObject::value)
                .map_err(|e| Thrown::new(e.class().name(), e.message().clone(), 0)),
        )
    }
}

/// `\SessionHandlerInterface`.
pub const SESSION_HANDLER_INTERFACE: &str = "SessionHandlerInterface";

/// A session handler (the `session.handler` service). It has no methods:
/// Rust code reads the handler with [`SessionHandlerObject::handler`].
#[derive(Debug)]
pub struct SessionHandlerObject {
    class: String,
    handler: Arc<dyn SessionHandlerInterface>,
}

impl SessionHandlerObject {
    /// The object of `handler`, as a value.
    #[must_use]
    pub fn value(handler: Arc<dyn SessionHandlerInterface>) -> Value {
        Value::Object(Arc::new(Self {
            class: handler.class(),
            handler,
        }))
    }

    /// The handler a value holds, if it holds a `SessionHandlerObject`.
    #[must_use]
    pub fn handler(value: &Value) -> Option<Arc<dyn SessionHandlerInterface>> {
        downcast::<Self>(value).map(|object| Arc::clone(&object.handler))
    }
}

impl PhpObject for SessionHandlerObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(&self.class)
            || class.eq_ignore_ascii_case(SESSION_HANDLER_INTERFACE)
            || (class.eq_ignore_ascii_case("SessionUpdateTimestampHandlerInterface")
                && self.handler.as_update_timestamp().is_some())
    }
}
