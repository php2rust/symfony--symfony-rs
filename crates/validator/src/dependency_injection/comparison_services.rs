//! The constructors of the comparison validators of `FrameworkBundle`'s
//! `validator.php` (`validator.less_than`, ..., `validator.range`), each
//! `new $class(null, $clock)`: the `clock` service, when the container
//! has one, is what they read relative dates (`'+48 hours'`) against.
//! The clock is a service object: its `now()` method gives the time.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php_date::{DateError, DateTimeImmutable};
use php_value::{Key, PhpArray, Value};
use symfony_clock::{ClockInterface, PsrClockInterface, Seconds, SharedClock, TimeZoneInput};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::Error as DiError;

use super::services::ConstraintValidatorObject;
use crate::constraint_validator::ConstraintValidatorInterface;
use crate::constraints::comparisons::{
    EqualToValidator, GreaterThanOrEqualValidator, GreaterThanValidator, IdenticalToValidator,
    LessThanOrEqualValidator, LessThanValidator, NotEqualToValidator, NotIdenticalToValidator,
};
use crate::constraints::range::RangeValidator;

const NAMESPACE: &str = "Symfony\\Component\\Validator\\Constraints\\";

/// A `Symfony\Component\Clock\ClockInterface` service object as a clock:
/// its `now()`, `sleep()` and `withTimeZone()` methods.
struct ServiceClock(Value);

impl fmt::Debug for ServiceClock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ServiceClock")
            .field(&self.0.debug_type())
            .finish()
    }
}

impl ServiceClock {
    /// The clock of a service object that has a `now` method; `None` for
    /// `null` or another value.
    fn of(value: &Value) -> Option<SharedClock> {
        let object = value.as_object()?;
        object
            .methods()
            .iter()
            .any(|m| m.eq_ignore_ascii_case("now"))
            .then(|| Arc::new(Self(value.clone())) as SharedClock)
    }

    fn call(&self, method: &str, arguments: &[Value]) -> Result<Value, DateError> {
        self.0
            .as_object()
            .and_then(|object| object.call_method(method, arguments))
            .unwrap_or_else(|| {
                Err(php_value::Thrown::new(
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
            .and_then(|now| php_date::object::date_of(&now))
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
        Self::of(&clock).ok_or_else(|| {
            DateError::Unsupported("withTimeZone() did not return a clock".to_owned())
        })
    }
}

/// The argument at `position` (or named `name`).
fn argument(arguments: &PhpArray, position: i64, name: &str) -> Value {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
        .unwrap_or_default()
}

/// `new $class(null, $clock)`: the validator with the clock argument's
/// clock, or without one (`null`).
fn construct<V: ConstraintValidatorInterface + Default + 'static>(
    class: &str,
    arguments: &PhpArray,
    with_clock: fn(SharedClock) -> V,
) -> Value {
    let validator =
        ServiceClock::of(&argument(arguments, 1, "clock")).map_or_else(V::default, with_clock);
    ConstraintValidatorObject::value(format!("{NAMESPACE}{class}"), Arc::new(validator))
}

fn add(
    registry: &mut ClassRegistry,
    class: &str,
    constructor: fn(&PhpArray) -> Result<Value, DiError>,
) {
    let class = format!("{NAMESPACE}{class}");
    let metadata = registry
        .class(&class)
        .map_or_else(|| ClassMetadata::class(&class), |c| (*c).clone())
        .with_constructor(constructor);
    registry.add_class(metadata);
}

/// Declares to `registry` the constructors of the comparison validators.
pub fn register_classes(registry: &mut ClassRegistry) {
    macro_rules! comparison {
        ($($validator:ident),* $(,)?) => {
            $(
                add(registry, stringify!($validator), |arguments| {
                    Ok(construct(stringify!($validator), arguments, $validator::with_clock))
                });
            )*
        };
    }
    comparison!(
        EqualToValidator,
        NotEqualToValidator,
        IdenticalToValidator,
        NotIdenticalToValidator,
        LessThanValidator,
        LessThanOrEqualValidator,
        GreaterThanValidator,
        GreaterThanOrEqualValidator,
        RangeValidator,
    );
}
