//! Port of Tests/Fixtures/CustomArrayObject.php: a hand written,
//! simplified `ArrayObject`.
//!
//! Upstream: symfony/form Tests/Fixtures/CustomArrayObject.php

use std::sync::{Mutex, PoisonError};

use php2rs_compatibility_tools::value::deep_clone::{DeepCloner, NotInstantiable};
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};

/// `CustomArrayObject`: `ArrayAccess`, `IteratorAggregate` and
/// `Countable` over a private array.
#[derive(Debug, Default)]
pub struct CustomArrayObject {
    array: Mutex<PhpArray>,
}

impl CustomArrayObject {
    pub const CLASS: &'static str = "Symfony\\Component\\Form\\Tests\\Fixtures\\CustomArrayObject";

    /// `new CustomArrayObject($array)`.
    pub fn new(array: PhpArray) -> Self {
        Self {
            array: Mutex::new(array),
        }
    }

    /// `new CustomArrayObject($array)` as a value.
    pub fn object(array: PhpArray) -> Value {
        Value::new_object(Self::new(array))
    }

    /// Makes the class known to `class_exists()`.
    pub fn register() {
        php2rs_rustfony_form::php::declare_class(Self::CLASS);
    }

    fn array(&self) -> std::sync::MutexGuard<'_, PhpArray> {
        self.array.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// An array key of an offset.
fn key(offset: &Value) -> Result<php2rs_compatibility_tools::value::Key, Thrown> {
    php2rs_compatibility_tools::value::Key::from_value(offset)
        .ok_or_else(|| Thrown::new("TypeError", "Illegal offset type", 0))
}

impl PhpObject for CustomArrayObject {
    fn class(&self) -> &str {
        Self::CLASS
    }

    /// The private `$array`.
    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            php2rs_compatibility_tools::value::Key::from("array"),
            Value::Array(self.array().clone()),
        );
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            "ArrayAccess",
            "IteratorAggregate",
            "Traversable",
            "Countable",
        ]
        .iter()
        .any(|interface| {
            class
                .trim_start_matches('\\')
                .eq_ignore_ascii_case(interface)
        })
    }

    fn deep_clone(&self, cloner: &mut DeepCloner) -> Result<Object, NotInstantiable> {
        let array = cloner.array(&self.array())?;
        Ok(php2rs_compatibility_tools::value::value::new_object(
            Self::new(array),
        ))
    }

    /// `array_key_exists($offset, $this->array)`.
    fn offset_exists(&self, offset: &Value) -> Option<Result<bool, Thrown>> {
        Some(key(offset).map(|key| self.array().contains_key(&key)))
    }

    fn offset_get(&self, offset: &Value) -> Option<Result<Value, Thrown>> {
        Some(key(offset).map(|key| self.array().get(&key).cloned().unwrap_or(Value::Null)))
    }

    fn offset_set(&self, offset: Option<&Value>, value: Value) -> Option<Result<(), Thrown>> {
        Some(match offset {
            None | Some(Value::Null) => self.array().push(value).map(drop).map_err(|_| {
                Thrown::new(
                    "Error",
                    "Cannot add element to the array as the next element is already occupied",
                    0,
                )
            }),
            Some(offset) => key(offset).map(|key| {
                self.array().insert(key, value);
            }),
        })
    }

    fn offset_unset(&self, offset: &Value) -> Option<Result<(), Thrown>> {
        Some(key(offset).map(|key| {
            self.array().remove(&key);
        }))
    }

    /// `getIterator()`: an `ArrayIterator` over the array.
    fn traverse(&self) -> Option<Result<Vec<(Value, Value)>, Thrown>> {
        Some(Ok(self
            .array()
            .iter()
            .map(|(key, value)| (key.to_value(), value.clone()))
            .collect()))
    }

    fn php_count(&self) -> Option<Result<i64, Thrown>> {
        Some(Ok(i64::try_from(self.array().len()).unwrap_or(i64::MAX)))
    }
}
