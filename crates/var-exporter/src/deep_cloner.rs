//! Port of Symfony\Component\VarExporter\DeepCloner.php: deep copies of
//! PHP values through [`crate::deep_clone`]'s payload, which a
//! `DeepCloner` keeps and gives as a pure array (`toArray()`,
//! `__serialize()`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-exporter DeepCloner.php

use std::sync::{PoisonError, RwLock};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Value};

use crate::deep_clone::{self, Options};
use crate::exception::Exception;

/// `final class DeepCloner`: a value's payload, which each
/// [`DeepCloner::clone_value`] builds again.
#[derive(Debug)]
pub struct DeepCloner {
    payload: RwLock<PhpArray>,
}

fn options(allowed_classes: Option<&[&str]>, allow_named_closure: bool) -> Options {
    Options {
        allow_named_closures: allow_named_closure,
        ..Options::allowing(allowed_classes)
    }
}

impl DeepCloner {
    pub const CLASS: &'static str = "Symfony\\Component\\VarExporter\\DeepCloner";

    /// `new DeepCloner($value, $allowedClasses, $allowNamedClosure)`.
    ///
    /// # Errors
    ///
    /// `NotInstantiableTypeException` for a value that cannot be copied,
    /// `\ValueError` for a class that is not allowed.
    pub fn new(
        value: &Value,
        allowed_classes: Option<&[&str]>,
        allow_named_closure: bool,
    ) -> Result<Self, Exception> {
        let payload = deep_clone::to_array_with_options(
            value,
            &options(allowed_classes, allow_named_closure),
        )?;
        Ok(Self::from_array(payload))
    }

    /// `DeepCloner::deepClone($value, $allowedClasses, $allowNamedClosure)`.
    ///
    /// # Errors
    ///
    /// As [`DeepCloner::new`] and [`DeepCloner::clone_value`].
    pub fn deep_clone(
        value: &Value,
        allowed_classes: Option<&[&str]>,
        allow_named_closure: bool,
    ) -> Result<Value, Exception> {
        Self::new(value, allowed_classes, allow_named_closure)?
            .clone_value(allowed_classes, allow_named_closure)
    }

    /// `isStaticValue()`: the value holds no object.
    pub fn is_static_value(&self) -> bool {
        self.payload().get(&Key::from("value")).is_some()
    }

    /// `clone($allowedClasses, $allowNamedClosure)`: a new copy.
    ///
    /// # Errors
    ///
    /// `ClassNotFoundException`, `NotInstantiableTypeException`, or the
    /// `\ValueError` of a malformed payload or a class that is not allowed.
    pub fn clone_value(
        &self,
        allowed_classes: Option<&[&str]>,
        allow_named_closure: bool,
    ) -> Result<Value, Exception> {
        let payload = self.payload();
        if let Some(value) = payload.get(&Key::from("value")) {
            return Ok(value.clone());
        }
        Ok(deep_clone::from_array_with_options(
            &payload,
            &options(allowed_classes, allow_named_closure),
            &|_, _| None,
        )?)
    }

    /// `cloneAs($class, $allowedClasses, $allowNamedClosure)`: a copy whose
    /// root object is of `class`.
    ///
    /// # Errors
    ///
    /// `LogicException` when the value is not an object; else as
    /// [`DeepCloner::clone_value`].
    pub fn clone_as(
        &self,
        class: &str,
        allowed_classes: Option<&[&str]>,
        allow_named_closure: bool,
    ) -> Result<Value, Exception> {
        let mut payload = self.payload();
        let root_id = match payload.get(&Key::from("prepared")) {
            Some(Value::Int(id)) if *id >= 0 && payload.get(&Key::from("value")).is_none() => *id,
            _ => {
                return Err(Exception::Logic(
                    "DeepCloner::cloneAs() requires the value to be an object.".to_owned(),
                ));
            }
        };

        // Add the new class to the dedup'd list and remember its index
        let mut classes: Vec<Value> = match payload.get(&Key::from("classes")) {
            Some(Value::Array(classes)) => classes.values().cloned().collect(),
            Some(Value::String(class)) if !class.as_bytes().is_empty() => {
                vec![Value::String(class.clone())]
            }
            _ => Vec::new(),
        };
        let new_class_index = i64::try_from(classes.len()).unwrap_or(i64::MAX);
        classes.push(Value::from(class));
        payload.insert("classes", Value::Array(PhpArray::list(classes)));

        // Expand objectMeta to its array form so we can address the root entry
        let mut meta = match payload.get(&Key::from("objectMeta")) {
            Some(Value::Int(count)) => PhpArray::list((0..*count.max(&0)).map(|_| Value::Int(0))),
            Some(Value::Array(meta)) => meta.clone(),
            _ => PhpArray::new(),
        };
        let entry = match meta.get(&Key::Int(root_id)) {
            Some(Value::Array(entry)) => Value::Array(PhpArray::list([
                Value::Int(new_class_index),
                entry.get(&Key::Int(1)).cloned().unwrap_or_default(),
            ])),
            _ => Value::Int(new_class_index),
        };
        meta.insert(root_id, entry);
        payload.insert("objectMeta", Value::Array(meta));

        Ok(deep_clone::from_array_with_options(
            &payload,
            &options(allowed_classes, allow_named_closure),
            &|_, _| None,
        )?)
    }

    /// `toArray()`: the payload, a pure array.
    pub fn to_array(&self) -> PhpArray {
        self.payload()
    }

    /// `DeepCloner::fromArray($data)`: checked when it is cloned.
    pub const fn from_array(data: PhpArray) -> Self {
        Self {
            payload: RwLock::new(data),
        }
    }

    /// `__unserialize($data)`.
    pub fn unserialize(&self, data: PhpArray) {
        *self.payload.write().unwrap_or_else(PoisonError::into_inner) = data;
    }

    fn payload(&self) -> PhpArray {
        self.payload
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl PhpObject for DeepCloner {
    fn class(&self) -> &str {
        Self::CLASS
    }

    /// Its only property is private.
    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            format!("\0{}\0payload", Self::CLASS).as_str(),
            Value::Array(self.payload()),
        );
        properties
    }

    /// `__serialize()`: the payload.
    fn magic_serialize(&self) -> Option<PhpArray> {
        Some(self.payload())
    }
}
