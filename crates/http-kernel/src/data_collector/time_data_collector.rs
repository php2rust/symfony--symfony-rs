//! Port of Symfony\Component\HttpKernel\DataCollector\TimeDataCollector.php.
//!
//! The kernel is what gives the start time ([`StartTime`]); the events are
//! [`TimelineEvent`]s (`StopwatchEvent` is one), kept beside `$data`;
//! `serialize()` writes the `StopwatchEvent`s in the data, and a stored
//! profile's collector has them again.
//!
//! Upstream: symfony/http-kernel DataCollector/TimeDataCollector.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_stopwatch::{Stopwatch, StopwatchEvent};

use super::stopwatch_event_object::StopwatchEventObject;
use super::{DataCollector, DataCollectorInterface, LateDataCollectorInterface};
use crate::exception::Throwable;
use crate::profiler::ProfiledCollector;
use crate::template_getters;

/// The collector's class.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\DataCollector\\TimeDataCollector";

/// `KernelInterface::getStartTime()`.
pub trait StartTime: Send + Sync {
    fn get_start_time(&self) -> f64;
}

/// What the collector reads of a `StopwatchEvent`.
pub trait TimelineEvent: Send + Sync {
    fn ensure_stopped(&self);
    /// The origin in milliseconds.
    fn get_origin(&self) -> f64;
    /// The duration in milliseconds.
    fn get_duration(&self) -> f64;

    /// The event as a `StopwatchEvent`, for the templates and a stored
    /// profile.
    fn as_stopwatch_event(&self) -> Option<&StopwatchEvent> {
        None
    }
}

impl TimelineEvent for StopwatchEvent {
    fn ensure_stopped(&self) {
        Self::ensure_stopped(self);
    }

    fn get_origin(&self) -> f64 {
        Self::get_origin(self)
    }

    fn get_duration(&self) -> f64 {
        Self::get_duration(self).as_f64()
    }

    fn as_stopwatch_event(&self) -> Option<&StopwatchEvent> {
        Some(self)
    }
}

/// A shared event (PHP objects are handles).
pub type Event = Arc<dyn TimelineEvent>;

/// `TimeDataCollector`.
#[derive(Clone)]
pub struct TimeDataCollector {
    base: DataCollector,
    events: Vec<(Key, Event)>,
    kernel: Option<Arc<dyn StartTime>>,
    stopwatch: Option<Arc<Stopwatch>>,
}

impl std::fmt::Debug for TimeDataCollector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TimeDataCollector")
            .field("data", &self.base.data)
            .field("events", &self.events.len())
            .finish_non_exhaustive()
    }
}

fn initial_data() -> Value {
    let mut data = PhpArray::new();
    data.insert("events", Value::Array(PhpArray::new()));
    data.insert("stopwatch_installed", Value::Bool(false));
    data.insert("start_time", Value::Int(0));
    Value::Array(data)
}

impl TimeDataCollector {
    /// `new TimeDataCollector($kernel, $stopwatch)`.
    pub fn new(kernel: Option<Arc<dyn StartTime>>, stopwatch: Option<Arc<Stopwatch>>) -> Self {
        let mut base = DataCollector::new();
        base.data = initial_data();
        Self {
            base,
            events: Vec::new(),
            kernel,
            stopwatch,
        }
    }

    /// The collector made again from its `__serialize()` data.
    pub fn from_serialized(data: &PhpArray) -> Self {
        let mut collector = Self::new(None, None);
        collector.base.unserialize(data);
        if let Some(Value::Array(events)) = collector.data("events") {
            collector.events = events
                .iter()
                .filter_map(|(name, event)| {
                    let event = StopwatchEventObject::restore(event)?;
                    Some((name.clone(), Arc::new(event) as Event))
                })
                .collect();
        }
        collector
    }

    /// The events as PHP objects, by name.
    fn event_objects(&self) -> PhpArray {
        self.events
            .iter()
            .filter_map(|(name, event)| {
                let event = event.as_stopwatch_event()?.clone();
                Some((name.clone(), Value::new_object(StopwatchEventObject(event))))
            })
            .collect()
    }

    fn data(&self, key: &str) -> Option<Value> {
        match &self.base.data {
            Value::Array(data) => data.get(&Key::from(key)).cloned(),
            _ => None,
        }
    }

    /// `setEvents($events)`: each event is stopped.
    pub fn set_events(&mut self, events: Vec<(Key, Event)>) {
        for (_, event) in &events {
            event.ensure_stopped();
        }
        self.events = events;
    }

    /// `getEvents()`.
    pub fn get_events(&self) -> Vec<(Key, Event)> {
        self.events.clone()
    }

    fn section(&self) -> Option<&Event> {
        self.events
            .iter()
            .find(|(key, _)| *key == Key::from("__section__"))
            .map(|(_, event)| event)
    }

    /// `getDuration()`: the request elapsed time.
    pub fn get_duration(&self) -> f64 {
        let Some(last_event) = self.section() else {
            return 0.0;
        };
        last_event.get_origin() + last_event.get_duration() - self.get_start_time()
    }

    /// `getInitTime()`: the time spent until the request handling began.
    pub fn get_init_time(&self) -> f64 {
        let Some(section) = self.section() else {
            return 0.0;
        };
        section.get_origin() - self.get_start_time()
    }

    /// `getStartTime()`.
    pub fn get_start_time(&self) -> f64 {
        self.data("start_time").map_or(0.0, |v| {
            php2rs_compatibility_tools::value::numeric::float_cast(&v)
        })
    }

    /// `isStopwatchInstalled()`.
    pub fn is_stopwatch_installed(&self) -> bool {
        self.data("stopwatch_installed")
            .is_some_and(|v| v.is_truthy())
    }
}

impl DataCollectorInterface for TimeDataCollector {
    fn collect(&mut self, request: &Request, _response: &Response, _exception: Option<&Throwable>) {
        let start_time = match &self.kernel {
            Some(kernel) => Value::Float(kernel.get_start_time()),
            None => request.server().get("REQUEST_TIME_FLOAT", Value::Null),
        };
        let start_time = match start_time {
            Value::Int(i) => Value::Int(i.saturating_mul(1000)),
            Value::Null => Value::Int(0),
            Value::Bool(b) => Value::Int(i64::from(b) * 1000),
            other => Value::Float(
                php2rs_compatibility_tools::value::numeric::float_cast(&other) * 1000.0,
            ),
        };

        let mut data = PhpArray::new();
        data.insert(
            "token",
            request.attributes().get("_stopwatch_token", Value::Null),
        );
        data.insert("start_time", start_time);
        data.insert("events", Value::Array(PhpArray::new()));
        // class_exists(Stopwatch::class, false): the stopwatch crate is
        // always linked.
        data.insert("stopwatch_installed", Value::Bool(true));
        self.base.data = Value::Array(data);
        self.events.clear();
    }

    fn get_name(&self) -> String {
        "time".to_owned()
    }

    fn reset(&mut self) {
        self.base.data = initial_data();
        self.events.clear();

        if let Some(stopwatch) = &self.stopwatch {
            stopwatch.reset();
        }
    }
}

impl LateDataCollectorInterface for TimeDataCollector {
    fn late_collect(&mut self) {
        if let Some(stopwatch) = &self.stopwatch
            && let Some(Value::String(token)) = self.data("token")
        {
            let events = stopwatch
                .get_section_events(&String::from_utf8_lossy(token.as_bytes()))
                .into_iter()
                .map(|(name, event)| (Key::from(name.as_str()), Arc::new(event) as Event))
                .collect();
            self.set_events(events);
        }
        if let Value::Array(data) = &mut self.base.data {
            data.remove(&Key::from("token"));
        }
    }
}

impl ProfiledCollector for TimeDataCollector {
    fn class(&self) -> &str {
        CLASS
    }

    template_getters! { self, _arguments;
        "getEvents" => Value::Array(self.event_objects()),
        "getDuration" => Value::Float(self.get_duration()),
        "getInitTime" => Value::Float(self.get_init_time()),
        "getStartTime" => Value::Float(self.get_start_time()),
        "isStopwatchInstalled" => Value::Bool(self.is_stopwatch_installed()),
    }

    fn serialize(&self) -> PhpArray {
        let mut base = self.base.clone();
        if let Value::Array(data) = &mut base.data {
            data.insert("events", Value::Array(self.event_objects()));
        }
        base.serialize()
    }

    fn clone_collector(&self) -> Box<dyn ProfiledCollector> {
        Box::new(self.clone())
    }

    fn late_collect(&mut self) -> bool {
        LateDataCollectorInterface::late_collect(self);
        true
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
