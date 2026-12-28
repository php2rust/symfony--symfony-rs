//! symfony-stopwatch's `StopwatchEvent` and `StopwatchPeriod` as PHP
//! objects: what the time collector's data holds, what `serialize()`
//! writes of them in a stored profile, and the methods the profiler's
//! templates call. symfony-stopwatch has no PHP values.
//!
//! Upstream: none

use std::fmt;

use php2rs_compatibility_tools::value::ops::{to_float, to_int};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Thrown, Value};
use symfony_stopwatch::php::Number;
use symfony_stopwatch::{StopwatchEvent, StopwatchPeriod};

/// `StopwatchEvent::class`.
const EVENT: &str = "Symfony\\Component\\Stopwatch\\StopwatchEvent";
/// `StopwatchPeriod::class`.
const PERIOD: &str = "Symfony\\Component\\Stopwatch\\StopwatchPeriod";

/// `int|float` as a PHP value.
const fn number(number: Number) -> Value {
    match number {
        Number::Int(i) => Value::Int(i),
        Number::Float(f) => Value::Float(f),
    }
}

/// A PHP value as `int|float`.
fn to_number(value: &Value) -> Number {
    match value {
        Value::Int(i) => Number::Int(*i),
        value => Number::Float(to_float(value)),
    }
}

/// The key of the private property `name` of `class`.
fn private(class: &str, name: &str) -> Key {
    Key::from_bytes(format!("\0{class}\0{name}").as_bytes())
}

/// The private property `name` of an object of `class` that
/// `unserialize()` made without the class.
fn property(properties: &PhpArray, class: &str, name: &str) -> Value {
    properties
        .get(&private(class, name))
        .cloned()
        .unwrap_or_default()
}

/// Whether `object` is of `class`: by its class, or by the class name of a
/// `__PHP_Incomplete_Class`.
pub(super) fn is_of_class(object: &Object, properties: &PhpArray, class: &str) -> bool {
    properties
        .get(&Key::from("__PHP_Incomplete_Class_Name"))
        .and_then(Value::to_php_string)
        .map_or_else(
            || object.class().eq_ignore_ascii_case(class),
            |name| name.as_bytes().eq_ignore_ascii_case(class.as_bytes()),
        )
}

/// A `StopwatchEvent` as a PHP object.
#[derive(Clone)]
pub struct StopwatchEventObject(pub StopwatchEvent);

impl fmt::Debug for StopwatchEventObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("StopwatchEventObject")
            .field(&self.0)
            .finish()
    }
}

impl StopwatchEventObject {
    /// The event that a stored profile holds: this object, or the
    /// properties of its class.
    pub fn restore(value: &Value) -> Option<StopwatchEvent> {
        let object = value.as_object()?;
        if let Some(event) = object.downcast_ref::<Self>() {
            return Some(event.0.clone());
        }
        let properties = object.properties();
        if !is_of_class(object, &properties, EVENT) {
            return None;
        }
        let text = |name: &str| {
            property(&properties, EVENT, name)
                .to_php_string()
                .map_or_default(|s| s.to_string_lossy().into_owned())
        };
        let list = |name: &str| match property(&properties, EVENT, name) {
            Value::Array(list) => list,
            _ => PhpArray::new(),
        };
        Some(StopwatchEvent::restored(
            list("periods").values().filter_map(period).collect(),
            to_float(&property(&properties, EVENT, "origin")),
            &text("category"),
            list("started").values().map(to_float).collect(),
            &text("name"),
            property(&properties, EVENT, "morePrecision").is_truthy(),
        ))
    }
}

/// The `StopwatchPeriod` of a stored event.
fn period(value: &Value) -> Option<StopwatchPeriod> {
    let object = value.as_object()?;
    if let Some(period) = object.downcast_ref::<StopwatchPeriodObject>() {
        return Some(period.0.clone());
    }
    let properties = object.properties();
    is_of_class(object, &properties, PERIOD).then(|| {
        StopwatchPeriod::restored(
            to_number(&property(&properties, PERIOD, "start")),
            to_number(&property(&properties, PERIOD, "end")),
            to_int(&property(&properties, PERIOD, "memory")),
        )
    })
}

fn periods(event: &StopwatchEvent) -> Value {
    Value::Array(PhpArray::list(
        event
            .get_periods()
            .into_iter()
            .map(|period| Value::new_object(StopwatchPeriodObject(period))),
    ))
}

impl PhpObject for StopwatchEventObject {
    fn class(&self) -> &str {
        EVENT
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        for (name, value) in [
            ("periods", periods(&self.0)),
            ("origin", Value::Float(self.0.get_origin())),
            ("category", Value::from(self.0.get_category())),
            (
                "started",
                Value::Array(PhpArray::list(
                    self.0.started().into_iter().map(Value::Float),
                )),
            ),
            ("name", Value::from(self.0.get_name())),
            ("morePrecision", Value::Bool(self.0.has_more_precision())),
        ] {
            properties.insert(private(EVENT, name), value);
        }
        properties
    }

    fn methods(&self) -> Vec<String> {
        [
            "getCategory",
            "getOrigin",
            "isStarted",
            "getPeriods",
            "getLastPeriod",
            "getStartTime",
            "getEndTime",
            "getDuration",
            "getMemory",
            "getName",
        ]
        .map(str::to_owned)
        .into()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getcategory" => Value::from(self.0.get_category()),
            "getorigin" => Value::Float(self.0.get_origin()),
            "isstarted" => Value::Bool(self.0.is_started()),
            "getperiods" => periods(&self.0),
            "getlastperiod" => self.0.get_last_period().map_or(Value::Null, |period| {
                Value::new_object(StopwatchPeriodObject(period))
            }),
            "getstarttime" => number(self.0.get_start_time()),
            "getendtime" => number(self.0.get_end_time()),
            "getduration" => number(self.0.get_duration()),
            "getmemory" => Value::Int(self.0.get_memory()),
            "getname" => Value::from(self.0.get_name()),
            _ => return None,
        }))
    }
}

/// A `StopwatchPeriod` as a PHP object.
#[derive(Debug, Clone)]
struct StopwatchPeriodObject(StopwatchPeriod);

impl PhpObject for StopwatchPeriodObject {
    fn class(&self) -> &str {
        PERIOD
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        for (name, value) in [
            ("start", number(self.0.get_start_time())),
            ("end", number(self.0.get_end_time())),
            ("memory", Value::Int(self.0.get_memory())),
        ] {
            properties.insert(private(PERIOD, name), value);
        }
        properties
    }

    fn methods(&self) -> Vec<String> {
        ["getStartTime", "getEndTime", "getDuration", "getMemory"]
            .map(str::to_owned)
            .into()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getstarttime" => number(self.0.get_start_time()),
            "getendtime" => number(self.0.get_end_time()),
            "getduration" => number(self.0.get_duration()),
            "getmemory" => Value::Int(self.0.get_memory()),
            _ => return None,
        }))
    }
}
