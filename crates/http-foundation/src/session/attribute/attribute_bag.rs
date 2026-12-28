//! Port of Symfony\Component\HttpFoundation\Session\Attribute\AttributeBag.php:
//! the session's attributes, stored under `_sf2_attributes`.
//!
//! Before `initialize()` the bag has an array of its own; after it, the
//! reference it was given. Names are PHP array keys: `'12'` is the key
//! `12`.
//!
//! `deepclone_to_array()` and `deepclone_from_array()` are php-value's
//! `deep_clone()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation Session/Attribute/AttributeBag.php

use std::any::Any;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::deep_clone::{deep_clone, is_static};
use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_deprecation_contracts::trigger_deprecation;

use super::attribute_bag_interface::AttributeBagInterface;
use crate::exception::{Class, Error, Result};
use crate::parameter_bag::key_string;
use crate::php::Reference;
use crate::session::bag_array;
use crate::session::session_bag_interface::SessionBagInterface;

/// `AttributeBag::class`.
pub const CLASS: &str = "Symfony\\Component\\HttpFoundation\\Session\\Attribute\\AttributeBag";

#[derive(Debug)]
struct State {
    name: String,
    attributes: Reference,
    /// `$this->isolatedValues`: the copies given out, or the values passed
    /// to `set()`.
    isolated_values: PhpArray,
    /// `$this->payloads`: the state of each value when it was read or set;
    /// null for a value without objects.
    payloads: PhpArray,
}

/// `new AttributeBag($storageKey, $isolate, $debug)`.
#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the constructor's two options"
)]
pub struct AttributeBag {
    storage_key: String,
    isolate: bool,
    debug: bool,
    state: Mutex<State>,
}

impl Default for AttributeBag {
    fn default() -> Self {
        Self::new("_sf2_attributes")
    }
}

/// `deepClone($value)`: fails for a value that cannot be copied.
fn copy(value: &Value) -> Result<Value> {
    deep_clone(value).map_err(|e| Error::new(Class::NotInstantiable, e.0))
}

/// `getPayload($value)`: the state of a value that holds objects; null for
/// another value, and for one that cannot be copied. PHP keeps the payload
/// of `deepclone_to_array()`; here it is the serialized value.
fn payload(value: &Value) -> Value {
    if is_static(value) || !matches!(value, Value::Array(_) | Value::Object(_)) {
        return Value::Null;
    }
    match deep_clone(value) {
        Ok(_) => Value::String(serialize(value)),
        Err(_) => Value::Null,
    }
}

impl AttributeBag {
    pub fn new(storage_key: impl Into<String>) -> Self {
        Self {
            storage_key: storage_key.into(),
            isolate: false,
            debug: false,
            state: Mutex::new(State {
                name: "attributes".to_owned(),
                attributes: Reference::new(Value::Array(PhpArray::new())),
                isolated_values: PhpArray::new(),
                payloads: PhpArray::new(),
            }),
        }
    }

    /// The constructor's `$isolate`: whether the values read from the bag
    /// and passed to it are copied, so that only values passed to `set()`
    /// are saved. Its `$debug`: whether changes saved without a call of
    /// `set()` are reported when `isolate` is false.
    #[must_use]
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "mirrors the upstream PHP signature's bool parameters"
    )]
    pub fn with_options(mut self, isolate: bool, debug: bool) -> Self {
        self.isolate = isolate;
        self.debug = debug && !isolate;
        self
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn with<R>(&self, f: impl FnOnce(&mut PhpArray) -> R) -> R {
        let attributes = self.state().attributes.clone();
        attributes.with(|value| f(bag_array(value)))
    }

    /// `$this->attributes[$key]`, if there is one.
    fn value(&self, key: &Key) -> Option<Value> {
        self.with(|a| a.get(key).cloned())
    }

    /// `$this->isolatedValues = $this->payloads = []`.
    fn forget_values(&self) {
        let mut state = self.state();
        state.isolated_values = PhpArray::new();
        state.payloads = PhpArray::new();
    }

    /// `getIsolatedValue($name)`.
    fn isolated_value(&self, key: &Key, value: Value) -> Result<Value> {
        let isolated = self.state().isolated_values.get(key).cloned();
        if let Some(isolated) = isolated {
            return Ok(isolated);
        }
        if !matches!(value, Value::Array(_) | Value::Object(_)) {
            return Ok(value);
        }
        let value = copy(&value)?;
        self.state()
            .isolated_values
            .insert(key.clone(), value.clone());
        Ok(value)
    }

    /// Keeps the state of a value read for the first time.
    fn remember(&self, key: &Key, value: &Value) {
        let known = self.state().payloads.contains_key(key);
        if !known {
            let payload = payload(value);
            self.state().payloads.insert(key.clone(), payload);
        }
    }

    fn set_key(&self, key: Key, value: Value) -> Result<()> {
        if self.isolate && matches!(value, Value::Array(_) | Value::Object(_)) {
            let saved = copy(&value)?;
            self.with(|a| a.insert(key.clone(), saved));
            self.state().isolated_values.insert(key, value);
            return Ok(());
        }
        self.with(|a| a.insert(key.clone(), value.clone()));
        self.state().isolated_values.remove(&key);
        if self.debug {
            let payload = payload(&value);
            self.state().payloads.insert(key, payload);
        }
        Ok(())
    }

    /// `setName($name)`.
    pub fn set_name(&self, name: impl Into<String>) {
        self.state().name = name.into();
    }

    /// `getIterator()`: the attributes now, their names as strings.
    pub fn get_iterator(&self) -> Result<Vec<(PhpString, Value)>> {
        Ok(self
            .all()?
            .iter()
            .map(|(key, value)| (key_string(key), value.clone()))
            .collect())
    }

    /// `count()`.
    pub fn count(&self) -> usize {
        self.with(|a| a.len())
    }

    /// `reportChangesWithoutSet()`: a deprecation for each value changed
    /// since it was read or set, without a new call of `set()`.
    pub fn report_changes_without_set(&self) {
        let payloads = self.state().payloads.clone();
        for (key, known) in payloads.iter() {
            if known.is_null() {
                continue;
            }
            let Some(value) = self.value(key) else {
                continue;
            };
            let current = payload(&value);
            if current == *known {
                continue;
            }
            self.state().payloads.insert(key.clone(), current);
            let message = [
                b"Saving changes made to the value of session attribute \"".as_slice(),
                key_string(key).as_bytes(),
                b"\" without calling \"set()\" afterwards is deprecated; call \"set()\" with the changed value instead.",
            ]
            .concat();
            trigger_deprecation(b"symfony/http-foundation", b"8.2", &message);
        }
    }
}

impl SessionBagInterface for AttributeBag {
    fn get_name(&self) -> String {
        self.state().name.clone()
    }

    fn initialize(&self, array: &Reference) -> Result<()> {
        crate::session::require_array(&format!("{CLASS}::initialize"), "attributes", array)?;
        self.state().attributes = array.clone();
        self.forget_values();
        Ok(())
    }

    fn get_storage_key(&self) -> String {
        self.storage_key.clone()
    }

    fn clear(&self) -> Result<Value> {
        let mut attributes = self.with(std::mem::take);
        let isolated = self.state().isolated_values.clone();
        for (key, value) in isolated.iter() {
            attributes.insert(key.clone(), value.clone());
        }
        self.forget_values();
        Ok(Value::Array(attributes))
    }

    fn into_attribute_bag(self: Arc<Self>) -> Option<Arc<dyn AttributeBagInterface>> {
        Some(self)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl AttributeBagInterface for AttributeBag {
    fn has(&self, name: &str) -> bool {
        self.value(&Key::from_bytes(name.as_bytes())).is_some()
    }

    fn get(&self, name: &str, default: Value) -> Result<Value> {
        let key = Key::from_bytes(name.as_bytes());
        let Some(value) = self.value(&key) else {
            return Ok(default);
        };
        if self.isolate {
            return self.isolated_value(&key, value);
        }
        if self.debug {
            self.remember(&key, &value);
        }
        Ok(value)
    }

    fn set(&self, name: &str, value: Value) -> Result<()> {
        self.set_key(Key::from_bytes(name.as_bytes()), value)
    }

    fn all(&self) -> Result<PhpArray> {
        let attributes = self.with(|a| a.clone());
        if self.isolate {
            return attributes
                .iter()
                .map(|(key, value)| Ok((key.clone(), self.isolated_value(key, value.clone())?)))
                .collect();
        }
        if self.debug {
            for (key, value) in attributes.iter() {
                self.remember(key, value);
            }
        }
        Ok(attributes)
    }

    fn replace(&self, attributes: &PhpArray) -> Result<()> {
        self.with(|a| *a = PhpArray::new());
        self.forget_values();
        for (key, value) in attributes.iter() {
            // set(string $name): an integer key is its string
            self.set_key(key.clone(), value.clone())?;
        }
        Ok(())
    }

    fn remove(&self, name: &str) -> Value {
        let key = Key::from_bytes(name.as_bytes());
        let Some(value) = self.with(|a| a.remove(&key)) else {
            return Value::Null;
        };
        let mut state = self.state();
        state.payloads.remove(&key);
        state.isolated_values.remove(&key).unwrap_or(value)
    }
}
