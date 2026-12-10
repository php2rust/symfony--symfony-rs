//! Port of Tests/Fixtures/Map.php.
//!
//! Upstream: symfony/form Tests/Fixtures/Map.php

use std::sync::Mutex;

use php_value::{Key, PhpArray, PhpObject, Thrown, Value};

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

    fn methods(&self) -> Vec<String> {
        ["offsetExists", "offsetGet", "offsetSet", "offsetUnset"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let key = arguments.first().and_then(Key::from_value);
        let mut data = self.data.lock().ok()?;
        let result = match name.to_ascii_lowercase().as_str() {
            "offsetexists" => Value::Bool(
                key.and_then(|key| data.get(&key))
                    .is_some_and(|value| !matches!(value, Value::Null)),
            ),
            "offsetget" => key
                .and_then(|key| data.get(&key).cloned())
                .unwrap_or(Value::Null),
            "offsetset" => {
                let value = arguments.get(1).cloned().unwrap_or(Value::Null);
                match key {
                    Some(key) => {
                        data.insert(key, value);
                    }
                    None => {
                        let _ = data.push(value);
                    }
                }
                Value::Null
            }
            "offsetunset" => {
                if let Some(key) = key {
                    data.remove(&key);
                }
                Value::Null
            }
            _ => return None,
        };
        Some(Ok(result))
    }
}
