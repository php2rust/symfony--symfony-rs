//! Port of Symfony\Component\HttpKernel\Attribute\Serialize.php: the
//! controller attribute that has the controller's result serialized into
//! the response.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Attribute/Serialize.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};

/// `Symfony\Component\HttpKernel\Attribute\Serialize`.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\Attribute\\Serialize";

/// `#[Serialize($code, $headers, $context, $map, $stream)]`.
#[derive(Debug, Clone, PartialEq)]
pub struct Serialize {
    /// The HTTP status code (200 "OK" by default).
    pub code: i64,
    /// Extra headers to set on the response.
    pub headers: PhpArray,
    /// The serialization context passed to the serializer, or the options
    /// passed to the stream writer when streaming.
    pub context: PhpArray,
    /// The class that the object mapper maps the returned value to before
    /// serialization, item by item for iterables.
    pub map: Option<String>,
    /// Whether to stream the returned value as JSON with the stream writer
    /// instead of serializing it.
    pub stream: bool,
}

impl Default for Serialize {
    fn default() -> Self {
        Self {
            code: 200,
            headers: PhpArray::new(),
            context: PhpArray::new(),
            map: None,
            stream: false,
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
        properties.insert(
            "map",
            self.0.map.as_deref().map_or(Value::Null, Value::from),
        );
        properties.insert("stream", Value::Bool(self.0.stream));
        properties
    }
}
