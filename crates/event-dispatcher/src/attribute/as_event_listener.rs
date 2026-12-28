//! Port of Symfony\Component\EventDispatcher\Attribute\AsEventListener.php:
//! the service tag that autoconfigures event listeners.
//!
//! PHP instantiates the attribute from its arguments; here
//! [`AsEventListener::from_attribute`] reads them from the attribute's
//! class metadata (positional ones under integer keys, named ones under
//! their names), with PHP's coercive argument checks, and
//! [`AsEventListener::to_vars`] is `get_object_vars($attribute)`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/event-dispatcher Attribute/AsEventListener.php

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::class_metadata::AttributeMetadata;
use symfony_dependency_injection::{Error, ErrorKind, Result};

/// `#[AsEventListener]`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AsEventListener {
    /// The event name to listen to.
    pub event: Option<String>,
    /// The method to run when the listened event is triggered.
    pub method: Option<String>,
    /// The priority of this listener; `None` lets `before` and `after`
    /// decide it, else they only reorder within that priority.
    pub priority: Option<i64>,
    /// The service id of the event dispatcher to listen to.
    pub dispatcher: Option<String>,
    /// Listeners this one runs before, as service ids, classes or
    /// `service::method`: a string, an array or null.
    pub before: Value,
    /// Listeners this one runs after, in the same forms.
    pub after: Value,
}

/// The constructor's parameters, in order.
const PARAMETERS: [&str; 6] = [
    "event",
    "method",
    "priority",
    "dispatcher",
    "before",
    "after",
];

impl AsEventListener {
    /// `AsEventListener::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\EventDispatcher\\Attribute\\AsEventListener";

    /// `new AsEventListener(...$arguments)`, as
    /// `\ReflectionAttribute::newInstance()` runs it.
    pub fn from_attribute(attribute: &AttributeMetadata) -> Result<Self> {
        let mut given: [Option<&Value>; PARAMETERS.len()] = [None; PARAMETERS.len()];
        let mut named = false;
        for (key, value) in attribute.arguments.iter() {
            let position = match key {
                Key::Int(i) => {
                    if named {
                        return Err(Error::new(
                            ErrorKind::Other("Error".to_string()),
                            "Cannot use positional argument after named argument",
                        ));
                    }
                    match usize::try_from(*i).ok().filter(|i| *i < PARAMETERS.len()) {
                        Some(i) => i,
                        None => {
                            return Err(Error::new(
                                ErrorKind::Other("ArgumentCountError".to_string()),
                                format!(
                                    "{}::__construct() expects at most 6 arguments, {} given",
                                    Self::CLASS,
                                    attribute.arguments.len()
                                ),
                            ));
                        }
                    }
                }
                Key::Str(name) => {
                    named = true;
                    let name = name.to_string_lossy();
                    let Some(i) = PARAMETERS.iter().position(|p| *p == name) else {
                        return Err(Error::new(
                            ErrorKind::Other("Error".to_string()),
                            format!("Unknown named parameter ${name}"),
                        ));
                    };
                    if given[i].is_some() {
                        return Err(Error::new(
                            ErrorKind::Other("Error".to_string()),
                            format!("Named parameter ${name} overwrites previous argument"),
                        ));
                    }
                    i
                }
            };
            given[position] = Some(value);
        }

        Ok(Self {
            event: nullable_string(given[0], 1)?,
            method: nullable_string(given[1], 2)?,
            priority: nullable_int(given[2], 3)?,
            dispatcher: nullable_string(given[3], 4)?,
            before: names(given[4], 5)?,
            after: names(given[5], 6)?,
        })
    }

    /// `get_object_vars($attribute)`: the six properties, in declaration
    /// order.
    pub fn to_vars(&self) -> PhpArray {
        let string = |s: &Option<String>| s.as_deref().map_or(Value::Null, Value::from);
        let mut vars = PhpArray::new();
        vars.insert("event", string(&self.event));
        vars.insert("method", string(&self.method));
        vars.insert("priority", self.priority.map_or(Value::Null, Value::Int));
        vars.insert("dispatcher", string(&self.dispatcher));
        vars.insert("before", self.before.clone());
        vars.insert("after", self.after.clone());
        vars
    }
}

fn type_error(position: usize, expected: &str, given: &Value) -> Error {
    Error::new(
        ErrorKind::Other("TypeError".to_string()),
        format!(
            "{}::__construct(): Argument #{position} (${}) must be of type {expected}, {} given",
            AsEventListener::CLASS,
            PARAMETERS[position - 1],
            given.value_name()
        ),
    )
}

/// A `?string` parameter: scalars are coerced, as in PHP's coercive mode.
fn nullable_string(value: Option<&Value>, position: usize) -> Result<Option<String>> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(v @ (Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_))) => {
            Ok(v.to_php_string().map(|s| s.to_string_lossy().into_owned()))
        }
        Some(v) => Err(type_error(position, "?string", v)),
    }
}

/// A `string|array|null` parameter.
fn names(value: Option<&Value>, position: usize) -> Result<Value> {
    match value {
        Some(array @ Value::Array(_)) => Ok(array.clone()),
        Some(v) if !matches!(v, Value::Null) => nullable_string(Some(v), position)
            .map_err(|_| type_error(position, "array|string|null", v))
            .map(|name| name.map_or(Value::Null, Value::from)),
        _ => Ok(Value::Null),
    }
}

/// A `?int` parameter: bools, integral floats and integer strings are
/// coerced, as in PHP's coercive mode.
fn nullable_int(value: Option<&Value>, position: usize) -> Result<Option<i64>> {
    let Some(value) = value.filter(|v| !matches!(v, Value::Null)) else {
        return Ok(None);
    };
    match value {
        Value::Int(i) => Ok(Some(*i)),
        Value::Bool(b) => Ok(Some(i64::from(*b))),
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the float is integral and in range"
        )]
        Value::Float(f) if f.fract() == 0.0 && f.abs() < 9.2e18 => Ok(Some(*f as i64)),
        Value::String(s) => s
            .to_string_lossy()
            .trim()
            .parse::<i64>()
            .map(Some)
            .map_err(|_| type_error(position, "?int", value)),
        _ => Err(type_error(position, "?int", value)),
    }
}
