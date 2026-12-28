//! Port of Tests/Fixtures/Map.php.
//!
//! Upstream: symfony/form Tests/Fixtures/Map.php

use std::sync::Mutex;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value};

/// `Map`: an `ArrayAccess` object.
#[derive(Debug, Default)]
pub struct Map {
    data: Mutex<PhpArray>,
}

impl Map {
    /// `new Map()` as a PHP value.
    pub fn object() -> Value {
        Value::new_object(Self::default())
    }
}

impl PhpObject for Map {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Form\\Tests\\Fixtures\\Map"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class
            .trim_start_matches('\\')
            .eq_ignore_ascii_case("ArrayAccess")
    }

    fn offset_exists(&self, offset: &Value) -> Option<Result<bool, Thrown>> {
        let data = self.data.lock().ok()?;
        Some(Ok(Key::from_value(offset)
            .and_then(|key| data.get(&key))
            .is_some_and(|value| !matches!(value, Value::Null))))
    }

    fn offset_get(&self, offset: &Value) -> Option<Result<Value, Thrown>> {
        let data = self.data.lock().ok()?;
        Some(Ok(Key::from_value(offset)
            .and_then(|key| data.get(&key).cloned())
            .unwrap_or(Value::Null)))
    }

    fn offset_set(&self, offset: Option<&Value>, value: Value) -> Option<Result<(), Thrown>> {
        let mut data = self.data.lock().ok()?;
        match offset.and_then(Key::from_value) {
            Some(key) => {
                data.insert(key, value);
            }
            None => {
                let _ = data.push(value);
            }
        }
        Some(Ok(()))
    }

    fn offset_unset(&self, offset: &Value) -> Option<Result<(), Thrown>> {
        let mut data = self.data.lock().ok()?;
        if let Some(key) = Key::from_value(offset) {
            data.remove(&key);
        }
        Some(Ok(()))
    }
}
