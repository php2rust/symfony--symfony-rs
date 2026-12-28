//! A loader as a PHP object value, as a container holds it (the
//! `translation.loader.*` services that the `FrameworkBundle` translator gets
//! from its container).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Value};

use super::LoaderInterface;

/// The class `instanceof` answers for.
const LOADER_INTERFACE: &str = "Symfony\\Component\\Translation\\Loader\\LoaderInterface";

/// A [`LoaderInterface`] held as a PHP object.
pub struct LoaderObject {
    class: String,
    loader: Arc<dyn LoaderInterface>,
}

impl std::fmt::Debug for LoaderObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoaderObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl LoaderObject {
    /// The loader as a value of class `class`.
    pub fn value(class: &str, loader: Arc<dyn LoaderInterface>) -> Value {
        Value::Object(Arc::new(Self {
            class: class.to_owned(),
            loader,
        }))
    }

    /// The loader a value holds.
    pub fn of(value: &Value) -> Option<Arc<dyn LoaderInterface>> {
        let Value::Object(object) = value else {
            return None;
        };
        let any: Arc<dyn std::any::Any + Send + Sync> = Object::clone(object);
        any.downcast::<Self>().ok().map(|o| Arc::clone(&o.loader))
    }
}

impl PhpObject for LoaderObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(&self.class) || class.eq_ignore_ascii_case(LOADER_INTERFACE)
    }
}
