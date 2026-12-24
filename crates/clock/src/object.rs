//! Clocks as PHP values: [`ClockObject`] is a clock service object (a
//! `MockClock`, `NativeClock`, ... in a container), and [`clock_of`] is
//! the clock that a service argument gives, either a [`ClockObject`] or
//! another object with a `now()` method.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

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
/// `DatePoint`, compared with other dates by instant, with the methods
/// of the ported `\DateTimeImmutable` object.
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

    /// `extends \DateTimeImmutable`.
    fn internal_parent(&self) -> Option<&dyn PhpObject> {
        Some(self.as_date_time())
    }

    fn methods(&self) -> Vec<String> {
        self.as_date_time().methods()
    }

    /// `modify()` and `setTimezone()` return a `DatePoint`, as the class
    /// declares them.
    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let result = self.as_date_time().call_method(name, arguments)?;
        if !["modify", "setTimezone"]
            .iter()
            .any(|own| own.eq_ignore_ascii_case(name))
        {
            return Some(result);
        }
        Some(match result {
            Ok(date) => Ok(crate::php::object::date_of(&date).map_or(date, |date| {
                Value::new_object(Self::create_from_interface(&date))
            })),
            // The class declares the method, so a type error names it.
            Err(mut error) if error.class == "TypeError" => {
                let message = error.message.to_string_lossy().into_owned();
                error.message = message
                    .replacen("DateTimeImmutable", DATE_POINT_CLASS, 1)
                    .into();
                Err(error)
            }
            Err(error) => Err(error),
        })
    }

    fn compare_to(&self, other: &dyn PhpObject) -> Option<std::cmp::Ordering> {
        let other = other
            .downcast_ref::<Self>()
            .map(|point| (**point).clone())
            .or_else(|| other.downcast_ref::<DateTimeImmutable>().cloned())?;
        (**self).partial_cmp(&other)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(value: &Value, method: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        value.as_object()?.call_method(method, arguments)
    }

    /// `DatePoint` extends `\DateTimeImmutable`: its methods answer on the
    /// object too.
    #[test]
    fn a_date_point_object_has_the_methods_of_a_date() -> Result<(), DateError> {
        let utc = crate::php::DateTimeZone::new("UTC")?;
        let date = DateTimeImmutable::new("2024-02-29 12:00", Some(&utc))?;
        let point = Value::new_object(DatePoint::create_from_interface(&date));

        assert_eq!(crate::php::object::date_of(&point), Some(date));
        assert_eq!(
            call(&point, "format", &[Value::from("Y-m-d H:i:s")]),
            Some(Ok(Value::from("2024-02-29 12:00:00")))
        );
        assert_eq!(
            call(&point, "getTimestamp", &[]),
            Some(Ok(Value::Int(1_709_208_000)))
        );
        assert_eq!(call(&point, "noSuchMethod", &[]), None);
        Ok(())
    }

    /// `modify(): static` and `setTimezone(): static`.
    #[test]
    fn changed_date_points_are_date_points() -> Result<(), DateError> {
        let utc = crate::php::DateTimeZone::new("UTC")?;
        let date = DateTimeImmutable::new("2024-02-29 12:00", Some(&utc))?;
        let point = Value::new_object(DatePoint::create_from_interface(&date));

        for (method, argument, expected) in [
            ("modify", Value::from("+1 day"), "2024-03-01 12:00 UTC"),
            (
                "setTimezone",
                Value::new_object(crate::php::DateTimeZone::new("Asia/Tokyo")?),
                "2024-02-29 21:00 Asia/Tokyo",
            ),
        ] {
            let changed = call(&point, method, &[argument]);
            let Some(Ok(changed)) = changed else {
                panic!("{method}: {changed:?}");
            };
            assert_eq!(changed.debug_type(), DATE_POINT_CLASS);
            assert_eq!(
                call(&changed, "format", &[Value::from("Y-m-d H:i e")]),
                Some(Ok(Value::from(expected)))
            );
        }

        let refused = call(&point, "setTimezone", &[Value::from("UTC")]);
        assert_eq!(
            refused,
            Some(Err(Thrown::new(
                "TypeError",
                "Symfony\\Component\\Clock\\DatePoint::setTimezone(): Argument #1 ($timezone) must be of type DateTimeZone, string given",
                0
            )))
        );
        Ok(())
    }
}
