//! Service objects whose methods the run-time classes call by name.
//!
//! PHP calls methods on services: `Container::reset()` calls `reset()` on
//! every `ResetInterface` service, and `ServicesResetter` calls the
//! configured reset methods (`$service->$resetMethod()`, with
//! `method_exists()` for a `?`-prefixed one). A php-value object has no
//! methods, so a service that needs them is a [`ServiceObject`]: a class
//! name, the interfaces it implements, a method table and its public
//! properties. A lazy proxy ([`ServiceObject::lazy_proxy`]) initializes
//! its real instance on its first method call, as a ghost or virtual
//! proxy does; until then it is an uninitialized lazy object. Its real
//! instance may be any object ([`ServiceObject::lazy`]); once created,
//! the proxy's properties are its properties, and
//! [`initialize_lazy_object`] gives it.
//!
//! [`call_method`], [`method_exists`], [`is_resettable`] and
//! [`is_uninitialized_lazy_object`] answer for any value: a
//! [`ServiceObject`], a [`Container`] or a [`ServicesResetter`] (both
//! `ResetInterface`s); any other object has no callable method.
//!
//! Upstream: none

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};

use php2rs_compatibility_tools::value::value::PhpObject;
use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::container::Container;
use crate::container_builder::CONTAINER_CLASS;
use crate::exception::{Error, ErrorKind, Result};
use crate::object::downcast;
use crate::services_resetter::ServicesResetter;

/// `Symfony\Contracts\Service\ResetInterface`.
pub const RESET_INTERFACE: &str = "Symfony\\Contracts\\Service\\ResetInterface";

/// `Symfony\Contracts\Service\ShutdownInterface`.
pub const SHUTDOWN_INTERFACE: &str = "Symfony\\Contracts\\Service\\ShutdownInterface";

/// A method: called with the object and the arguments.
pub type Method = Arc<dyn Fn(&ServiceObject, &[Value]) -> Result<Value> + Send + Sync>;

pub type Initializer = Box<dyn FnMut() -> Result<Value> + Send>;

enum Lazy {
    Uninitialized(Initializer),
    Initializing,
    Initialized(Value),
}

/// A lazy object made by `make`, whose `initializer` gets the object
/// itself (`$lazyLoad`): the service that it creates can refer to it.
pub fn self_referencing(
    make: impl FnOnce(Initializer) -> Result<Value>,
    mut initializer: impl FnMut(&Value) -> Result<Value> + Send + 'static,
) -> Result<Value> {
    let this: Arc<OnceLock<Weak<dyn PhpObject>>> = Arc::new(OnceLock::new());
    let own = Arc::clone(&this);
    let object = make(Box::new(move || {
        let object = own.get().and_then(Weak::upgrade);
        initializer(&object.map_or(Value::Null, Value::Object))
    }))?;
    if let Value::Object(object) = &object {
        let _ = this.set(Arc::downgrade(object));
    }
    Ok(object)
}

/// An object with a class, interfaces, methods and public properties.
pub struct ServiceObject {
    class: String,
    interfaces: Vec<String>,
    methods: Vec<(String, Option<Method>)>,
    properties: Mutex<PhpArray>,
    /// `None` for an object that is not lazy.
    lazy: Mutex<Option<Lazy>>,
}

impl fmt::Debug for ServiceObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}#{:p}", self.class, std::ptr::from_ref(self))
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// PHP's `Error` for a call to a method the class does not have.
pub fn undefined_method(class: &str, method: &str) -> Error {
    Error::new(
        ErrorKind::Other("Error".to_owned()),
        format!("Call to undefined method {class}::{method}()"),
    )
}

impl ServiceObject {
    /// An object of `class` with no interfaces, methods or properties.
    pub fn new(class: impl Into<String>) -> Self {
        Self {
            class: class.into(),
            interfaces: Vec::new(),
            methods: Vec::new(),
            properties: Mutex::new(PhpArray::new()),
            lazy: Mutex::new(None),
        }
    }

    /// A lazy proxy of `class`: `methods` are the class's method names,
    /// forwarded to the instance `initializer` creates on the first call.
    pub fn lazy_proxy(
        class: impl Into<String>,
        interfaces: &[&str],
        methods: &[&str],
        mut initializer: impl FnMut() -> Result<Self> + Send + 'static,
    ) -> Self {
        Self::lazy(
            class,
            interfaces.iter().map(|&i| i.to_owned()).collect(),
            methods.iter().map(|&m| m.to_owned()).collect(),
            move || initializer().map(Self::into_value),
        )
    }

    /// A lazy proxy of `class` over any object: `methods` are the class's
    /// method names, forwarded to the object `initializer` creates on
    /// the first call (`ReflectionClass::newLazyProxy()`).
    pub fn lazy(
        class: impl Into<String>,
        interfaces: Vec<String>,
        methods: Vec<String>,
        initializer: impl FnMut() -> Result<Value> + Send + 'static,
    ) -> Self {
        Self {
            class: class.into(),
            interfaces,
            methods: methods.into_iter().map(|m| (m, None)).collect(),
            properties: Mutex::new(PhpArray::new()),
            lazy: Mutex::new(Some(Lazy::Uninitialized(Box::new(initializer)))),
        }
    }

    /// The real instance of an initialized lazy proxy.
    fn initialized(&self) -> Option<Value> {
        match &*lock(&self.lazy) {
            Some(Lazy::Initialized(real)) => Some(real.clone()),
            _ => None,
        }
    }

    /// Whether this is a lazy object, initialized or not.
    pub fn is_lazy_object(&self) -> bool {
        lock(&self.lazy).is_some()
    }

    /// `ReflectionClass::resetAsLazyProxy()`: the object becomes an
    /// uninitialized lazy proxy of the object `initializer` creates on
    /// first use. Its properties are dropped; its class, interfaces and
    /// methods stay.
    pub fn reset_as_lazy_proxy(&self, initializer: impl FnMut() -> Result<Value> + Send + 'static) {
        *lock(&self.properties) = PhpArray::new();
        *lock(&self.lazy) = Some(Lazy::Uninitialized(Box::new(initializer)));
    }

    /// Declares an implemented interface (or parent class).
    #[must_use]
    pub fn implements(mut self, interface: impl Into<String>) -> Self {
        self.interfaces.push(interface.into());
        self
    }

    /// Adds a method.
    #[must_use]
    pub fn method(
        mut self,
        name: impl Into<String>,
        method: impl Fn(&Self, &[Value]) -> Result<Value> + Send + Sync + 'static,
    ) -> Self {
        self.methods.push((name.into(), Some(Arc::new(method))));
        self
    }

    /// Sets a public property.
    #[must_use]
    pub fn with_property(self, name: &str, value: Value) -> Self {
        self.set_property(name, value);
        self
    }

    /// The object as a PHP value.
    pub fn into_value(self) -> Value {
        Value::Object(Arc::new(self))
    }

    pub fn class(&self) -> &str {
        &self.class
    }

    /// `$object instanceof $class`.
    pub fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        self.class == class || self.interfaces.iter().any(|i| i == class)
    }

    /// `$object->$name`.
    pub fn property(&self, name: &str) -> Option<Value> {
        if let Some(real) = self.initialized() {
            return real
                .as_object()?
                .properties()
                .get(&php2rs_compatibility_tools::value::Key::from_bytes(
                    name.as_bytes(),
                ))
                .cloned();
        }
        lock(&self.properties)
            .get(&php2rs_compatibility_tools::value::Key::from_bytes(
                name.as_bytes(),
            ))
            .cloned()
    }

    /// `$object->$name = $value`.
    pub fn set_property(&self, name: &str, value: Value) {
        if let Some(real) = self.initialized()
            && let Some(real) = downcast::<Self>(&real)
        {
            real.set_property(name, value);
            return;
        }
        lock(&self.properties).insert(
            php2rs_compatibility_tools::value::Key::from_bytes(name.as_bytes()),
            value,
        );
    }

    /// `$object->$name` as PHP reads it: a lazy object is initialized
    /// first.
    pub fn read_property(&self, name: &str) -> Result<Option<Value>> {
        if let Some(real) = self.instance() {
            real?;
        }
        match self.property(name) {
            // An undefined property goes to `__get()`, as PHP's does.
            None if self.method_exists("__get") => {
                self.call("__get", &[Value::from(name)]).map(Some)
            }
            property => Ok(property),
        }
    }

    /// `$object->$name = $value` as PHP writes it: a lazy object is
    /// initialized first.
    pub fn write_property(&self, name: &str, value: Value) -> Result<()> {
        if let Some(real) = self.instance() {
            real?;
        }
        self.set_property(name, value);
        Ok(())
    }

    /// `method_exists($object, $name)` (case-insensitive, as PHP).
    pub fn method_exists(&self, name: &str) -> bool {
        self.methods
            .iter()
            .any(|(m, _)| m.eq_ignore_ascii_case(name))
    }

    /// Whether this is a lazy proxy whose instance is not created yet.
    pub fn is_uninitialized_lazy_object(&self) -> bool {
        lock(&self.lazy)
            .as_ref()
            .is_some_and(|l| !matches!(l, Lazy::Initialized(_)))
    }

    /// Sets the state of a lazy object.
    fn set_lazy(&self, state: Lazy) {
        *lock(&self.lazy) = Some(state);
    }

    /// The real instance of a lazy proxy, created on first use; `None`
    /// for an object that is not lazy.
    fn instance(&self) -> Option<Result<Value>> {
        let state = std::mem::replace(lock(&self.lazy).as_mut()?, Lazy::Initializing);
        Some(match state {
            Lazy::Initialized(real) => {
                self.set_lazy(Lazy::Initialized(real.clone()));
                Ok(real)
            }
            Lazy::Uninitialized(mut initializer) => match initializer() {
                Ok(real) => {
                    self.set_lazy(Lazy::Initialized(real.clone()));
                    Ok(real)
                }
                // The next use tries again.
                Err(e) => {
                    self.set_lazy(Lazy::Uninitialized(initializer));
                    Err(e)
                }
            },
            Lazy::Initializing => Err(Error::new(
                ErrorKind::Other("Error".to_owned()),
                format!(
                    "Lazy object of class {} is already being initialized",
                    self.class
                ),
            )),
        })
    }

    /// `$object->$name(...$args)`.
    pub fn call(&self, name: &str, args: &[Value]) -> Result<Value> {
        if self.is_lazy_object() {
            if !self.method_exists(name) {
                return Err(undefined_method(&self.class, name));
            }
            if let Some(real) = self.instance() {
                return call_method(&real?, name, args);
            }
        }
        match self
            .methods
            .iter()
            .find(|(m, _)| m.eq_ignore_ascii_case(name))
        {
            Some((_, Some(method))) => method(self, args),
            _ => Err(undefined_method(&self.class, name)),
        }
    }
}

impl php2rs_compatibility_tools::value::value::PhpObject for ServiceObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        if let Some(Value::Object(real)) = self.initialized() {
            return real.properties();
        }
        lock(&self.properties).clone()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        self.interfaces
            .iter()
            .any(|i| i.eq_ignore_ascii_case(class))
    }

    /// The methods of the method table, for a caller that calls them by
    /// name through `PhpObject`.
    fn methods(&self) -> Vec<String> {
        self.methods.iter().map(|(name, _)| name.clone()).collect()
    }

    /// [`ServiceObject::call`], whose error is thrown as its class,
    /// message and code; `None` for a method the table does not have.
    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, php2rs_compatibility_tools::value::value::Thrown>> {
        if !self.method_exists(name) {
            return None;
        }
        Some(self.call(name, arguments).map_err(|e| {
            php2rs_compatibility_tools::value::value::Thrown::new(e.class(), e.message(), e.code())
        }))
    }
}

/// `$value->$name(...$args)` on a service.
pub fn call_method(value: &Value, name: &str, args: &[Value]) -> Result<Value> {
    let Value::Object(object) = value else {
        return Err(Error::new(
            ErrorKind::Other("Error".to_owned()),
            format!(
                "Call to a member function {name}() on {}",
                value.debug_type()
            ),
        ));
    };
    if let Some(service) = downcast::<ServiceObject>(value) {
        return service.call(name, args);
    }
    if name.eq_ignore_ascii_case("reset") {
        let shutdown = args.first().is_some_and(Value::is_truthy);
        if let Some(container) = downcast::<Container>(value) {
            if shutdown {
                container.shutdown()?;
            } else {
                container.reset();
            }
            return Ok(Value::Null);
        }
        if let Some(resetter) = downcast::<ServicesResetter>(value) {
            if shutdown {
                resetter.shutdown()?;
            } else {
                resetter.reset()?;
            }
            return Ok(Value::Null);
        }
    }
    match object.call_method(name, args) {
        Some(Ok(value)) => Ok(value),
        Some(Err(thrown)) => Err(Error::from_thrown(&thrown)),
        None => Err(undefined_method(object.class(), name)),
    }
}

/// A PHP `TypeError`.
pub(crate) fn php_type_error(message: String) -> Error {
    Error::new(ErrorKind::Other("TypeError".to_owned()), message)
}

/// `method_exists($value, $name)`.
pub fn method_exists(value: &Value, name: &str) -> bool {
    if let Some(service) = downcast::<ServiceObject>(value) {
        return service.method_exists(name);
    }
    if name.eq_ignore_ascii_case("reset")
        && (downcast::<Container>(value).is_some() || downcast::<ServicesResetter>(value).is_some())
    {
        return true;
    }
    // Any other object: the methods it says it has.
    matches!(value, Value::Object(object)
        if object.methods().iter().any(|m| m.eq_ignore_ascii_case(name)))
}

/// `$value instanceof ShutdownInterface`, or a `Container`, whose
/// `reset()` takes the shutdown flag too.
pub fn is_shutdown_aware(value: &Value) -> bool {
    if let Some(service) = downcast::<ServiceObject>(value) {
        return service.instance_of(SHUTDOWN_INTERFACE) || service.instance_of(CONTAINER_CLASS);
    }
    downcast::<Container>(value).is_some() || downcast::<ServicesResetter>(value).is_some()
}

/// What `Container::reset($shutdown)` calls on each service: `reset()`,
/// with `true` when a service that takes the flag is being shut down.
/// Uninitialized lazy objects are left alone, but not the `resetter`.
/// Returns the first error, after all services had their turn.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the two flags of the upstream method"
)]
pub(crate) fn reset_services(
    services: &[Value],
    resetter: bool,
    shutdown: bool,
    is_this: &dyn Fn(&Value) -> bool,
) -> Option<Error> {
    let mut throwable = None;
    for service in services {
        if is_this(service)
            || !is_resettable(service)
            || (!resetter && is_uninitialized_lazy_object(service))
        {
            continue;
        }
        let arguments: &[Value] = if shutdown && is_shutdown_aware(service) {
            &[Value::Bool(true)]
        } else {
            &[]
        };
        if let Err(e) = call_method(service, "reset", arguments) {
            throwable.get_or_insert(e);
        }
    }
    throwable
}

/// `$value instanceof ResetInterface`.
pub fn is_resettable(value: &Value) -> bool {
    if let Some(service) = downcast::<ServiceObject>(value) {
        return service.instance_of(RESET_INTERFACE) || service.instance_of(SHUTDOWN_INTERFACE);
    }
    downcast::<Container>(value).is_some() || downcast::<ServicesResetter>(value).is_some()
}

/// `isUninitializedLazyObject()` of `Container` and `ServicesResetter`.
pub fn is_uninitialized_lazy_object(value: &Value) -> bool {
    downcast::<ServiceObject>(value).is_some_and(ServiceObject::is_uninitialized_lazy_object)
}

/// `clone $value` of a service object: its properties copied (a shallow
/// copy: objects in them are shared), its methods kept. A lazy proxy is
/// initialized first; its clone is a proxy of a clone of the real
/// instance, as PHP 8.4 clones a lazy proxy. `None` for another value.
pub fn clone_object(value: &Value) -> Option<Result<Value>> {
    let service = downcast::<ServiceObject>(value)?;
    let real = match service.instance() {
        None => {
            return Some(Ok(ServiceObject {
                class: service.class.clone(),
                interfaces: service.interfaces.clone(),
                methods: service.methods.clone(),
                properties: Mutex::new(lock(&service.properties).clone()),
                lazy: Mutex::new(None),
            }
            .into_value()));
        }
        Some(Ok(real)) => real,
        Some(Err(e)) => return Some(Err(e)),
    };
    let real = match clone_object(&real) {
        Some(Ok(real)) => real,
        Some(Err(e)) => return Some(Err(e)),
        None => real,
    };
    Some(Ok(ServiceObject {
        class: service.class.clone(),
        interfaces: service.interfaces.clone(),
        methods: service.methods.clone(),
        properties: Mutex::new(PhpArray::new()),
        lazy: Mutex::new(Some(Lazy::Initialized(real))),
    }
    .into_value()))
}

/// `ReflectionClass::initializeLazyObject()`: the real instance of a lazy
/// proxy, created now if it is not yet; any other value is itself.
pub fn initialize_lazy_object(value: &Value) -> Result<Value> {
    match downcast::<ServiceObject>(value).and_then(ServiceObject::instance) {
        Some(real) => real,
        None => Ok(value.clone()),
    }
}

/// Whether `value` is a lazy object, initialized or not.
pub fn is_lazy_object(value: &Value) -> bool {
    downcast::<ServiceObject>(value).is_some_and(ServiceObject::is_lazy_object)
}

/// `ReflectionClass::resetAsLazyProxy($value, $initializer)`
/// ([`ServiceObject::reset_as_lazy_proxy`]). Only a [`ServiceObject`] can
/// be made lazy: any other value is an `Error`.
pub fn reset_as_lazy_proxy(
    value: &Value,
    initializer: impl FnMut() -> Result<Value> + Send + 'static,
) -> Result<()> {
    match downcast::<ServiceObject>(value) {
        Some(service) => {
            service.reset_as_lazy_proxy(initializer);
            Ok(())
        }
        None => Err(Error::new(
            ErrorKind::Other("Error".to_owned()),
            format!(
                "An object of type {} cannot be made lazy",
                value.debug_type()
            ),
        )),
    }
}
