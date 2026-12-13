//! A manager registry service as a PHP object: the `doctrine` service
//! that the services of other packages (Foundry, UX, ...) get.
//!
//! The registry is the [`ManagerRegistry`] trait object; the methods that
//! PHP code calls are `getManagerForClass()` and those the owner of the
//! registry adds (`reset()`, ...).
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php_value::{PhpArray, PhpObject, Thrown, Value};
use php2rust_doctrine_persistence::ManagerRegistry;

use crate::form::values::ObjectManagerObject;

/// A method that PHP code calls on the registry.
pub type Method = Arc<dyn Fn(&[Value]) -> Result<Value, Thrown> + Send + Sync>;

/// A manager registry service.
pub struct ManagerRegistryObject {
    class: String,
    interfaces: &'static [&'static str],
    registry: Arc<dyn ManagerRegistry>,
    methods: Vec<(&'static str, Method)>,
}

impl fmt::Debug for ManagerRegistryObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ManagerRegistryObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl ManagerRegistryObject {
    /// The service of `registry`, an instance of `class` and of
    /// `interfaces`, with the extra `methods`.
    #[must_use]
    pub fn value(
        class: impl Into<String>,
        interfaces: &'static [&'static str],
        registry: Arc<dyn ManagerRegistry>,
        methods: Vec<(&'static str, Method)>,
    ) -> Value {
        Value::new_object(Self {
            class: class.into(),
            interfaces,
            registry,
            methods,
        })
    }

    /// The registry a service is.
    #[must_use]
    pub fn of(value: &Value) -> Option<Arc<dyn ManagerRegistry>> {
        value
            .as_object()?
            .downcast_ref::<Self>()
            .map(|object| Arc::clone(&object.registry))
    }
}

impl PhpObject for ManagerRegistryObject {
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
        std::iter::once("getManagerForClass")
            .chain(self.methods.iter().map(|(name, _)| *name))
            .map(str::to_owned)
            .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("getManagerForClass") {
            let class = arguments
                .first()
                .and_then(Value::to_php_string)
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            return Some(
                self.registry
                    .get_manager_for_class(&class)
                    .map(|manager| manager.map_or(Value::Null, |m| ObjectManagerObject::value(&m))),
            );
        }
        self.methods
            .iter()
            .find(|(method, _)| method.eq_ignore_ascii_case(name))
            .map(|(_, method)| method(arguments))
    }
}
