//! The constructor of the `clock` service of `FrameworkBundle`
//! (`Resources/config/services.php`): a `Clock` over the global clock,
//! which the `DateTimeValueResolver` takes. The object has `now()` (a
//! `DateTimeImmutable`: `DatePoint` is no PHP object here).
//! Not upstream's.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};
use symfony_clock::{Clock, PsrClockInterface};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};

/// `Symfony\Component\Clock\Clock`.
pub const CLOCK: &str = "Symfony\\Component\\Clock\\Clock";

/// The interfaces `Clock` implements.
const INTERFACES: [&str; 2] = [
    "Symfony\\Component\\Clock\\ClockInterface",
    "Psr\\Clock\\ClockInterface",
];

/// A `Clock` as a PHP object.
#[derive(Debug)]
pub struct ClockObject(Clock);

impl ClockObject {
    /// The object of `clock`, as a value.
    #[must_use]
    pub fn value(clock: Clock) -> Value {
        Value::Object(Arc::new(Self(clock)))
    }

    /// The clock a value holds, if it holds a `ClockObject`.
    #[must_use]
    pub fn clock(value: &Value) -> Option<Clock> {
        let Value::Object(object) = value else {
            return None;
        };
        let any: Arc<dyn std::any::Any + Send + Sync> = Object::clone(object);
        any.downcast::<Self>().ok().map(|object| object.0.clone())
    }
}

impl PhpObject for ClockObject {
    fn class(&self) -> &str {
        CLOCK
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(CLOCK)
            || INTERFACES
                .iter()
                .any(|interface| class.eq_ignore_ascii_case(interface))
    }

    fn methods(&self) -> Vec<String> {
        vec!["now".to_owned()]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("now")
            .then(|| Ok(Value::new_object(PsrClockInterface::now(&self.0))))
    }
}

/// Declares to `registry` the constructor of `Clock` (`new Clock()`:
/// the service has no arguments).
pub fn register_classes(registry: &mut ClassRegistry) {
    let metadata = registry
        .class(CLOCK)
        .map_or_else(|| ClassMetadata::class(CLOCK), |c| (*c).clone())
        .with_constructor(|_| Ok(ClockObject::value(Clock::default())));
    registry.add_class(metadata);
}
