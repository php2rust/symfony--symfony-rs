//! `Key`: the identity of a lock (its resource) and the state the stores
//! keep in it.
//!
//! A `Key` is a PHP object: clones of a [`Key`] are the same instance, as
//! a key passed to a store is the caller's key. As a php-value object it
//! is `\Stringable` (its resource) and its properties are what
//! `__serialize()` returns, so `serialize()` writes it as PHP does.
//!
//! Upstream: symfony/lock Key.php

use std::any::Any;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::serialize::{Classes, TryConstructor};
use php2rs_compatibility_tools::value::{
    Key as ArrayKey, Object, PhpArray, PhpObject, PhpString, Thrown, Value,
};

use crate::exception::{Exception, ExceptionClass, Result};
use crate::php;

/// `Key::class`.
pub const CLASS: &str = "Symfony\\Component\\Lock\\Key";

/// The lock key.
#[derive(Clone)]
pub struct Key(Arc<KeyObject>);

/// The object behind a [`Key`].
pub struct KeyObject {
    resource: String,
    data: Mutex<Data>,
}

#[derive(Debug)]
struct Data {
    expiring_time: Option<f64>,
    state: PhpArray,
    serializable: bool,
}

impl Key {
    /// `new Key($resource)`.
    pub fn new(resource: impl Into<String>) -> Self {
        Self::build(resource.into(), None, PhpArray::new())
    }

    fn build(resource: String, expiring_time: Option<f64>, state: PhpArray) -> Self {
        Self(Arc::new(KeyObject {
            resource,
            data: Mutex::new(Data {
                expiring_time,
                state,
                serializable: true,
            }),
        }))
    }

    fn data(&self) -> MutexGuard<'_, Data> {
        self.0.data.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `(string) $key`: the resource.
    pub fn resource(&self) -> &str {
        &self.0.resource
    }

    /// `hasState($stateKey)` (`isset()`: a null state is not set).
    pub fn has_state(&self, state_key: &str) -> bool {
        self.data()
            .state
            .get(&ArrayKey::from(state_key))
            .is_some_and(|value| !matches!(value, Value::Null))
    }

    /// `setState($stateKey, $state)`.
    pub fn set_state(&self, state_key: &str, state: Value) {
        self.data().state.insert(state_key, state);
    }

    /// `removeState($stateKey)`.
    pub fn remove_state(&self, state_key: &str) {
        self.data().state.remove(&ArrayKey::from(state_key));
    }

    /// `getState($stateKey)`; `None` where PHP warns of an undefined key
    /// and returns null.
    pub fn get_state(&self, state_key: &str) -> Option<Value> {
        self.data().state.get(&ArrayKey::from(state_key)).cloned()
    }

    /// `markUnserializable()`.
    pub fn mark_unserializable(&self) {
        self.data().serializable = false;
    }

    /// `resetLifetime()`.
    pub fn reset_lifetime(&self) {
        self.data().expiring_time = None;
    }

    /// `reduceLifetime($ttl)`: the key expires in `ttl` seconds, unless
    /// it already expires sooner.
    pub fn reduce_lifetime(&self, ttl: f64) {
        let new_time = php::microtime() + ttl;
        let mut data = self.data();
        if data.expiring_time.is_none_or(|time| time > new_time) {
            data.expiring_time = Some(new_time);
        }
    }

    /// `getRemainingLifetime()`: seconds, or `None` for a key that does
    /// not expire.
    pub fn get_remaining_lifetime(&self) -> Option<f64> {
        let expiring_time = self.data().expiring_time;
        expiring_time.map(|time| time - php::microtime())
    }

    /// `isExpired()`.
    pub fn is_expired(&self) -> bool {
        let expiring_time = self.data().expiring_time;
        expiring_time.is_some_and(|time| time <= php::microtime())
    }

    /// `__serialize()`: `resource`, `expiringTime` and `state`; an
    /// `UnserializableKeyException` once a store marked the key
    /// unserializable.
    pub fn serialize_data(&self) -> Result<PhpArray> {
        let data = self.data();
        if !data.serializable {
            return Err(Exception::new(
                ExceptionClass::UnserializableKey,
                "The current lock store doesn't support serialization of Key objects.",
            ));
        }
        Ok(properties(&self.0.resource, &data))
    }

    /// `serialize($key)`: PHP's format, or what `__serialize()` throws.
    pub fn serialize(&self) -> Result<PhpString> {
        self.serialize_data()?;
        Ok(php2rs_compatibility_tools::value::serialize::serialize(
            &self.to_value(),
        ))
    }

    /// A key made by `__unserialize($data)` on an instance created
    /// without its constructor: the plain names of `__serialize()`, or the
    /// private property names of an older payload
    /// (`"\0Symfony\Component\Lock\Key\0resource"`). A `\Stringable`
    /// resource is refused with a `BadMethodCallException` before
    /// anything converts it to a string.
    pub fn unserialize_data(data: &PhpArray) -> Result<Self> {
        let field = |name: &str| {
            data.get(&ArrayKey::from(name))
                .filter(|value| !matches!(value, Value::Null))
                .or_else(|| {
                    let mangled = format!("\0{CLASS}\0{name}");
                    data.get(&ArrayKey::from(mangled.as_str()))
                        .filter(|value| !matches!(value, Value::Null))
                })
        };
        let refused = || {
            Exception::new(
                ExceptionClass::bad_method_call(),
                format!("Cannot unserialize {CLASS}"),
            )
        };
        let resource = match field("resource") {
            Some(Value::Object(object)) if object.is_stringable() => return Err(refused()),
            Some(value @ (Value::String(_) | Value::Int(_) | Value::Float(_) | Value::Bool(_))) => {
                value
                    .to_php_string()
                    .map_or_else(String::new, |text| text.to_string_lossy().into_owned())
            }
            other => return Err(type_error("resource", "string", other)),
        };
        let expiring_time = match field("expiringTime") {
            None => None,
            Some(Value::Float(time)) => Some(*time),
            Some(Value::Int(time)) => Some(php_float(*time)),
            // A numeric string, as the XML encoder decodes a float.
            Some(Value::String(text))
                if let Some(number) =
                    php2rs_compatibility_tools::value::numeric::numeric_value(text.as_bytes()) =>
            {
                Some(match number {
                    php2rs_compatibility_tools::value::Number::Int(time) => php_float(time),
                    php2rs_compatibility_tools::value::Number::Float(time) => time,
                })
            }
            other => return Err(type_error("expiringTime", "?float", other)),
        };
        let state = match field("state") {
            None => PhpArray::new(),
            Some(Value::Array(state)) => state.clone(),
            other => return Err(type_error("state", "array", other)),
        };
        Ok(Self::build(resource, expiring_time, state))
    }

    /// The key as a PHP value.
    pub fn to_value(&self) -> Value {
        Value::Object(self.to_object())
    }

    /// The key as a php-value object.
    pub fn to_object(&self) -> Object {
        let object: Arc<dyn PhpObject> = Arc::<KeyObject>::clone(&self.0);
        object
    }

    /// The key a PHP value holds, if it is one.
    pub fn from_value(value: &Value) -> Option<Self> {
        let Value::Object(object) = value else {
            return None;
        };
        let any: Arc<dyn Any + Send + Sync> = Arc::<dyn PhpObject>::clone(object);
        any.downcast::<KeyObject>().ok().map(Self)
    }

    /// `$a === $b`: the same key instance.
    pub fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// Adds `Key` to an `unserialize()` class table, built through
    /// [`Key::unserialize_data`].
    pub fn allow(classes: &mut Classes) -> &mut Classes {
        let constructor: TryConstructor = Arc::new(|data: PhpArray| {
            Self::unserialize_data(&data)
                .map(|key| key.to_object())
                .map_err(|e| e.to_thrown())
        });
        classes.allow_with_try(CLASS, constructor)
    }

    /// `unserialize($data, ['allowed_classes' => [Key::class, ...]])`
    /// with `classes` holding the other allowed classes: the value, or
    /// `None` for data PHP refuses (`false`), or what a constructor threw.
    pub fn unserialize(
        data: &[u8],
        classes: &Classes,
    ) -> std::result::Result<Option<Value>, Thrown> {
        let mut classes = classes.clone();
        Self::allow(&mut classes);
        let constants = Registry::default();
        php2rs_compatibility_tools::value::serialize::Unserializer::new(&classes, &constants)
            .unserialize(data)
    }
}

/// `__serialize()`'s array.
fn properties(resource: &str, data: &Data) -> PhpArray {
    let mut properties = PhpArray::new();
    properties.insert("resource", Value::from(resource));
    properties.insert(
        "expiringTime",
        data.expiring_time.map_or(Value::Null, Value::Float),
    );
    properties.insert("state", Value::Array(data.state.clone()));
    properties
}

#[expect(clippy::cast_precision_loss, reason = "PHP's int-to-float coercion")]
fn php_float(value: i64) -> f64 {
    value as f64
}

fn type_error(property: &str, expected: &str, value: Option<&Value>) -> Exception {
    let given = value.map_or_else(|| "null".to_owned(), Value::debug_type);
    Exception::new(
        ExceptionClass::Other {
            class: "TypeError".into(),
            parents: vec!["Error".into(), "Throwable".into()],
        },
        format!("Cannot assign {given} to property {CLASS}::${property} of type {expected}"),
    )
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.resource())
    }
}

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, f)
    }
}

impl fmt::Debug for KeyObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let data = self.data.lock().unwrap_or_else(PoisonError::into_inner);
        f.debug_struct("Key")
            .field("resource", &self.resource)
            .field("expiringTime", &data.expiring_time)
            .field("state", &data.state)
            .field("serializable", &data.serializable)
            .finish()
    }
}

/// `$a == $b` for keys: the same resource, lifetime and state.
impl PartialEq for Key {
    fn eq(&self, other: &Self) -> bool {
        if self.same(other) {
            return true;
        }
        let (a, b) = (self.data(), other.data());
        self.resource() == other.resource()
            && a.expiring_time == b.expiring_time
            && a.state == b.state
            && a.serializable == b.serializable
    }
}

impl PhpObject for KeyObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        let data = self.data.lock().unwrap_or_else(PoisonError::into_inner);
        properties(&self.resource, &data)
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(self.resource.as_str()))
    }

    fn instance_of(&self, class: &str) -> bool {
        class.eq_ignore_ascii_case("Stringable")
    }
}
