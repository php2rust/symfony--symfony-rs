//! [`ServiceObject`]: a security service as a PHP object of its class,
//! which holds the Rust object its constructor made.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{PhpArray, Value};

/// A method of a service object: its name and what it does.
pub type Method<T> = (&'static str, fn(&T, &[Value]) -> Result<Value, Thrown>);

/// A security service: the Rust object, as a PHP object of its class.
pub struct ServiceObject<T: ?Sized + Send + Sync + 'static> {
    class: String,
    interfaces: &'static [&'static str],
    inner: Arc<T>,
    methods: &'static [Method<T>],
}

impl<T: ?Sized + Send + Sync + 'static> fmt::Debug for ServiceObject<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServiceObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl<T: ?Sized + Send + Sync + 'static> ServiceObject<T> {
    /// The service of class `class` (which implements `interfaces`) over
    /// `inner`, as a value.
    pub fn value(
        class: impl Into<String>,
        interfaces: &'static [&'static str],
        inner: Arc<T>,
    ) -> Value {
        Self::with_methods(class, interfaces, inner, &[])
    }

    /// The service, which PHP code can also call `methods` of.
    pub fn with_methods(
        class: impl Into<String>,
        interfaces: &'static [&'static str],
        inner: Arc<T>,
        methods: &'static [Method<T>],
    ) -> Value {
        Value::Object(Arc::new(Self {
            class: class.into(),
            interfaces,
            inner,
            methods,
        }))
    }

    /// The Rust object a value of this kind holds.
    #[must_use]
    pub fn of(value: &Value) -> Option<Arc<T>> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(Arc::clone(&object.inner))
    }
}

impl<T: ?Sized + Send + Sync + 'static> PhpObject for ServiceObject<T> {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(&self.class)
            || self
                .interfaces
                .iter()
                .any(|interface| interface.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        self.methods
            .iter()
            .map(|(name, _)| (*name).to_owned())
            .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let (_, method) = self
            .methods
            .iter()
            .find(|(method, _)| method.eq_ignore_ascii_case(name))?;
        Some(method(&self.inner, arguments))
    }
}
