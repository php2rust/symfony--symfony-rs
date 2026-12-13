//! Port of Symfony\Component\HttpKernel\Attribute\Serialize.php: the
//! controller attribute that has the controller's result serialized into
//! the response.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Attribute/Serialize.php

use php_value::{PhpArray, PhpObject, Value};

/// `Symfony\Component\HttpKernel\Attribute\Serialize`.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\Attribute\\Serialize";

/// `#[Serialize($code, $headers, $context)]`.
#[derive(Debug, Clone, PartialEq)]
pub struct Serialize {
    /// The HTTP status code (200 "OK" by default).
    pub code: i64,
    /// Extra headers to set on the response.
    pub headers: PhpArray,
    /// The serialization context passed to the serializer.
    pub context: PhpArray,
}

impl Default for Serialize {
    fn default() -> Self {
        Self {
            code: 200,
            headers: PhpArray::new(),
            context: PhpArray::new(),
        }
    }
}

impl Serialize {
    /// The attribute object.
    pub fn value(self) -> Value {
        Value::new_object(SerializeObject(self))
    }
}

/// The attribute as a PHP object (its properties are read-only).
#[derive(Debug)]
pub struct SerializeObject(pub Serialize);

impl SerializeObject {
    /// The attribute in `value`, if it holds one.
    pub fn of(value: &Value) -> Option<&Serialize> {
        value
            .as_object()?
            .downcast_ref::<Self>()
            .map(|object| &object.0)
    }
}

impl PhpObject for SerializeObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("code", Value::Int(self.0.code));
        properties.insert("headers", Value::Array(self.0.headers.clone()));
        properties.insert("context", Value::Array(self.0.context.clone()));
        properties
    }
}
