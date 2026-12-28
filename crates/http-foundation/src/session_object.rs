//! A session and a session factory as PHP objects: the values a
//! container's `session_factory` service and its `createSession()` give,
//! which Rust code reads with [`SessionObject::session`] and
//! [`SessionFactoryObject::factory`]. The factory object has the method
//! `createSession()`; the session object has the methods of
//! `SessionInterface` (but those of the bags' registration) and
//! `getFlashBag()`, whose object is a [`FlashBagObject`]. A session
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

use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Value};

use crate::exception::Result;
use crate::request_object::thrown;
use crate::session::flash::flash_bag_interface::FlashBagInterface;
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

    fn methods(&self) -> Vec<String> {
        SESSION_METHODS
            .iter()
            .copied()
            .chain(self.0.as_flash_bag_aware().map(|_| "getFlashBag"))
            .map(str::to_owned)
            .collect()
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        call_session_method(self.0.as_ref(), name, arguments)
            .map(|result| result.map_err(|error| thrown(&error)))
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

/// The methods of a [`SessionObject`].
const SESSION_METHODS: &[&str] = &[
    "start",
    "getId",
    "setId",
    "getName",
    "setName",
    "invalidate",
    "migrate",
    "save",
    "has",
    "get",
    "set",
    "all",
    "replace",
    "remove",
    "clear",
    "isStarted",
];

/// The string argument at `position`.
fn text(arguments: &[Value], position: usize) -> String {
    arguments
        .get(position)
        .and_then(Value::to_php_string)
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// The array argument at `position`, `[]` when not given.
fn array(arguments: &[Value], position: usize) -> PhpArray {
    arguments
        .get(position)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

/// `?int $lifetime`.
fn lifetime(arguments: &[Value], position: usize) -> Option<i64> {
    arguments
        .get(position)
        .filter(|value| !value.is_null())
        .map(php2rs_compatibility_tools::value::ops::to_int)
}

/// `$session->$name(...$arguments)`; `None` for another method.
fn call_session_method(
    session: &dyn SessionInterface,
    name: &str,
    arguments: &[Value],
) -> Option<Result<Value>> {
    let null = |()| Value::Null;
    let argument = |i: usize| arguments.get(i).cloned().unwrap_or_default();
    Some(match name.to_ascii_lowercase().as_str() {
        "start" => session.start().map(Value::Bool),
        "getid" => Ok(Value::from(session.get_id())),
        "setid" => session.set_id(&text(arguments, 0)).map(null),
        "getname" => Ok(Value::from(session.get_name())),
        "setname" => session.set_name(&text(arguments, 0)).map(null),
        "invalidate" => session.invalidate(lifetime(arguments, 0)).map(Value::Bool),
        "migrate" => session
            .migrate(argument(0).is_truthy(), lifetime(arguments, 1))
            .map(Value::Bool),
        "save" => session.save().map(null),
        "has" => session.has(&text(arguments, 0)).map(Value::Bool),
        "get" => session.get(&text(arguments, 0), argument(1)),
        "set" => session.set(&text(arguments, 0), argument(1)).map(null),
        "all" => session.all().map(Value::Array),
        "replace" => session.replace(&array(arguments, 0)).map(null),
        "remove" => session.remove(&text(arguments, 0)),
        "clear" => session.clear().map(null),
        "isstarted" => Ok(Value::Bool(session.is_started())),
        "getflashbag" => session
            .as_flash_bag_aware()?
            .get_flash_bag()
            .map(|flash_bag| Value::new_object(FlashBagObject(flash_bag))),
        _ => return None,
    })
}

/// `Symfony\Component\HttpFoundation\Session\Flash\FlashBagInterface`.
const FLASH_BAG_INTERFACE: &str =
    "Symfony\\Component\\HttpFoundation\\Session\\Flash\\FlashBagInterface";

/// The flash bag of a session.
pub struct FlashBagObject(Arc<dyn FlashBagInterface>);

impl std::fmt::Debug for FlashBagObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FlashBagObject").finish_non_exhaustive()
    }
}

impl PhpObject for FlashBagObject {
    fn class(&self) -> &str {
        FLASH_BAG_INTERFACE
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        [
            "add", "set", "peek", "peekAll", "get", "all", "setAll", "has", "keys",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        let null = |()| Value::Null;
        let kind = text(arguments, 0);
        let argument = arguments.get(1).cloned().unwrap_or_default();
        let result = match name.to_ascii_lowercase().as_str() {
            "add" => self.0.add(&kind, argument).map(null),
            "set" => self.0.set(&kind, argument).map(null),
            "peek" => self.0.peek(&kind, array(arguments, 1)).map(Value::Array),
            "peekall" => self.0.peek_all().map(Value::Array),
            "get" => self.0.get(&kind, array(arguments, 1)).map(Value::Array),
            "all" => self.0.all().map(Value::Array),
            "setall" => self.0.set_all(array(arguments, 0)).map(null),
            "has" => self.0.has(&kind).map(Value::Bool),
            "keys" => self.0.keys().map(|keys| Value::Array(PhpArray::list(keys))),
            _ => return None,
        };
        Some(result.map_err(|error| thrown(&error)))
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
