//! Port of `DataCollector\ObjectParameter`: an object bound as a query
//! parameter, as the profiler shows it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge DataCollector/ObjectParameter.php

use std::fmt;

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};

/// `ObjectParameter::class`.
pub const CLASS: &str = "Symfony\\Bridge\\Doctrine\\DataCollector\\ObjectParameter";

/// `ObjectParameter`.
pub struct ObjectParameter {
    object: Object,
    error: Option<Object>,
    stringable: bool,
    class: String,
}

impl fmt::Debug for ObjectParameter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ObjectParameter")
            .field("class", &self.class)
            .field("stringable", &self.stringable)
            .field(
                "error",
                &self.error.as_ref().map(|error| error.class().to_owned()),
            )
            .finish_non_exhaustive()
    }
}

impl ObjectParameter {
    /// `new ObjectParameter($object, $error)`: `error` is a `\Throwable`
    /// object.
    #[must_use]
    pub fn new(object: Object, error: Option<Object>) -> Self {
        let stringable = object.is_stringable();
        let class = object.class().to_owned();
        Self {
            object,
            error,
            stringable,
            class,
        }
    }

    /// `getObject()`.
    #[must_use]
    pub fn get_object(&self) -> &Object {
        &self.object
    }

    /// `getError()`.
    #[must_use]
    pub fn get_error(&self) -> Option<&Object> {
        self.error.as_ref()
    }

    /// `isStringable()`.
    #[must_use]
    pub fn is_stringable(&self) -> bool {
        self.stringable
    }

    /// `getClass()`.
    #[must_use]
    pub fn get_class(&self) -> &str {
        &self.class
    }
}

impl PhpObject for ObjectParameter {
    fn class(&self) -> &str {
        CLASS
    }

    /// The private properties, as `(array)` gives them.
    fn properties(&self) -> PhpArray {
        let private = |name: &str| format!("\0{CLASS}\0{name}");
        let mut properties = PhpArray::new();
        properties.insert(
            private("object").as_str(),
            Value::Object(self.object.clone()),
        );
        properties.insert(
            private("error").as_str(),
            self.error.clone().map_or(Value::Null, Value::Object),
        );
        properties.insert(private("stringable").as_str(), Value::Bool(self.stringable));
        properties.insert(
            private("class").as_str(),
            Value::string(self.class.as_str()),
        );
        properties
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getobject" => Value::Object(self.object.clone()),
            "geterror" => self.error.clone().map_or(Value::Null, Value::Object),
            "isstringable" => Value::Bool(self.stringable),
            "getclass" => Value::string(self.class.as_str()),
            _ => return None,
        }))
    }
}
