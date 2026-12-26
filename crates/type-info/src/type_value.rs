//! A type as a PHP value.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::deep_clone::{DeepCloner, NotInstantiable};
use php_value::{Object, PhpArray, PhpObject, Value};

use crate::Type;

/// A [`Type`] as the PHP object a cache stores.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeValue(pub Type);

impl PhpObject for TypeValue {
    fn class(&self) -> &str {
        self.0.php_class()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn deep_clone(&self, _cloner: &mut DeepCloner) -> Result<Object, NotInstantiable> {
        Ok(Arc::new(self.clone()))
    }
}

impl TypeValue {
    /// The type as a PHP value.
    pub fn value(self) -> Value {
        Value::new_object(self)
    }

    /// The type in `value`, if it holds one.
    pub fn of(value: &Value) -> Option<&Type> {
        value
            .as_object()?
            .downcast_ref::<Self>()
            .map(|type_| &type_.0)
    }
}
