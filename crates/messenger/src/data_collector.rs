//! Port of `Symfony\Component\Messenger\DataCollector\MessengerDataCollector`
//! (feature `data-collector`): the profiler's view of the messages that
//! the registered [`TraceableMessageBus`]es traced, cloned for the dumper
//! as late as possible and ordered by call time.
//!
//! An exception is cloned as an object of its class with its message and
//! code: the dumper has no `ExceptionCaster` for the rest.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger DataCollector/MessengerDataCollector.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{
    Key, Object, PhpArray, PhpObject, PhpString, Thrown, Value,
};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::{
    DataCollector, DataCollectorInterface, LateDataCollectorInterface,
};
use symfony_http_kernel::exception::Throwable as KernelThrowable;
use symfony_var_dumper::Data;
use symfony_var_dumper::caster::class_stub;

use crate::exception::Throwable;
use crate::stamp::Stamp;
use crate::traceable_message_bus::{DispatchedMessage, TraceableMessageBus};

/// `MessengerDataCollector`.
#[derive(Default, Clone)]
pub struct MessengerDataCollector {
    base: DataCollector,
    traceable_buses: Vec<(String, Arc<TraceableMessageBus>)>,
}

/// An exception as the cloner sees it: an object of its class with its
/// message and code.
#[derive(Debug)]
struct ExceptionObject {
    class: String,
    message: PhpString,
    code: Value,
}

impl ExceptionObject {
    fn of(exception: &Throwable) -> Object {
        Arc::new(Self {
            class: exception.class(),
            message: exception.message(),
            code: exception.code(),
        })
    }
}

impl PhpObject for ExceptionObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("\0*\0message", Value::String(self.message.clone()));
        properties.insert("\0*\0code", self.code.clone());
        properties
    }
}

fn stamps(stamps: &[Stamp]) -> Value {
    Value::Array(PhpArray::list(
        stamps
            .iter()
            .map(|stamp| Value::Object(Arc::clone(stamp) as Object)),
    ))
}

fn pairs(pairs: Vec<(&str, Value)>) -> Value {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(key, value);
    }
    Value::Array(array)
}

impl MessengerDataCollector {
    /// `MessengerDataCollector::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\DataCollector\\MessengerDataCollector";

    /// `new MessengerDataCollector()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// A collector made again from its `__serialize()` data (a profile
    /// read back from a storage).
    pub fn from_serialized(data: &PhpArray) -> Self {
        let mut collector = Self::new();
        collector.base.unserialize(data);
        collector
    }

    /// `registerBus($name, $bus)`.
    pub fn register_bus(&mut self, name: &str, bus: Arc<TraceableMessageBus>) {
        if let Some(entry) = self.traceable_buses.iter_mut().find(|(n, _)| n == name) {
            entry.1 = bus;
        } else {
            self.traceable_buses.push((name.to_owned(), bus));
        }
    }

    /// `collectMessage($busName, $tracedMessage)`.
    fn collect_message(bus_name: &str, traced_message: &DispatchedMessage) -> Value {
        let message = &traced_message.message;
        let caller = &traced_message.caller;

        let mut debug_representation = vec![
            ("bus", Value::from(bus_name)),
            ("stamps", stamps(&traced_message.stamps)),
            (
                "stamps_after_dispatch",
                stamps(&traced_message.stamps_after_dispatch),
            ),
            (
                "message",
                pairs(vec![
                    ("type", class_stub::new(message.class()).to_value()),
                    ("value", Value::Object(Arc::clone(message))),
                ]),
            ),
            (
                "caller",
                pairs(vec![
                    ("name", Value::from(caller.name.as_str())),
                    (
                        "file",
                        caller.file.as_deref().map_or(Value::Null, Value::from),
                    ),
                    (
                        "line",
                        caller
                            .line
                            .map_or(Value::Null, |line| Value::Int(line.into())),
                    ),
                ]),
            ),
        ];

        if let Some(exception) = &traced_message.exception {
            debug_representation.push((
                "exception",
                pairs(vec![
                    ("type", Value::from(exception.class())),
                    ("value", Value::Object(ExceptionObject::of(exception))),
                ]),
            ));
        }

        pairs(debug_representation)
    }

    fn data(&self) -> PhpArray {
        match &self.base.data {
            Value::Array(data) => data.clone(),
            _ => PhpArray::new(),
        }
    }

    /// `getExceptionsCount($bus)`.
    pub fn get_exceptions_count(&self, bus: Option<&str>) -> i64 {
        let count = self
            .get_messages(bus)
            .values()
            .filter(|message| {
                Data::from_value(message).is_some_and(|data| data.isset(&Key::from("exception")))
            })
            .count();
        i64::try_from(count).unwrap_or(i64::MAX)
    }

    /// `getMessages($bus)`: the clones, keyed as collected.
    pub fn get_messages(&self, bus: Option<&str>) -> PhpArray {
        let messages = match self.data().get(&Key::from("messages")) {
            Some(Value::Array(messages)) => messages.clone(),
            _ => PhpArray::new(),
        };
        let Some(bus) = bus else {
            return messages;
        };
        let mut filtered = PhpArray::new();
        for (key, message) in messages.iter() {
            let same_bus = Data::from_value(message)
                .is_some_and(|data| data.get(&Key::from("bus")) == Value::from(bus));
            if same_bus {
                filtered.insert(key.clone(), message.clone());
            }
        }
        filtered
    }

    /// `getBuses()`.
    pub fn get_buses(&self) -> PhpArray {
        match self.data().get(&Key::from("buses")) {
            Some(Value::Array(buses)) => buses.clone(),
            _ => PhpArray::new(),
        }
    }
}

impl LateDataCollectorInterface for MessengerDataCollector {
    fn late_collect(&mut self) {
        let mut messages = Vec::new();
        for (bus_name, bus) in &self.traceable_buses {
            for message in bus.get_dispatched_messages() {
                // getCasters(): the parent's, without the default caster
                // truncating collectors data
                let debug_representation = self
                    .base
                    .clone_var_with(&Self::collect_message(bus_name, &message), Vec::new());
                messages.push((debug_representation, message.call_time));
            }
        }

        // Order by call time
        messages.sort_by(|a, b| a.1.total_cmp(&b.1));

        let buses = self
            .traceable_buses
            .iter()
            .map(|(name, _)| Value::from(name.as_str()))
            .collect::<Vec<_>>();
        // Keep the messages clones only
        let messages = messages
            .into_iter()
            .map(|(data, _)| data.to_value())
            .collect::<Vec<_>>();
        self.base.data = pairs(vec![
            ("messages", Value::Array(PhpArray::list(messages))),
            ("buses", Value::Array(PhpArray::list(buses))),
        ]);
    }
}

impl DataCollectorInterface for MessengerDataCollector {
    fn collect(
        &mut self,
        _request: &Request,
        _response: &Response,
        _exception: Option<&KernelThrowable>,
    ) {
        // Noop. Everything is collected live by the traceable buses & cloned as late as possible.
    }

    fn get_name(&self) -> String {
        "messenger".to_owned()
    }

    fn reset(&mut self) {
        self.base.data = Value::Array(PhpArray::new());
        for (_, traceable_bus) in &self.traceable_buses {
            traceable_bus.reset();
        }
    }
}

impl symfony_http_kernel::profiler::collector::ProfiledCollector for MessengerDataCollector {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn template_methods(&self) -> Vec<&'static str> {
        vec!["getExceptionsCount", "getMessages", "getBuses"]
    }

    fn call_template_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<Result<Value, Thrown>> {
        let bus = arguments.first().filter(|bus| !bus.is_null());
        let bus = bus
            .and_then(Value::to_php_string)
            .map(|bus| bus.to_string_lossy().into_owned());
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getexceptionscount" => Value::Int(self.get_exceptions_count(bus.as_deref())),
            "getmessages" => Value::Array(self.get_messages(bus.as_deref())),
            "getbuses" => Value::Array(self.get_buses()),
            _ => return None,
        }))
    }

    fn serialize(&self) -> PhpArray {
        self.base.serialize()
    }

    fn clone_collector(
        &self,
    ) -> Box<dyn symfony_http_kernel::profiler::collector::ProfiledCollector> {
        Box::new(self.clone())
    }

    fn late_collect(&mut self) -> bool {
        LateDataCollectorInterface::late_collect(self);
        true
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}
