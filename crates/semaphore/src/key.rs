//! `Key`: the identity of a semaphore (its resource, limit and weight)
//! and the state the stores keep in it.
//!
//! A `Key` is a PHP object: clones of a [`Key`] are the same instance, as
//! a key passed to a store is the caller's key. As a php-value object it
//! is `\Stringable` (its resource) and its properties are what
//! `__serialize()` returns, so `serialize()` writes it as PHP does.
//!
//! Upstream: symfony/semaphore Key.php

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
pub const CLASS: &str = "Symfony\\Component\\Semaphore\\Key";

/// The semaphore key.
#[derive(Clone)]
pub struct Key(Arc<KeyObject>);

/// The object behind a [`Key`].
pub struct KeyObject {
    resource: String,
    limit: i64,
    weight: i64,
    data: Mutex<Data>,
}

#[derive(Debug)]
struct Data {
    expiring_time: Option<f64>,
    state: PhpArray,
    serializable: bool,
    unserializable_owner: Option<String>,
}

impl Key {
    /// `new Key($resource, $limit, $weight)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a limit or weight below 1, or a
    /// weight above the limit.
    pub fn new(resource: impl Into<String>, limit: i64, weight: i64) -> Result<Self> {
        Self::build(resource.into(), limit, weight, None, PhpArray::new())
    }

    /// `new Key($resource, $limit)`: a weight of 1.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a limit below 1.
    pub fn with_limit(resource: impl Into<String>, limit: i64) -> Result<Self> {
        Self::new(resource, limit, 1)
    }

    fn build(
        resource: String,
        limit: i64,
        weight: i64,
        expiring_time: Option<f64>,
        state: PhpArray,
    ) -> Result<Self> {
        if 1 > limit {
            return Err(Exception::invalid_argument(format!(
                "The limit ({limit}) should be greater than 0."
            )));
        }
        if 1 > weight {
            return Err(Exception::invalid_argument(format!(
                "The weight ({weight}) should be greater than 0."
            )));
        }
        if weight > limit {
            return Err(Exception::invalid_argument(format!(
                "The weight ({weight}) should be lower or equals to the limit ({limit})."
            )));
        }
        Ok(Self(Arc::new(KeyObject {
            resource,
            limit,
            weight,
            data: Mutex::new(Data {
                expiring_time,
                state,
                serializable: true,
                unserializable_owner: None,
            }),
        })))
    }

    fn data(&self) -> MutexGuard<'_, Data> {
        self.0.data.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `(string) $key`: the resource.
    pub fn resource(&self) -> &str {
        &self.0.resource
    }

    /// `getLimit()`.
    pub fn get_limit(&self) -> i64 {
        self.0.limit
    }

    /// `getWeight()`.
    pub fn get_weight(&self) -> i64 {
        self.0.weight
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

    /// `resetLifetime()`.
    pub fn reset_lifetime(&self) {
        self.data().expiring_time = None;
    }

    /// `markUnserializable($owner)`.
    pub fn mark_unserializable(&self, owner: Option<&str>) {
        let mut data = self.data();
        data.serializable = false;
        data.unserializable_owner = owner.map(str::to_owned);
    }

    /// `reduceLifetime($ttlInSeconds)`: the key expires in `ttl` seconds,
    /// unless it already expires sooner.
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

    /// `__serialize()`: `resource`, `limit`, `weight`, `expiringTime` and
    /// `state`; an `UnserializableKeyException` once a store marked the
    /// key unserializable.
    ///
    /// # Errors
    ///
    /// `UnserializableKeyException` for a key marked unserializable.
    pub fn serialize_data(&self) -> Result<PhpArray> {
        let data = self.data();
        if !data.serializable {
            let message = data.unserializable_owner.as_ref().map_or_else(
                || "The key cannot be serialized.".to_owned(),
                |owner| {
                    format!(
                        "The key cannot be serialized: state owned by \"{owner}\" is not portable."
                    )
                },
            );
            return Err(Exception::new(ExceptionClass::UnserializableKey, message));
        }
        Ok(properties(&self.0, &data))
    }

    /// `serialize($key)`: PHP's format, or what `__serialize()` throws.
    ///
    /// # Errors
    ///
    /// What [`Key::serialize_data`] throws.
    pub fn serialize(&self) -> Result<PhpString> {
        self.serialize_data()?;
        Ok(php2rs_compatibility_tools::value::serialize::serialize(
            &self.to_value(),
        ))
    }

    /// A key made by `__unserialize($data)` on an instance created
    /// without its constructor: the plain names of `__serialize()`, or the
    /// private property names (`"\0Symfony\Component\Semaphore\Key\0resource"`).
    /// A `\Stringable` resource is refused with a `BadMethodCallException`
    /// before anything converts it to a string; the constructor's checks
    /// apply.
    ///
    /// # Errors
    ///
    /// `BadMethodCallException`, the constructor's
    /// `InvalidArgumentException`, or a `\TypeError` for a value of the
    /// wrong type.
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
        if let Some(Value::Object(object)) = field("resource")
            && object.is_stringable()
        {
            return Err(Exception::new(
                ExceptionClass::bad_method_call(),
                format!("Cannot unserialize {CLASS}"),
            ));
        }
        let resource = match field("resource") {
            Some(value @ (Value::String(_) | Value::Int(_) | Value::Float(_) | Value::Bool(_))) => {
                value
                    .to_php_string()
                    .map_or_else(String::new, |text| text.to_string_lossy().into_owned())
            }
            other => return Err(argument_error(1, "resource", "string", other)),
        };
        let limit = int_argument(field("limit"))
            .ok_or_else(|| argument_error(2, "limit", "int", field("limit")))?;
        let weight = int_argument(field("weight"))
            .ok_or_else(|| argument_error(3, "weight", "int", field("weight")))?;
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
            other => return Err(property_error("expiringTime", "?float", other)),
        };
        let state = match field("state") {
            None => PhpArray::new(),
            Some(Value::Array(state)) => state.clone(),
            other => return Err(property_error("state", "array", other)),
        };
        Self::build(resource, limit, weight, expiring_time, state)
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
    /// `None` for data PHP refuses (`false`).
    ///
    /// # Errors
    ///
    /// What a constructor threw.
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
fn properties(key: &KeyObject, data: &Data) -> PhpArray {
    let mut properties = PhpArray::new();
    properties.insert("resource", Value::from(key.resource.as_str()));
    properties.insert("limit", Value::Int(key.limit));
    properties.insert("weight", Value::Int(key.weight));
    properties.insert(
        "expiringTime",
        data.expiring_time.map_or(Value::Null, Value::Float),
    );
    properties.insert("state", Value::Array(data.state.clone()));
    properties
}

/// An `int` argument in PHP's coercive mode: an int, an integral float,
/// an integer numeric string or a bool.
fn int_argument(value: Option<&Value>) -> Option<i64> {
    match value? {
        Value::Int(value) => Some(*value),
        Value::Bool(value) => Some(i64::from(*value)),
        Value::Float(value) if value.fract() == 0.0 && value.is_finite() => Some(
            php2rs_compatibility_tools::value::ops::to_int(&Value::Float(*value)),
        ),
        Value::String(text) => {
            match php2rs_compatibility_tools::value::numeric::numeric_value(text.as_bytes())? {
                php2rs_compatibility_tools::value::Number::Int(value) => Some(value),
                php2rs_compatibility_tools::value::Number::Float(value) if value.fract() == 0.0 => {
                    Some(php2rs_compatibility_tools::value::ops::to_int(
                        &Value::Float(value),
                    ))
                }
                php2rs_compatibility_tools::value::Number::Float(_) => None,
            }
        }
        _ => None,
    }
}

#[expect(clippy::cast_precision_loss, reason = "PHP's int-to-float coercion")]
fn php_float(value: i64) -> f64 {
    value as f64
}

fn given(value: Option<&Value>) -> String {
    value.map_or_else(|| "null".to_owned(), Value::debug_type)
}

/// The `\TypeError` of `__construct()` for an argument of the wrong type.
fn argument_error(position: u8, name: &str, expected: &str, value: Option<&Value>) -> Exception {
    Exception::new(
        ExceptionClass::type_error(),
        format!(
            "{CLASS}::__construct(): Argument #{position} (${name}) must be of type {expected}, {} given",
            given(value)
        ),
    )
}

/// The `\TypeError` of a typed property assignment.
fn property_error(property: &str, expected: &str, value: Option<&Value>) -> Exception {
    Exception::new(
        ExceptionClass::type_error(),
        format!(
            "Cannot assign {} to property {CLASS}::${property} of type {expected}",
            given(value)
        ),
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
            .field("limit", &self.limit)
            .field("weight", &self.weight)
            .field("expiringTime", &data.expiring_time)
            .field("state", &data.state)
            .field("serializable", &data.serializable)
            .finish()
    }
}

impl PhpObject for KeyObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        let data = self.data.lock().unwrap_or_else(PoisonError::into_inner);
        properties(self, &data)
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(self.resource.as_str()))
    }

    fn instance_of(&self, class: &str) -> bool {
        class.eq_ignore_ascii_case("Stringable")
    }
}
