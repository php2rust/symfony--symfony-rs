//! Port of Symfony\Component\HttpKernel\DataCollector\EventDataCollector.php.
//!
//! The dispatchers are [`EventDispatcherEntry`]s: a `TraceableEventDispatcher`
//! (whose listeners are collected and which is a `ResetInterface`) or any
//! other dispatcher (skipped). A request is given to the dispatcher by its
//! identity, [`request_id`]. A listener's `stub` is the string the
//! event-dispatcher port keeps, not a `ClassStub` object.
//!
//! Upstream: symfony/http-kernel DataCollector/EventDataCollector.php

use std::any::Any;
use std::num::NonZeroU64;
use std::sync::Arc;

use php_value::{Key, PhpArray, Value};
use symfony_event_dispatcher::EventDispatcherInterface;
use symfony_event_dispatcher::debug::{
    ListenerInfo, RequestId, TraceableEventDispatcher as BaseTraceableEventDispatcher,
};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::response::Response;
use symfony_var_dumper::Data;

use super::{DataCollector, DataCollectorInterface, LateDataCollectorInterface};
use crate::exception::Throwable;
use crate::profiler::ProfiledCollector;
use crate::profiler::collector::string_argument;
use crate::template_getters;

/// The collector's class.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\DataCollector\\EventDataCollector";

/// A request as the `TraceableEventDispatcher` knows it: its identity
/// (the address of the object a handle shares).
pub fn request_id(request: &Request) -> Option<RequestId> {
    NonZeroU64::new(std::ptr::from_ref(request) as u64).map(RequestId)
}

/// What the collector reads from a `TraceableEventDispatcher`, whatever
/// dispatcher it wraps.
pub trait TraceableDispatcher: Send + Sync {
    /// `getCalledListeners($request)`.
    fn called_listeners(&self, request: Option<RequestId>) -> Vec<ListenerInfo>;

    /// `getNotCalledListeners($request)`.
    fn not_called_listeners(&self, request: Option<RequestId>) -> Vec<ListenerInfo>;

    /// `getOrphanedEvents($request)`.
    fn orphaned_events(&self, request: Option<RequestId>) -> Vec<String>;

    /// `reset()`.
    fn reset(&self);
}

impl<D: EventDispatcherInterface + 'static> TraceableDispatcher
    for BaseTraceableEventDispatcher<D>
{
    fn called_listeners(&self, request: Option<RequestId>) -> Vec<ListenerInfo> {
        self.get_called_listeners(request)
    }

    fn not_called_listeners(&self, request: Option<RequestId>) -> Vec<ListenerInfo> {
        self.get_not_called_listeners(request)
    }

    fn orphaned_events(&self, request: Option<RequestId>) -> Vec<String> {
        self.get_orphaned_events(request)
    }

    fn reset(&self) {
        Self::reset(self);
    }
}

/// One of the collector's dispatchers.
#[derive(Clone)]
pub enum EventDispatcherEntry {
    /// A `TraceableEventDispatcher`.
    Traceable(Arc<dyn TraceableDispatcher>),
    /// Another dispatcher, which `lateCollect()` skips.
    Other(Arc<dyn EventDispatcherInterface>),
}

impl std::fmt::Debug for EventDispatcherEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Traceable(_) => "TraceableEventDispatcher",
            Self::Other(_) => "EventDispatcherInterface",
        })
    }
}

/// The dispatchers of an iterable `$dispatchers` that is walked at each
/// use (a container's tagged iterator).
pub type LazyDispatchers = Arc<dyn Fn() -> Vec<(String, EventDispatcherEntry)> + Send + Sync>;

/// [`LazyDispatchers`] in a collector.
#[derive(Clone)]
struct Lazy(LazyDispatchers);

impl std::fmt::Debug for Lazy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("iterable")
    }
}

/// `EventDataCollector` (`@final`).
#[derive(Debug, Clone)]
pub struct EventDataCollector {
    base: DataCollector,
    dispatchers: Vec<(String, EventDispatcherEntry)>,
    lazy_dispatchers: Option<Lazy>,
    request_stack: Option<RequestStack>,
    current_request: Option<RequestHandle>,
    default_dispatcher: String,
}

impl Default for EventDataCollector {
    fn default() -> Self {
        Self::new(Vec::new(), None, None)
    }
}

impl EventDataCollector {
    /// `new EventDataCollector($dispatchers, $requestStack,
    /// $defaultDispatcher)`: `$dispatchers` by name; a single dispatcher is
    /// one named `$defaultDispatcher` (`'event_dispatcher'` when `None`).
    pub fn new(
        dispatchers: Vec<(String, EventDispatcherEntry)>,
        request_stack: Option<RequestStack>,
        default_dispatcher: Option<&str>,
    ) -> Self {
        Self {
            base: DataCollector::new(),
            dispatchers,
            lazy_dispatchers: None,
            request_stack,
            current_request: None,
            default_dispatcher: default_dispatcher.unwrap_or("event_dispatcher").to_owned(),
        }
    }

    /// `new EventDataCollector($dispatchers, $requestStack)` for an
    /// iterable `$dispatchers` that `dispatchers` walks at each use.
    pub fn with_lazy_dispatchers(
        dispatchers: LazyDispatchers,
        request_stack: Option<RequestStack>,
    ) -> Self {
        Self {
            lazy_dispatchers: Some(Lazy(dispatchers)),
            ..Self::new(Vec::new(), request_stack, None)
        }
    }

    /// The dispatchers by name.
    fn dispatchers(&self) -> Vec<(String, EventDispatcherEntry)> {
        self.lazy_dispatchers
            .as_ref()
            .map_or_else(|| self.dispatchers.clone(), |lazy| (lazy.0)())
    }

    /// `new EventDataCollector($dispatcher, ...)` for one dispatcher.
    pub fn with_dispatcher(
        dispatcher: EventDispatcherEntry,
        request_stack: Option<RequestStack>,
        default_dispatcher: Option<&str>,
    ) -> Self {
        let name = default_dispatcher.unwrap_or("event_dispatcher").to_owned();
        Self::new(vec![(name, dispatcher)], request_stack, default_dispatcher)
    }

    /// The collector made again from its `__serialize()` data (only its
    /// data is serialized: no dispatchers, the default name).
    pub fn from_serialized(data: &PhpArray) -> Self {
        let mut collector = Self::default();
        collector.base.unserialize(data);
        collector
    }

    /// `collect()` on the request's handle: the current request is kept
    /// when it is not the main one.
    pub fn collect_request(&mut self, request: &RequestHandle) {
        self.current_request = match &self.request_stack {
            Some(stack)
                if !stack
                    .get_main_request()
                    .is_some_and(|main| main.same(request)) =>
            {
                Some(request.clone())
            }
            _ => None,
        };
        self.base.data = Value::Array(PhpArray::new());
    }

    /// `getData()`.
    pub fn get_data(&self) -> &Value {
        &self.base.data
    }

    fn set(&mut self, dispatcher: Option<&str>, key: &str, value: Value) {
        let name = dispatcher.unwrap_or(&self.default_dispatcher).to_owned();
        if !matches!(self.base.data, Value::Array(_)) {
            self.base.data = Value::Array(PhpArray::new());
        }
        if let Value::Array(data) = &mut self.base.data {
            let mut entry = match data.get(&Key::from(name.as_str())) {
                Some(Value::Array(entry)) => entry.clone(),
                _ => PhpArray::new(),
            };
            entry.insert(key, value);
            data.insert(name.as_str(), Value::Array(entry));
        }
    }

    fn get(&self, dispatcher: Option<&str>, key: &str) -> Value {
        let name = Key::from(dispatcher.unwrap_or(&self.default_dispatcher));
        let key = Key::from(key);
        let entry = match &self.base.data {
            Value::Array(data) => data.get(&name).cloned(),
            other => Data::from_value(other)
                .filter(|d| d.isset(&name))
                .map(|d| d.get(&name)),
        };
        let value = match entry {
            Some(Value::Array(entry)) => entry.get(&key).cloned(),
            Some(other) => Data::from_value(&other)
                .filter(|d| d.isset(&key))
                .map(|d| d.get(&key)),
            None => None,
        };
        value
            .filter(|v| !v.is_null())
            .unwrap_or_else(|| Value::Array(PhpArray::new()))
    }

    /// `setCalledListeners($listeners, $dispatcher)`.
    pub fn set_called_listeners(&mut self, listeners: PhpArray, dispatcher: Option<&str>) {
        self.set(dispatcher, "called_listeners", Value::Array(listeners));
    }

    /// `getCalledListeners($dispatcher)`: an array, or a `Data` after
    /// `lateCollect()`.
    pub fn get_called_listeners(&self, dispatcher: Option<&str>) -> Value {
        self.get(dispatcher, "called_listeners")
    }

    /// `setNotCalledListeners($listeners, $dispatcher)`.
    pub fn set_not_called_listeners(&mut self, listeners: PhpArray, dispatcher: Option<&str>) {
        self.set(dispatcher, "not_called_listeners", Value::Array(listeners));
    }

    /// `getNotCalledListeners($dispatcher)`.
    pub fn get_not_called_listeners(&self, dispatcher: Option<&str>) -> Value {
        self.get(dispatcher, "not_called_listeners")
    }

    /// `setOrphanedEvents($events, $dispatcher)`.
    pub fn set_orphaned_events(&mut self, events: PhpArray, dispatcher: Option<&str>) {
        self.set(dispatcher, "orphaned_events", Value::Array(events));
    }

    /// `getOrphanedEvents($dispatcher)`.
    pub fn get_orphaned_events(&self, dispatcher: Option<&str>) -> Value {
        self.get(dispatcher, "orphaned_events")
    }
}

/// A listener's `getInfo()` array.
fn listeners(infos: Vec<ListenerInfo>) -> PhpArray {
    PhpArray::list(infos.into_iter().map(|info| {
        let mut array = PhpArray::new();
        array.insert("event", Value::from(info.event));
        array.insert("priority", info.priority.map_or(Value::Null, Value::Int));
        array.insert("pretty", Value::from(info.pretty));
        array.insert("stub", Value::from(info.stub));
        Value::Array(array)
    }))
}

impl DataCollectorInterface for EventDataCollector {
    /// `collect()` without the request's handle: the request is taken as
    /// the main one.
    fn collect(
        &mut self,
        _request: &Request,
        _response: &Response,
        _exception: Option<&Throwable>,
    ) {
        self.current_request = None;
        self.base.data = Value::Array(PhpArray::new());
    }

    fn collect_handle(
        &mut self,
        request: &RequestHandle,
        _response: &mut Response,
        _exception: Option<&Throwable>,
    ) {
        self.collect_request(request);
    }

    fn get_name(&self) -> String {
        "events".to_owned()
    }

    fn reset(&mut self) {
        self.base.reset();
        self.current_request = None;

        for (_, dispatcher) in &self.dispatchers() {
            if let EventDispatcherEntry::Traceable(dispatcher) = dispatcher {
                dispatcher.reset();
            }
        }
    }
}

impl LateDataCollectorInterface for EventDataCollector {
    fn late_collect(&mut self) {
        let request = self
            .current_request
            .as_ref()
            .and_then(|request| request.with(request_id));
        for (name, dispatcher) in self.dispatchers() {
            let EventDispatcherEntry::Traceable(dispatcher) = dispatcher else {
                continue;
            };

            self.set_called_listeners(listeners(dispatcher.called_listeners(request)), Some(&name));
            self.set_not_called_listeners(
                listeners(dispatcher.not_called_listeners(request)),
                Some(&name),
            );
            let orphaned = dispatcher.orphaned_events(request);
            self.set_orphaned_events(
                PhpArray::list(orphaned.into_iter().map(Value::from)),
                Some(&name),
            );
        }

        let data = self.base.data.clone();
        self.base.data = self.base.clone_var(&data).to_value();
        self.current_request = None;
    }
}

impl ProfiledCollector for EventDataCollector {
    fn class(&self) -> &str {
        CLASS
    }

    template_getters! { self, arguments;
        "getData" => self.get_data().clone(),
        "getCalledListeners" => {
            self.get_called_listeners(string_argument(arguments, 0).as_deref())
        },
        "getNotCalledListeners" => {
            self.get_not_called_listeners(string_argument(arguments, 0).as_deref())
        },
        "getOrphanedEvents" => {
            self.get_orphaned_events(string_argument(arguments, 0).as_deref())
        },
    }

    fn serialize(&self) -> PhpArray {
        self.base.serialize()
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
