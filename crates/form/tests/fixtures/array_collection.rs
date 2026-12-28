//! `Doctrine\Common\Collections\ArrayCollection` as a PHP object, over the
//! doctrine/collections port, for the form tests that use one.
//!
//! Upstream: none

use std::sync::{Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value};
use php2rust_doctrine_collections::ArrayCollection;

/// `Doctrine\Common\Collections\ArrayCollection`.
const CLASS: &str = "Doctrine\\Common\\Collections\\ArrayCollection";

/// The class and the interfaces it implements.
const INSTANCE_OF: [&str; 7] = [
    CLASS,
    "Doctrine\\Common\\Collections\\Collection",
    "Doctrine\\Common\\Collections\\ReadableCollection",
    "Doctrine\\Common\\Collections\\Selectable",
    "ArrayAccess",
    "Countable",
    "Traversable",
];

/// A `new ArrayCollection($elements)` object.
#[derive(Debug)]
pub struct ArrayCollectionObject {
    inner: Mutex<ArrayCollection>,
}

impl ArrayCollectionObject {
    /// `new ArrayCollection($elements)`.
    pub fn object(elements: PhpArray) -> Value {
        Value::new_object(Self {
            inner: Mutex::new(ArrayCollection::new(elements)),
        })
    }

    fn collection(&self) -> MutexGuard<'_, ArrayCollection> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The array key of an offset.
fn key(offset: &Value) -> Result<Key, Thrown> {
    Key::from_value(offset).ok_or_else(|| Thrown::new("TypeError", "Illegal offset type", 0))
}

impl PhpObject for ArrayCollectionObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        INSTANCE_OF
            .iter()
            .any(|known| known.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        vec!["toArray".to_owned()]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("toArray")
            .then(|| Ok(Value::Array(self.collection().to_array())))
    }

    fn offset_exists(&self, offset: &Value) -> Option<Result<bool, Thrown>> {
        Some(key(offset).map(|key| self.collection().offset_exists(&key)))
    }

    fn offset_get(&self, offset: &Value) -> Option<Result<Value, Thrown>> {
        Some(key(offset).map(|key| self.collection().offset_get(&key)))
    }

    fn offset_set(&self, offset: Option<&Value>, value: Value) -> Option<Result<(), Thrown>> {
        Some(
            offset
                .map(key)
                .transpose()
                .and_then(|key| self.collection().offset_set(key, value)),
        )
    }

    fn offset_unset(&self, offset: &Value) -> Option<Result<(), Thrown>> {
        Some(key(offset).map(|key| self.collection().offset_unset(&key)))
    }

    fn php_count(&self) -> Option<Result<i64, Thrown>> {
        Some(Ok(
            i64::try_from(self.collection().count()).unwrap_or(i64::MAX)
        ))
    }

    fn traverse(&self) -> Option<Result<Vec<(Value, Value)>, Thrown>> {
        Some(Ok(self
            .collection()
            .to_array()
            .iter()
            .map(|(key, value)| (key.to_value(), value.clone()))
            .collect()))
    }
}
