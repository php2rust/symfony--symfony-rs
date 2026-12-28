//! Port of Symfony\Component\Cache\DataCollector\CacheDataCollector.php:
//! the calls each [`TraceableAdapter`] recorded, and statistics on them
//! (calls, time, reads, writes, deletes, hits, misses and the hit/read
//! ratio) per pool and in total.
//!
//! The data is PHP's array (`$this->data`), so the profiler sees the same
//! values: `time` is the integer `0` until a call adds its float
//! duration, `hit_read_ratio` is `round(..., 2)` or `null`. Each event is
//! a `TraceableAdapterEvent` object whose `end` and `result` are left out
//! while the call runs, as PHP leaves those typed properties
//! uninitialized. A pool is a [`TraceableInstance`], which the
//! `TraceableAdapter`s implement (and a test stub can).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache DataCollector/CacheDataCollector.php

use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Value};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::{
    DataCollector, DataCollectorInterface, LateDataCollectorInterface,
};
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::profiler::ProfiledCollector;
use symfony_http_kernel::template_getters;
use symfony_var_dumper::Data;

use crate::cache_item::microtime;
use crate::traceable_adapter::{TraceableAdapter, TraceableAdapterEvent, TraceableTagAwareAdapter};

/// `TraceableAdapterEvent::class`.
pub const EVENT_CLASS: &str = "Symfony\\Component\\Cache\\Adapter\\TraceableAdapterEvent";

/// What the collector asks of a `TraceableAdapter`.
pub trait TraceableInstance: Send + Sync {
    /// `getCalls()`.
    fn get_calls(&self) -> Vec<TraceableAdapterEvent>;

    /// `clearCalls()`.
    fn clear_calls(&self);

    /// `get_debug_type($instance->getPool())`.
    fn pool_debug_type(&self) -> String;
}

impl TraceableInstance for TraceableAdapter {
    fn get_calls(&self) -> Vec<TraceableAdapterEvent> {
        Self::get_calls(self)
    }

    fn clear_calls(&self) {
        Self::clear_calls(self);
    }

    fn pool_debug_type(&self) -> String {
        self.get_pool().debug_type()
    }
}

impl TraceableInstance for TraceableTagAwareAdapter {
    fn get_calls(&self) -> Vec<TraceableAdapterEvent> {
        TraceableAdapter::get_calls(self)
    }

    fn clear_calls(&self) {
        TraceableAdapter::clear_calls(self);
    }

    fn pool_debug_type(&self) -> String {
        self.get_pool().debug_type()
    }
}

/// `CacheDataCollector`.
#[derive(Clone)]
pub struct CacheDataCollector {
    base: DataCollector,
    /// `$this->instances`, by name.
    instances: Vec<(String, Arc<dyn TraceableInstance>)>,
}

impl std::fmt::Debug for CacheDataCollector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CacheDataCollector")
            .field(
                "instances",
                &self.instances.iter().map(|(n, _)| n).collect::<Vec<_>>(),
            )
            .finish_non_exhaustive()
    }
}

impl Default for CacheDataCollector {
    fn default() -> Self {
        Self::new()
    }
}

/// An event as PHP's object: the properties that are initialized.
fn event_value(event: &TraceableAdapterEvent) -> Value {
    let mut properties = PhpArray::new();
    properties.insert("name", Value::from(event.name.as_str()));
    properties.insert("start", Value::Float(event.start));
    if let Some(end) = event.end {
        properties.insert("end", Value::Float(end));
    }
    if !event.result.is_null() {
        properties.insert("result", event.result.clone());
    }
    properties.insert("hits", Value::Int(event.hits));
    properties.insert("misses", Value::Int(event.misses));
    properties.insert(
        "namespace",
        Value::String(PhpString::from(event.namespace.clone())),
    );
    Value::new_object(EventObject(properties))
}

/// The declared properties of `TraceableAdapterEvent`.
static EVENT_CLASS_INFO: LazyLock<ClassInfo> = LazyLock::new(|| {
    let typed = |name: &str, ty: &str| PropertyInfo::new(name).typed(ty);
    ClassInfo::new(EVENT_CLASS)
        .property(typed("name", "string"))
        .property(typed("start", "float"))
        .property(typed("end", "float"))
        .property(typed("result", "array|bool"))
        .property(typed("hits", "int").default_value(Value::Int(0)))
        .property(typed("misses", "int").default_value(Value::Int(0)))
        .property(typed("namespace", "string"))
});

/// A `TraceableAdapterEvent` as a PHP object: its initialized properties.
#[derive(Debug)]
struct EventObject(PhpArray);

impl PhpObject for EventObject {
    fn class(&self) -> &'static str {
        EVENT_CLASS
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&EVENT_CLASS_INFO)
    }

    fn properties(&self) -> PhpArray {
        self.0.clone()
    }
}

/// `$a + $b` on the int-or-float numbers of the statistics.
fn add(a: &Value, b: &Value) -> Value {
    match (a, b) {
        (Value::Int(a), Value::Int(b)) => Value::Int(a.saturating_add(*b)),
        _ => Value::Float(
            php2rs_compatibility_tools::value::ops::to_float(a)
                + php2rs_compatibility_tools::value::ops::to_float(b),
        ),
    }
}

fn int(statistics: &PhpArray, name: &str) -> i64 {
    statistics
        .get(&Key::from(name))
        .map_or(0, php2rs_compatibility_tools::value::ops::to_int)
}

fn increment(statistics: &mut PhpArray, name: &str, by: i64) {
    let value = int(statistics, name).saturating_add(by);
    statistics.insert(name, Value::Int(value));
}

/// The zeroed counters, in upstream's order.
fn zeroed() -> PhpArray {
    let mut statistics = PhpArray::new();
    for name in [
        "calls", "time", "reads", "writes", "deletes", "hits", "misses",
    ] {
        statistics.insert(name, Value::Int(0));
    }
    statistics
}

/// `$statistics['hit_read_ratio']`.
fn set_ratio(statistics: &mut PhpArray) {
    let reads = int(statistics, "reads");
    let ratio = if reads == 0 {
        Value::Null
    } else {
        #[expect(clippy::cast_precision_loss, reason = "PHP's int / int")]
        let ratio = 100.0 * int(statistics, "hits") as f64 / reads as f64;
        Value::Float(symfony_stopwatch::php::round(ratio, 2))
    };
    statistics.insert("hit_read_ratio", ratio);
}

impl CacheDataCollector {
    /// `CacheDataCollector::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Cache\\DataCollector\\CacheDataCollector";

    /// The collector `unserialize()` gives from its `__serialize()` data
    /// (no instances).
    pub fn from_serialized(data: &PhpArray) -> Self {
        let mut collector = Self::new();
        collector.base.unserialize(data);
        collector
    }

    /// `new CacheDataCollector()`.
    pub fn new() -> Self {
        Self {
            base: DataCollector::new(),
            instances: Vec::new(),
        }
    }

    /// `addInstance($name, $instance)`.
    pub fn add_instance(&mut self, name: &str, instance: Arc<dyn TraceableInstance>) {
        match self.instances.iter_mut().find(|(n, _)| n == name) {
            Some(slot) => slot.1 = instance,
            None => self.instances.push((name.to_owned(), instance)),
        }
    }

    fn section(&self, section: &str, name: &str) -> Value {
        let Value::Array(data) = &self.base.data else {
            return Value::Null;
        };
        match data.get(&Key::from(section)) {
            Some(Value::Array(section)) => section
                .get(&Key::from(name))
                .cloned()
                .unwrap_or(Value::Null),
            _ => Value::Null,
        }
    }

    fn array(value: Value) -> PhpArray {
        match value {
            Value::Array(array) => array,
            _ => PhpArray::new(),
        }
    }

    /// `getStatistics()`: by pool name.
    pub fn get_statistics(&self) -> PhpArray {
        Self::array(self.section("instances", "statistics"))
    }

    /// `getTotals()`.
    pub fn get_totals(&self) -> PhpArray {
        Self::array(self.section("total", "statistics"))
    }

    /// `getCalls()`: the events, once `lateCollect()` cloned them for the
    /// profiler.
    pub fn get_calls(&self) -> Option<Data> {
        Data::from_value(&self.section("instances", "calls")).cloned()
    }

    /// `getAdapters()`: the class of each pool.
    pub fn get_adapters(&self) -> PhpArray {
        Self::array(self.section("instances", "adapters"))
    }

    /// `calculateStatistics()`.
    fn calculate_statistics(calls: &[(String, Vec<TraceableAdapterEvent>)]) -> PhpArray {
        let mut all = PhpArray::new();
        for (name, calls) in calls {
            let mut statistics = zeroed();
            for call in calls {
                increment(&mut statistics, "calls", 1);
                let time = add(
                    statistics.get(&Key::from("time")).unwrap_or(&Value::Int(0)),
                    &Value::Float(call.end.unwrap_or_else(microtime) - call.start),
                );
                statistics.insert("time", time);
                match call.name.as_str() {
                    "get" => {
                        increment(&mut statistics, "reads", 1);
                        if call.hits != 0 {
                            increment(&mut statistics, "hits", 1);
                        } else {
                            increment(&mut statistics, "misses", 1);
                            increment(&mut statistics, "writes", 1);
                        }
                    }
                    "getItem" => {
                        increment(&mut statistics, "reads", 1);
                        if call.hits != 0 {
                            increment(&mut statistics, "hits", 1);
                        } else {
                            increment(&mut statistics, "misses", 1);
                        }
                    }
                    "getItems" => {
                        increment(
                            &mut statistics,
                            "reads",
                            call.hits.saturating_add(call.misses),
                        );
                        increment(&mut statistics, "hits", call.hits);
                        increment(&mut statistics, "misses", call.misses);
                    }
                    "hasItem" => {
                        increment(&mut statistics, "reads", 1);
                        if let Value::Array(results) = &call.result {
                            for (_, result) in results.iter() {
                                let counter = if result.is_truthy() { "hits" } else { "misses" };
                                increment(&mut statistics, counter, 1);
                            }
                        }
                    }
                    "save" | "saveDeferred" => increment(&mut statistics, "writes", 1),
                    "deleteItem" => increment(&mut statistics, "deletes", 1),
                    _ => {}
                }
            }
            set_ratio(&mut statistics);
            all.insert(Key::from_bytes(name.as_bytes()), Value::Array(statistics));
        }
        all
    }

    /// `calculateTotalStatistics()`.
    fn calculate_total_statistics(statistics: &PhpArray) -> PhpArray {
        let mut totals = zeroed();
        for (_, values) in statistics.iter() {
            let Value::Array(values) = values else {
                continue;
            };
            let keys: Vec<Key> = totals.iter().map(|(k, _)| k.clone()).collect();
            for key in keys {
                let sum = add(
                    totals.get(&key).unwrap_or(&Value::Int(0)),
                    values.get(&key).unwrap_or(&Value::Null),
                );
                totals.insert(key, sum);
            }
        }
        set_ratio(&mut totals);
        totals
    }
}

impl DataCollectorInterface for CacheDataCollector {
    fn collect(
        &mut self,
        _request: &Request,
        _response: &Response,
        _exception: Option<&Throwable>,
    ) {
        self.collect_calls();
    }

    fn get_name(&self) -> String {
        "cache".to_owned()
    }

    fn reset(&mut self) {
        self.base.data = Value::Array(PhpArray::new());
        for (_, instance) in &self.instances {
            instance.clear_calls();
        }
    }
}

impl LateDataCollectorInterface for CacheDataCollector {
    fn late_collect(&mut self) {
        self.collect_calls();
        let cloned = self
            .base
            .clone_var(&self.section("instances", "calls"))
            .to_value();
        if let Value::Array(data) = &mut self.base.data
            && let Some(Value::Array(instances)) = data.get(&Key::from("instances"))
        {
            let mut instances = instances.clone();
            instances.insert("calls", cloned);
            data.insert("instances", Value::Array(instances));
        }
    }
}

impl CacheDataCollector {
    /// `collectCalls()`: the calls are not cloned yet.
    fn collect_calls(&mut self) {
        let mut calls = Vec::new();
        let mut call_values = PhpArray::new();
        let mut adapters = PhpArray::new();
        for (name, instance) in &self.instances {
            let events = instance.get_calls();
            call_values.insert(
                Key::from_bytes(name.as_bytes()),
                Value::Array(
                    events
                        .iter()
                        .enumerate()
                        .map(|(i, e)| {
                            (
                                Key::Int(i64::try_from(i).unwrap_or(i64::MAX)),
                                event_value(e),
                            )
                        })
                        .collect(),
                ),
            );
            adapters.insert(
                Key::from_bytes(name.as_bytes()),
                Value::from(instance.pool_debug_type()),
            );
            calls.push((name.clone(), events));
        }

        let statistics = Self::calculate_statistics(&calls);
        let totals = Self::calculate_total_statistics(&statistics);

        let empty = || {
            let mut section = PhpArray::new();
            for name in ["calls", "adapters", "config", "options", "statistics"] {
                section.insert(name, Value::Array(PhpArray::new()));
            }
            section
        };
        let mut instances = empty();
        instances.insert("calls", Value::Array(call_values));
        instances.insert("adapters", Value::Array(adapters));
        instances.insert("statistics", Value::Array(statistics));
        let mut total = empty();
        total.insert("statistics", Value::Array(totals));

        let mut data = PhpArray::new();
        data.insert("instances", Value::Array(instances));
        data.insert("total", Value::Array(total));
        self.base.data = Value::Array(data);
    }
}

impl ProfiledCollector for CacheDataCollector {
    fn class(&self) -> &str {
        Self::CLASS
    }

    template_getters! { self, _arguments;
        "getStatistics" => Value::Array(self.get_statistics()),
        "getTotals" => Value::Array(self.get_totals()),
        "getCalls" => self.section("instances", "calls"),
        "getAdapters" => Value::Array(self.get_adapters()),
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

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}
