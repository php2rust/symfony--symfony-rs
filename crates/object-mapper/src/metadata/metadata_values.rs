//! Metadata as PHP values: the arrays a PSR-6 pool keeps, and the pool as
//! the metadata factories use it.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};

use crate::exception::{Error, Result};
use crate::metadata::Mapping;

/// A cache pool as a metadata factory uses it: `getItem()`, `isHit()`,
/// `get()`, `set()` and `save()`.
pub trait MetadataPool: Send + Sync {
    /// The value stored under `key`, `None` on a miss.
    ///
    /// # Errors
    ///
    /// What the pool throws (an invalid key).
    fn fetch(&self, key: &str) -> Result<Option<Value>>;

    /// Stores `value` under `key`.
    ///
    /// # Errors
    ///
    /// What the pool throws (an invalid key).
    fn store(&self, key: &str, value: Value) -> Result<()>;
}

fn pool_error(error: &psr_cache::Throwable) -> Error {
    Thrown::new("Psr\\Cache\\InvalidArgumentException", error.to_string(), 0).into()
}

impl<P: CacheItemPoolInterface + 'static> MetadataPool for P {
    fn fetch(&self, key: &str) -> Result<Option<Value>> {
        let item = self.get_item(key.as_bytes()).map_err(|e| pool_error(&e))?;
        Ok(item.is_hit().then(|| item.get()))
    }

    fn store(&self, key: &str, value: Value) -> Result<()> {
        let mut item = self.get_item(key.as_bytes()).map_err(|e| pool_error(&e))?;
        item.set(value);
        self.save(&item);
        Ok(())
    }
}

pub(crate) fn list<T>(items: &[T], value: impl Fn(&T) -> Value) -> Value {
    Value::Array(PhpArray::list(items.iter().map(value)))
}

pub(crate) fn flag(values: &PhpArray, key: &str) -> Option<bool> {
    match values.get(&Key::from(key))? {
        Value::Bool(flag) => Some(*flag),
        _ => None,
    }
}

pub(crate) fn integer(values: &PhpArray, key: &str) -> Option<i64> {
    match values.get(&Key::from(key))? {
        Value::Int(number) => Some(*number),
        _ => None,
    }
}

/// A `?string`: `None` when the key is missing.
#[expect(
    clippy::option_option,
    reason = "a missing key and `null` are not the same"
)]
pub(crate) fn text(values: &PhpArray, key: &str) -> Option<Option<String>> {
    match values.get(&Key::from(key))? {
        Value::Null => Some(None),
        value => value
            .to_php_string()
            .map(|s| Some(s.to_string_lossy().into_owned())),
    }
}

pub(crate) fn text_value(text: Option<&str>) -> Value {
    text.map_or(Value::Null, Value::string)
}

/// The entries of the array `key`, the keys as text.
pub(crate) fn text_keys<'a>(values: &'a PhpArray, key: &str) -> Option<Vec<(String, &'a Value)>> {
    let entries = values.get(&Key::from(key))?.as_array()?;
    Some(
        entries
            .iter()
            .map(|(k, v)| (String::from_utf8_lossy(&k.bytes()).into_owned(), v))
            .collect(),
    )
}

pub(crate) fn mappings_of(values: &PhpArray, key: &str) -> Option<Vec<Mapping>> {
    values
        .get(&Key::from(key))?
        .as_array()?
        .values()
        .map(Mapping::from_value)
        .collect()
}
