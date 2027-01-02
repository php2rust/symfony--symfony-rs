//! A type as a PHP value.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::deep_clone::{DeepCloner, NotInstantiable};
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, PhpString, Thrown, Value};

use crate::ty::by_name;
use crate::{Type, TypeIdentifier};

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

    fn instance_of(&self, class: &str) -> bool {
        self.0.php_instance_of(class)
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(self.0.to_string().into())
    }

    fn methods(&self) -> Vec<String> {
        let methods = self.0.php_methods().into_iter();
        methods.map(str::to_owned).collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.0.php_call(name, arguments)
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

    /// `$class::$method(...$arguments)` of `Type` or `TypeIdentifier`;
    /// `None` when the class has not the method.
    pub fn call_static(
        class: &str,
        method: &str,
        arguments: &[Value],
    ) -> Option<Result<Value, Thrown>> {
        if class.trim_start_matches('\\') == TypeIdentifier::CLASS {
            return by_name::call_identifier(method).map(Ok);
        }
        by_name::call_static(method, arguments)
    }

    /// `new $class(...$arguments)` of `BuiltinType`, `ObjectType` or
    /// `CollectionType`; `None` for another class.
    pub fn construct(class: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        by_name::construct(class, arguments)
    }

    /// The type in `value`, if it holds one.
    pub fn of(value: &Value) -> Option<&Type> {
        value
            .as_object()?
            .downcast_ref::<Self>()
            .map(|type_| &type_.0)
    }
}
