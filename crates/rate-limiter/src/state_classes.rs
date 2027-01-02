//! The limiter state classes a storage reads back: PHP's
//! `unserialize($data, ['allowed_classes' => true])` creates any class,
//! here the classes are listed (the four states of this component, the
//! `DateInterval` a `CalendarAlignedWindow` holds, and any a caller
//! adds), each with its `__unserialize()`.
//!
//! A state whose `__unserialize()` refuses the data (PHP throws there)
//! reads back as no state.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::serialize::{Classes, Constructor, serialize, unserialize};
use php2rs_compatibility_tools::value::value::new_object;
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpString, Value};

use crate::limiter_interface::{LimiterStateInterface, State};
use crate::policy::calendar_aligned_window::CalendarAlignedWindow;
use crate::policy::sliding_window::SlidingWindow;
use crate::policy::token_bucket::TokenBucket;
use crate::policy::window::Window;

/// The class of an object that `unserialize()` could not create.
const INCOMPLETE_CLASS: &str = "__PHP_Incomplete_Class";

type Cast = fn(&Object) -> Option<State>;

fn cast_to<T: LimiterStateInterface + Clone>(object: &Object) -> Option<State> {
    object
        .downcast_ref::<T>()
        .map(|state| Arc::new(state.clone()) as State)
}

/// The classes a storage reads back.
#[derive(Clone)]
pub struct StateClasses {
    classes: Classes,
    constructors: Vec<(String, Constructor)>,
    casts: Vec<Cast>,
}

impl std::fmt::Debug for StateClasses {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StateClasses").finish_non_exhaustive()
    }
}

impl Default for StateClasses {
    fn default() -> Self {
        Self::new()
    }
}

impl StateClasses {
    /// `Window`, `SlidingWindow`, `TokenBucket` and
    /// `CalendarAlignedWindow`.
    pub fn new() -> Self {
        let mut classes = Self {
            classes: Classes::new(),
            constructors: Vec::new(),
            casts: Vec::new(),
        };
        classes.allow(
            DateInterval::CLASS,
            Arc::new(|properties: PhpArray| match date_interval(&properties) {
                Some(interval) => new_object(interval),
                None => new_object(GenericObject::new(DateInterval::CLASS, properties)),
            }),
        );
        classes.register(Window::CLASS, Window::unserialize);
        classes.register(SlidingWindow::CLASS, SlidingWindow::unserialize);
        classes.register(TokenBucket::CLASS, TokenBucket::unserialize);
        classes.register(
            CalendarAlignedWindow::CLASS,
            CalendarAlignedWindow::unserialize,
        );
        classes
    }

    /// Adds a state class, read back by `unserialize` (its
    /// `__unserialize()`; `None` where PHP throws).
    pub fn register<T: LimiterStateInterface + Clone>(
        &mut self,
        class: &str,
        unserialize: fn(&PhpArray) -> Option<T>,
    ) -> &mut Self {
        let name = class.to_owned();
        self.allow(
            class,
            Arc::new(move |properties: PhpArray| match unserialize(&properties) {
                Some(state) => new_object(state),
                None => new_object(GenericObject::new(name.clone(), properties)),
            }),
        );
        self.casts.push(cast_to::<T>);
        self
    }

    fn allow(&mut self, class: &str, constructor: Constructor) {
        self.classes.allow_with(class, Arc::clone(&constructor));
        self.constructors.push((class.to_owned(), constructor));
    }

    /// The listed classes with their `__unserialize()`: for another
    /// `unserialize()` that reads states back (a cache pool's
    /// marshaller).
    pub fn constructors(&self) -> &[(String, Constructor)] {
        &self.constructors
    }

    /// The state a value holds, when it is an object of a listed class.
    ///
    /// A cache pool whose marshaller does not know the listed classes gives
    /// a `__PHP_Incomplete_Class` back: it becomes the state it was written
    /// from. Else each hit would begin a new window, and the limiter would
    /// never refuse one.
    pub fn state_of(&self, value: &Value) -> Option<State> {
        let is_incomplete = matches!(
            value,
            Value::Object(object) if object.class() == INCOMPLETE_CLASS
        );
        if is_incomplete {
            return self.unserialize(serialize(value).as_bytes());
        }
        self.cast(value)
    }

    fn cast(&self, value: &Value) -> Option<State> {
        let Value::Object(object) = value else {
            return None;
        };
        self.casts.iter().find_map(|cast| cast(object))
    }

    /// `unserialize($data)`: the state, or `None`.
    pub fn unserialize(&self, data: &[u8]) -> Option<State> {
        let value = unserialize(data, &self.classes, &Registry::empty())?;
        self.cast(&value)
    }
}

/// A `DateInterval` from its serialized properties.
fn date_interval(properties: &PhpArray) -> Option<DateInterval> {
    let int = |name: &str| match properties.get(&Key::from(name)) {
        Some(Value::Int(i)) => Some(*i),
        _ => None,
    };
    let f = match properties.get(&Key::from("f")) {
        Some(Value::Float(f)) => *f,
        Some(Value::Int(i)) => crate::php::float(*i),
        _ => return None,
    };
    Some(DateInterval {
        y: int("y")?,
        m: int("m")?,
        d: int("d")?,
        h: int("h")?,
        i: int("i")?,
        s: int("s")?,
        microsecond: crate::php::int((f * 1e6).round()),
        invert: int("invert")? != 0,
    })
}

/// A property value as an `int` typed property takes it: an int, or a
/// float without fraction, or a numeric string (PHP's coercive mode).
pub(crate) fn as_int(value: &Value) -> Option<i64> {
    match value {
        Value::Int(i) => Some(*i),
        Value::Float(f) if f.fract() == 0.0 && f.is_finite() => Some(crate::php::int(*f)),
        Value::Bool(b) => Some(i64::from(*b)),
        Value::String(s) => std::str::from_utf8(s.as_bytes()).ok()?.trim().parse().ok(),
        _ => None,
    }
}

/// A property value as a `float` typed property takes it.
pub(crate) fn as_float(value: &Value) -> Option<f64> {
    match value {
        Value::Float(f) => Some(*f),
        Value::Int(i) => Some(crate::php::float(*i)),
        Value::String(s) => std::str::from_utf8(s.as_bytes()).ok()?.trim().parse().ok(),
        _ => None,
    }
}

/// A property value as a `string` typed property takes it; objects
/// (`\Stringable` ones included, upstream refuses them) give `None`.
pub(crate) fn as_string(value: &Value) -> Option<String> {
    match value {
        Value::Object(_) | Value::Array(_) => None,
        other => Some(String::from_utf8_lossy(other.to_php_string()?.as_bytes()).into_owned()),
    }
}

/// An array key as a string (`array_keys()` gives ints for numeric
/// keys, which a `string` typed property takes as their text).
pub(crate) fn key_bytes(key: &Key) -> Vec<u8> {
    key.bytes().into_owned()
}

/// The largest count `pack('N')` keeps (`0xFFFFFFFF`).
pub(crate) const MAX_PACKED: i64 = 0xffff_ffff;

/// `pack('N', $n)`: a 32-bit big-endian unsigned integer.
pub(crate) fn pack_n(value: i64) -> [u8; 4] {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "pack('N') keeps the low 32 bits"
    )]
    (value as u32).to_be_bytes()
}

/// `unpack('N', ...)` of 4 bytes at `at`.
pub(crate) fn unpack_n(bytes: &[u8], at: usize) -> Option<i64> {
    let chunk: [u8; 4] = bytes.get(at..at + 4)?.try_into().ok()?;
    Some(i64::from(u32::from_be_bytes(chunk)))
}

/// A PHP string key from bytes.
pub(crate) fn key(bytes: &[u8]) -> Key {
    Key::from_bytes(bytes)
}

/// A string value.
pub(crate) fn string(text: &str) -> Value {
    Value::String(PhpString::from(text))
}
