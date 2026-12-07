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

use php_value::array::Key;
use php_value::{PhpArray, Value};
use symfony_dependency_injection::class_metadata::AttributeMetadata;
use symfony_dependency_injection::{Error, ErrorKind, Result};

/// `#[AsEventListener]`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AsEventListener {
    /// The event name to listen to.
    pub event: Option<String>,
    /// The method to run when the listened event is triggered.
    pub method: Option<String>,
    /// The priority of this listener if several are declared for the
    /// same event.
    pub priority: i64,
    /// The service id of the event dispatcher to listen to.
    pub dispatcher: Option<String>,
}

/// The constructor's parameters, in order.
const PARAMETERS: [&str; 4] = ["event", "method", "priority", "dispatcher"];

impl AsEventListener {
    /// `AsEventListener::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\EventDispatcher\\Attribute\\AsEventListener";

    /// `new AsEventListener(...$arguments)`, as
    /// `\ReflectionAttribute::newInstance()` runs it.
    pub fn from_attribute(attribute: &AttributeMetadata) -> Result<Self> {
        let mut given: [Option<&Value>; 4] = [None; 4];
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
                                    "{}::__construct() expects at most 4 arguments, {} given",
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
            priority: given[2].map_or(Ok(0), |v| int(v, 3))?,
            dispatcher: nullable_string(given[3], 4)?,
        })
    }

    /// `get_object_vars($attribute)`: the four properties, in declaration
    /// order.
    pub fn to_vars(&self) -> PhpArray {
        let string = |s: &Option<String>| s.as_deref().map_or(Value::Null, Value::from);
        let mut vars = PhpArray::new();
        vars.insert("event", string(&self.event));
        vars.insert("method", string(&self.method));
        vars.insert("priority", Value::Int(self.priority));
        vars.insert("dispatcher", string(&self.dispatcher));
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

/// An `int` parameter: bools, integral floats and integer strings are
/// coerced, as in PHP's coercive mode.
fn int(value: &Value, position: usize) -> Result<i64> {
    match value {
        Value::Int(i) => Ok(*i),
        Value::Bool(b) => Ok(i64::from(*b)),
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the float is integral and in range"
        )]
        Value::Float(f) if f.fract() == 0.0 && f.abs() < 9.2e18 => Ok(*f as i64),
        Value::String(s) => s
            .to_string_lossy()
            .trim()
            .parse::<i64>()
            .map_err(|_| type_error(position, "int", value)),
        _ => Err(type_error(position, "int", value)),
    }
}
