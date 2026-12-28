//! An object of a [`UserClass`]: its property values in a
//! [`PropertyStore`], its methods run through the class's bodies.
//!
//! An object can be lazy, as PHP 8.4's `ReflectionClass::newLazyGhost()`
//! and `newLazyProxy()` make it: the first access to its state (a
//! property read or write, a method call, a comparison) runs the
//! initializer. A ghost's initializer fills the object itself; a proxy's
//! gives the real instance that the proxy then forwards to.
//!
//! Upstream: none

use std::fmt;
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};

use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, PropertyInfo, PropertyStore, engine,
};
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};

use crate::user_class::{UserClass, run_body, undefined};

/// What initializes a lazy ghost: it receives the ghost.
pub type GhostInitializer = Box<dyn FnOnce(&Object) -> Result<(), Thrown> + Send>;

/// What initializes a lazy proxy: it receives the proxy and gives the real
/// instance.
pub type ProxyFactory = Box<dyn FnOnce(&Object) -> Result<Object, Thrown> + Send>;

enum Lazy {
    /// Not lazy, or initialized.
    None,
    Ghost(GhostInitializer),
    Proxy(ProxyFactory),
    /// The initializer runs: the object's state is reachable as is.
    Initializing,
}

/// An object of a declared class.
pub struct UserObject {
    pub(crate) class: Arc<UserClass>,
    store: PropertyStore,
    me: Weak<Self>,
    lazy: Mutex<Lazy>,
    /// A proxy's real instance, once initialized.
    real: OnceLock<Object>,
    /// What the last initializer threw.
    failure: Mutex<Option<Thrown>>,
    /// The names of the last arguments of the call that comes next
    /// ([`Self::name_arguments`]).
    argument_names: Mutex<Vec<String>>,
}

impl fmt::Debug for UserObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UserObject")
            .field("class", &self.class.info.name)
            .field("store", &self.store)
            .finish_non_exhaustive()
    }
}

impl UserObject {
    fn with_lazy(class: &Arc<UserClass>, lazy: Lazy) -> Object {
        let class = class.clone();
        Arc::new_cyclic(|me| Self {
            store: PropertyStore::new(&class.info),
            class,
            me: me.clone(),
            lazy: Mutex::new(lazy),
            real: OnceLock::new(),
            failure: Mutex::new(None),
            argument_names: Mutex::new(Vec::new()),
        })
    }

    /// An object of `class`, its constructor not run
    /// (`newInstanceWithoutConstructor()`).
    pub fn instantiate(class: &Arc<UserClass>) -> Object {
        Self::with_lazy(class, Lazy::None)
    }

    /// `newLazyGhost($initializer)`.
    ///
    /// As in PHP, an object without properties to initialize is not lazy:
    /// the initializer never runs.
    pub fn ghost(class: &Arc<UserClass>, initializer: GhostInitializer) -> Object {
        let info = &class.info;
        if !info
            .properties
            .iter()
            .chain(&info.parent_private_properties)
            .any(|p| !p.is_static() && !p.is_virtual())
        {
            return Self::instantiate(class);
        }
        Self::with_lazy(class, Lazy::Ghost(initializer))
    }

    /// `newLazyProxy($factory)`.
    pub fn proxy(class: &Arc<UserClass>, factory: ProxyFactory) -> Object {
        Self::with_lazy(class, Lazy::Proxy(factory))
    }

    /// `clone $this`: a new object of the class with the same property
    /// values.
    pub fn clone_object(&self) -> Object {
        let copy = Self::instantiate(&self.class);
        if let Some(store) = copy.property_store() {
            for (key, value) in self.store().to_array().iter() {
                store.set_bytes(&key.bytes(), value.clone());
            }
        }
        copy
    }

    /// The object as a handle.
    pub(crate) fn handle(&self) -> Object {
        self.me
            .upgrade()
            .map_or_else(|| Self::instantiate(&self.class), |me| me as Object)
    }

    /// The class.
    pub fn class(&self) -> &Arc<UserClass> {
        &self.class
    }

    /// `isUninitializedLazyObject()`.
    pub fn is_uninitialized_lazy(&self) -> bool {
        matches!(
            *self.lazy.lock().unwrap_or_else(PoisonError::into_inner),
            Lazy::Ghost(_) | Lazy::Proxy(_)
        )
    }

    /// `initializeLazyObject()`: runs the initializer once.
    ///
    /// # Errors
    ///
    /// What the initializer throws; the object stays uninitialized.
    pub fn initialize(&self) -> Result<(), Thrown> {
        let lazy = {
            let mut guard = self.lazy.lock().unwrap_or_else(PoisonError::into_inner);
            match *guard {
                Lazy::Ghost(_) | Lazy::Proxy(_) => {
                    std::mem::replace(&mut *guard, Lazy::Initializing)
                }
                Lazy::None | Lazy::Initializing => return Ok(()),
            }
        };
        let me = self.handle();
        let result = match lazy {
            Lazy::Ghost(initializer) => initializer(&me),
            Lazy::Proxy(factory) => factory(&me).map(|real| {
                self.real.set(real).ok();
            }),
            Lazy::None | Lazy::Initializing => Ok(()),
        };
        *self.lazy.lock().unwrap_or_else(PoisonError::into_inner) = Lazy::None;
        if let Err(thrown) = &result {
            *self.failure.lock().unwrap_or_else(PoisonError::into_inner) = Some(thrown.clone());
        }
        result
    }

    /// What the last initializer threw, when it threw.
    pub fn initialization_failure(&self) -> Option<Thrown> {
        self.failure
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The property values, the object initialized first (a proxy's are
    /// its real instance's).
    pub(crate) fn store(&self) -> &PropertyStore {
        // A failed initializer leaves the state as it is; the failure is
        // kept for `initialization_failure()`.
        self.initialize().ok();
        self.real
            .get()
            .and_then(|real| real.property_store())
            .unwrap_or(&self.store)
    }

    /// The property values as they are, the object not initialized
    /// (`ReflectionProperty::isInitialized()` on a lazy object).
    pub fn raw_store(&self) -> &PropertyStore {
        self.real
            .get()
            .and_then(|real| real.property_store())
            .unwrap_or(&self.store)
    }

    /// Gives the last arguments of the next method call names: a variadic
    /// parameter collects them under these keys.
    pub(crate) fn name_arguments(&self, names: Vec<String>) {
        *self
            .argument_names
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = names;
    }

    /// The property `name` as declared in the class or a parent (private
    /// ones of parents included).
    pub(crate) fn declared_property(&self, name: &str) -> Option<&PropertyInfo> {
        let info = &self.class.info;
        info.properties
            .iter()
            .chain(&info.parent_private_properties)
            .find(|p| p.name == name && !p.is_static())
    }

    pub(crate) fn run(&self, method: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if let Err(thrown) = self.initialize() {
            return Some(Err(thrown));
        }
        if let Some(real) = self.real.get() {
            return Some(engine::call(real, method, arguments));
        }
        let (declaring, body) = self.class.find_body(method)?;
        let info = self.class.info.get_method(method)?;
        let names = std::mem::take(
            &mut *self
                .argument_names
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        );
        Some(run_body(
            Some(self),
            &declaring,
            &body,
            info,
            arguments,
            &names,
        ))
    }
}

impl PhpObject for UserObject {
    fn class(&self) -> &str {
        &self.class.info.name
    }

    fn properties(&self) -> PhpArray {
        engine::public_properties(
            &self.class.info,
            &PropertyStore::from_array(crate::in_declared_order(self, &self.store().to_array())),
        )
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&self.class.info)
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(self.store())
    }

    /// The initializer runs on the first property access. PHP keeps an
    /// object whose initializer threw lazy, and runs the initializer again
    /// at the next access; the initializer is run once here, and each
    /// later access throws what it threw.
    fn initialize_lazy(&self) -> Result<(), Thrown> {
        self.initialize()?;
        self.initialization_failure().map_or(Ok(()), Err)
    }

    fn instance_of(&self, class: &str) -> bool {
        self.class.info.is_a(class)
    }

    fn methods(&self) -> Vec<String> {
        self.class
            .info
            .methods
            .iter()
            .filter(|m| m.is_public())
            .map(|m| m.name.clone())
            .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if self.class.info.get_method(name).is_none() {
            return Some(Err(undefined(&self.class.info.name, name)));
        }
        self.run(name, arguments)
    }

    fn hook(&self, name: &str, value: Option<Value>) -> Option<Result<Value, Thrown>> {
        let (declaring, body) = self.class.find_hook(name, value.is_some())?;
        if let Err(thrown) = self.initialize() {
            return Some(Err(thrown));
        }
        let mut method = MethodInfo::new(&format!(
            "${name}::{}",
            if value.is_some() { "set" } else { "get" }
        ));
        declaring.info.name.clone_into(&mut method.class);
        let arguments: Vec<Value> = value.into_iter().collect();
        if !arguments.is_empty() {
            method = method.parameter(
                php2rs_compatibility_tools::value::reflection::ParameterInfo::new("value"),
            );
        }
        Some(run_body(
            Some(self),
            &declaring,
            &body,
            &method,
            &arguments,
            &[],
        ))
    }

    fn traverse(&self) -> Option<Result<Vec<(Value, Value)>, Thrown>> {
        if !self.class.info.is_a("IteratorAggregate") {
            return None;
        }
        match self.run("getIterator", &[])? {
            Ok(Value::Object(iterator)) => iterator.traverse(),
            Ok(_) => Some(Ok(Vec::new())),
            Err(thrown) => Some(Err(thrown)),
        }
    }
}
