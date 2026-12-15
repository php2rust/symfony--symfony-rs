//! Clocks as PHP values: [`ClockObject`] is a clock service object (a
//! `MockClock`, `NativeClock`, ... in a container), and [`clock_of`] is
//! the clock that a service argument gives, either a [`ClockObject`] or
//! another object with a `now()` method.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php_value::{PhpArray, PhpObject, Thrown, Value};

use crate::clock_interface::{
    ClockInterface, PsrClockInterface, Seconds, SharedClock, TimeZoneInput,
};
use crate::date_point::DatePoint;
use crate::php::{DateError, DateTimeImmutable};

/// The interfaces that a clock class implements.
const INTERFACES: [&str; 2] = [
    "Symfony\\Component\\Clock\\ClockInterface",
    "Psr\\Clock\\ClockInterface",
];

/// A clock as a PHP object of its class, with the methods of
/// `ClockInterface`.
pub struct ClockObject {
    class: String,
    clock: SharedClock,
}

impl fmt::Debug for ClockObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClockObject")
            .field("class", &self.class)
            .field("clock", &self.clock)
            .finish()
    }
}

impl ClockObject {
    /// The clock `clock` of the class `class`, as a PHP value.
    pub fn value(class: impl Into<String>, clock: SharedClock) -> Value {
        Value::new_object(Self {
            class: class.into(),
            clock,
        })
    }
}

fn thrown(error: &DateError) -> Thrown {
    crate::php::object::thrown(error)
}

fn seconds(value: Option<&Value>) -> Result<Seconds, Thrown> {
    match value {
        Some(Value::Int(n)) => Ok(Seconds::Int(*n)),
        Some(Value::Float(x)) => Ok(Seconds::Float(*x)),
        other => Err(Thrown::new(
            "TypeError",
            format!(
                "ClockInterface::sleep(): Argument #1 ($seconds) must be of type int|float, {} given",
                other.map_or_else(|| "null".to_owned(), Value::debug_type)
            ),
            0,
        )),
    }
}

impl PhpObject for ClockObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        INTERFACES.iter().any(|i| i.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        vec![
            "now".to_owned(),
            "sleep".to_owned(),
            "withTimeZone".to_owned(),
        ]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("now") {
            Some(Ok(Value::new_object(self.clock.now())))
        } else if name.eq_ignore_ascii_case("sleep") {
            Some(seconds(arguments.first()).and_then(|seconds| {
                self.clock
                    .sleep(seconds)
                    .map(|()| Value::Null)
                    .map_err(|e| thrown(&e))
            }))
        } else if name.eq_ignore_ascii_case("withTimeZone") {
            let Some(name) = arguments
                .first()
                .and_then(Value::as_string)
                .map(|name| name.to_string_lossy().into_owned())
            else {
                return Some(Err(Thrown::new(
                    "Error",
                    "withTimeZone() of a clock object takes a time zone name in this port",
                    0,
                )));
            };
            Some(
                self.clock
                    .with_time_zone(TimeZoneInput::Name(&name))
                    .map(|clock| Self::value(self.class.clone(), clock))
                    .map_err(|e| thrown(&e)),
            )
        } else {
            None
        }
    }
}

/// An object with a `now()` method as a clock: its `now()`, `sleep()`
/// and `withTimeZone()` methods.
struct ServiceClock(Value);

impl fmt::Debug for ServiceClock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ServiceClock")
            .field(&self.0.debug_type())
            .finish()
    }
}

impl ServiceClock {
    fn call(&self, method: &str, arguments: &[Value]) -> Result<Value, DateError> {
        self.0
            .as_object()
            .and_then(|object| object.call_method(method, arguments))
            .unwrap_or_else(|| {
                Err(Thrown::new(
                    "Error",
                    format!(
                        "Call to undefined method {}::{method}()",
                        self.0.debug_type()
                    ),
                    0,
                ))
            })
            .map_err(|thrown| DateError::Unsupported(thrown.message.to_string_lossy().into_owned()))
    }
}

impl PsrClockInterface for ServiceClock {
    /// The date `now()` returns; the system time if it returns no date.
    fn now(&self) -> DateTimeImmutable {
        self.call("now", &[])
            .ok()
            .and_then(|now| crate::php::object::date_of(&now))
            .unwrap_or_else(DateTimeImmutable::now)
    }
}

impl ClockInterface for ServiceClock {
    fn sleep(&self, seconds: Seconds) -> Result<(), DateError> {
        let seconds = match seconds {
            Seconds::Int(n) => Value::Int(n),
            Seconds::Float(x) => Value::Float(x),
        };
        self.call("sleep", &[seconds]).map(|_| ())
    }

    fn with_time_zone(&self, timezone: TimeZoneInput<'_>) -> Result<SharedClock, DateError> {
        let TimeZoneInput::Name(name) = timezone else {
            return Err(DateError::Unsupported(
                "withTimeZone() of a clock service with a \\DateTimeZone object".to_owned(),
            ));
        };
        let clock = self.call("withTimeZone", &[Value::from(name)])?;
        clock_of(&clock).ok_or_else(|| {
            DateError::Unsupported("withTimeZone() did not return a clock".to_owned())
        })
    }
}

/// The clock of a clock service value: the clock of a [`ClockObject`],
/// or an object with a `now()` method; `None` for `null` or another
/// value.
pub fn clock_of(value: &Value) -> Option<SharedClock> {
    let object = value.as_object()?;
    if let Some(clock) = object.downcast_ref::<ClockObject>() {
        return Some(Arc::clone(&clock.clock));
    }
    object
        .methods()
        .iter()
        .any(|m| m.eq_ignore_ascii_case("now"))
        .then(|| Arc::new(ServiceClock(value.clone())) as SharedClock)
}

/// `DatePoint::class`.
pub const DATE_POINT_CLASS: &str = "Symfony\\Component\\Clock\\DatePoint";

/// A `DatePoint` as a PHP object: a `\DateTimeImmutable` of the class
/// `DatePoint`, compared with other `DatePoint` objects by instant.
impl PhpObject for DatePoint {
    fn class(&self) -> &'static str {
        DATE_POINT_CLASS
    }

    /// `date`, `timezone_type` and `timezone`, as for every date.
    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("date", self.format("Y-m-d H:i:s.u").into());
        let zone = self.get_timezone();
        properties.insert("timezone_type", i64::from(zone.timezone_type()).into());
        properties.insert("timezone", zone.get_name().into());
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        ["DateTimeImmutable", "DateTimeInterface"]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }

    fn compare_to(&self, other: &dyn PhpObject) -> Option<std::cmp::Ordering> {
        let other = other
            .downcast_ref::<Self>()
            .map(|point| (**point).clone())
            .or_else(|| other.downcast_ref::<DateTimeImmutable>().cloned())?;
        (**self).partial_cmp(&other)
    }
}
