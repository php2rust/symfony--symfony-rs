//! [`Service`]: a Rust value as a container's service.
//!
//! Upstream: none

use std::fmt;

use php2rs_compatibility_tools::value::deep_clone::{DeepCloner, NotInstantiable};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value};

use crate::class_metadata::{ClassMetadata, ClassRegistry};
use crate::exception::{Error, ErrorKind, Result};

/// A method call on a [`Service`]: `None` when it has no such method.
type Call<T> = fn(&T, &str, &[Value]) -> Option<std::result::Result<Value, Thrown>>;

/// An object of a class whose state and methods are those of a Rust
/// value: what the constructor of a service class gives in a container.
pub struct Service<T> {
    class: String,
    interfaces: &'static [&'static str],
    methods: &'static [&'static str],
    call: Option<Call<T>>,
    clone: Option<fn(&T) -> T>,
    value: T,
}

impl<T: Send + Sync + 'static> Service<T> {
    /// An object of class `class` that holds `value`.
    pub fn new(class: impl Into<String>, value: T) -> Self {
        Self {
            class: class.into(),
            interfaces: &[],
            methods: &[],
            call: None,
            clone: None,
            value,
        }
    }

    /// The parents and the interfaces of the class.
    #[must_use]
    pub const fn implementing(mut self, interfaces: &'static [&'static str]) -> Self {
        self.interfaces = interfaces;
        self
    }

    /// The methods PHP code (a factory, a listener, the services
    /// resetter) can call by name.
    #[must_use]
    pub const fn with_methods(mut self, methods: &'static [&'static str], call: Call<T>) -> Self {
        self.methods = methods;
        self.call = Some(call);
        self
    }

    /// `clone $service`: the state of the copy. Without it, the object
    /// cannot be cloned.
    #[must_use]
    pub const fn with_clone(mut self, clone: fn(&T) -> T) -> Self {
        self.clone = Some(clone);
        self
    }

    /// The object as a value.
    pub fn into_value(self) -> Value {
        Value::new_object(self)
    }

    /// The Rust value of an object made with [`Self::new`].
    pub fn of(value: &Value) -> Option<&T> {
        value
            .as_object()?
            .downcast_ref::<Self>()
            .map(|service| &service.value)
    }
}

impl<T> fmt::Debug for Service<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Service").field(&self.class).finish()
    }
}

impl<T: Send + Sync + 'static> PhpObject for Service<T> {
    fn deep_clone(
        &self,
        _: &mut DeepCloner,
    ) -> std::result::Result<php2rs_compatibility_tools::value::value::Object, NotInstantiable>
    {
        let Some(clone) = self.clone else {
            return Err(NotInstantiable::of_type(&self.class));
        };
        Ok(php2rs_compatibility_tools::value::value::new_object(Self {
            class: self.class.clone(),
            interfaces: self.interfaces,
            methods: self.methods,
            call: self.call,
            clone: self.clone,
            value: clone(&self.value),
        }))
    }

    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        self.interfaces
            .iter()
            .any(|interface| interface.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        self.methods.iter().map(ToString::to_string).collect()
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        let name = self
            .methods
            .iter()
            .find(|method| method.eq_ignore_ascii_case(name))?;
        self.call
            .and_then(|call| call(&self.value, name, arguments))
    }
}

/// The argument at `position`, or named `name`; `null` when not given.
pub fn argument(arguments: &PhpArray, position: i64, name: &str) -> Value {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
        .unwrap_or_default()
}

/// [`argument`] as a string, `None` when it is `null`.
pub fn string_argument(arguments: &PhpArray, position: i64, name: &str) -> Option<String> {
    match argument(arguments, position, name) {
        Value::Null => None,
        value => value
            .to_php_string()
            .map(|text| text.to_string_lossy().into_owned()),
    }
}

/// PHP's `TypeError` of a constructor argument of another type.
pub fn type_error(class: &str, position: i64, name: &str, ty: &str, given: &Value) -> Error {
    Error::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{class}::__construct(): Argument #{} (${name}) must be of type {ty}, {} given",
            position + 1,
            given.debug_type()
        ),
    )
}

/// The constructor argument at `position`, or named `name`, read by `of`.
///
/// # Errors
///
/// PHP's `TypeError` when `of` gives none.
pub fn typed_argument<T>(
    arguments: &PhpArray,
    class: &str,
    (position, name): (i64, &str),
    ty: &str,
    of: impl FnOnce(&Value) -> Option<T>,
) -> Result<T> {
    let value = argument(arguments, position, name);
    of(&value).ok_or_else(|| type_error(class, position, name, ty, &value))
}

/// Declares the interfaces that `registry` does not know.
pub fn add_interfaces(registry: &mut ClassRegistry, interfaces: &[&str]) {
    for interface in interfaces {
        if registry.class(interface).is_none() {
            registry.add_class(ClassMetadata::interface(interface));
        }
    }
}

/// Gives the class `class` the constructor `constructor` in `registry`,
/// keeping what the registry knows of the class.
pub fn add_class(
    registry: &mut ClassRegistry,
    class: &str,
    interfaces: &[&str],
    constructor: impl Fn(&PhpArray) -> Result<Value> + Send + Sync + 'static,
) {
    add_interfaces(registry, interfaces);
    let metadata = registry
        .class(class)
        .map_or_else(
            || ClassMetadata::class(class).with_interfaces(interfaces),
            |known| (*known).clone(),
        )
        .with_constructor(constructor);
    registry.add_class(metadata);
}
