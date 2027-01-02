//! Data transformers as PHP objects, and those of an application's own
//! classes.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};

use super::failure::FAILED;
use super::{Arguments, Called, is_one_of};
use crate::data_transformer_interface::{DataTransformerInterface, DataTransformerRef};
use crate::exception::{Class, Error, InvalidMessage};

/// `DataTransformerInterface::class`.
pub const INTERFACE: &str = "Symfony\\Component\\Form\\DataTransformerInterface";

/// A data transformer of this port as a PHP object.
#[derive(Clone)]
pub struct TransformerObject {
    class: &'static str,
    transformer: DataTransformerRef,
}

impl fmt::Debug for TransformerObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TransformerObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl PhpObject for TransformerObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(class, &[INTERFACE])
    }

    fn methods(&self) -> Vec<String> {
        ["transform", "reverseTransform"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Called {
        let value = Arguments(arguments).get(0);
        let transformed = match name.to_ascii_lowercase().as_str() {
            "transform" => self.transformer.transform(&value),
            "reversetransform" => self.transformer.reverse_transform(&value),
            _ => return None,
        };
        Some(transformed.map_err(|error| error.to_thrown()))
    }
}

/// `transformer`, of the class `class`, as a PHP value. One of an
/// application is the object that the application made.
pub fn transformer_value(class: &'static str, transformer: &DataTransformerRef) -> Value {
    transformer.own_object().map_or_else(
        || {
            Value::new_object(TransformerObject {
                class,
                transformer: Arc::clone(transformer),
            })
        },
        Value::Object,
    )
}

/// The data transformer that a PHP value holds, or the object of an
/// application's own class.
pub fn transformer_of(value: &Value) -> Option<DataTransformerRef> {
    let object = value.as_object()?;
    if let Some(object) = object.downcast_ref::<TransformerObject>() {
        return Some(Arc::clone(&object.transformer));
    }
    object
        .instance_of(INTERFACE)
        .then(|| Arc::new(OwnTransformer(object.clone())) as DataTransformerRef)
}

/// A data transformer of an application's own class.
struct OwnTransformer(Object);

impl OwnTransformer {
    fn call(&self, method: &str, value: &Value) -> Result<Value, Error> {
        let called = self
            .0
            .call_method(method, std::slice::from_ref(value))
            .unwrap_or_else(|| {
                let message = format!("Call to undefined method {}::{method}()", self.0.class());
                Err(Thrown::new("Error", message, 0))
            });
        called.map_err(failure)
    }
}

impl DataTransformerInterface for OwnTransformer {
    fn transform(&self, value: &Value) -> Result<Value, Error> {
        self.call("transform", value)
    }

    fn reverse_transform(&self, value: &Value) -> Result<Value, Error> {
        self.call("reverseTransform", value)
    }

    fn own_object(&self) -> Option<Object> {
        Some(self.0.clone())
    }
}

/// What a transformer threw. The form makes a validation error from a
/// `TransformationFailedException`, with its message for the user.
pub(crate) fn failure(thrown: Thrown) -> Error {
    let object = thrown.object.clone();
    let is_failure = is_one_of(&thrown.class, &[FAILED])
        || object
            .as_ref()
            .is_some_and(|object| object.instance_of(FAILED));
    if !is_failure {
        return Error::from(thrown);
    }
    let read = |method: &str| {
        let value = object.as_ref()?.call_method(method, &[])?;
        value.ok().filter(|value| !value.is_null())
    };
    let message = read("getInvalidMessage").and_then(|message| message.to_php_string());
    let parameters = read("getInvalidMessageParameters");
    let invalid = InvalidMessage {
        message: message.map(|message| message.to_string_lossy().into_owned()),
        parameters: parameters
            .as_ref()
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default(),
    };
    let mut error = Error::new(
        Class::TransformationFailed(Box::new(invalid)),
        thrown.message.to_string_lossy(),
    );
    error.code = thrown.code;
    match thrown.previous {
        Some(previous) => error.with_previous(Error::from(*previous)),
        None => error,
    }
}
