//! Port of Symfony\Component\Serializer\DataCollector\SerializerDataCollector.php:
//! what the traceable serializer, normalizers and encoders report during
//! a request, formatted for the profiler on kernel terminate.
//!
//! The `collect*()` methods take `&self` (the traceable objects share the
//! collector, as PHP shares an object handle); they are the methods of
//! [`TraceCollector`], which tests implement where upstream's tests mock
//! the collector. `getMethodLocation()` gives `false` for `file` and
//! `line`: a ported class has no PHP source file, as PHP's reflection
//! answers for an internal class.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer DataCollector/SerializerDataCollector.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::{
    DataCollector, DataCollectorInterface, LateDataCollectorInterface,
};
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::profiler::ProfiledCollector;
use symfony_http_kernel::profiler::collector::string_argument;
use symfony_http_kernel::template_getters;

use crate::Context;
use crate::debug::DEBUG_TRACE_ID;
use crate::php::ArrayExt as _;

/// The methods of `DATA_TEMPLATE`, in its order.
const METHODS: [&str; 6] = [
    "serialize",
    "deserialize",
    "normalize",
    "denormalize",
    "encode",
    "decode",
];

/// `DATA_TEMPLATE`.
fn data_template() -> PhpArray {
    let mut template = PhpArray::new();
    for method in METHODS {
        template.insert(method, Value::Array(PhpArray::new()));
    }
    template
}

/// What the traceable objects report: the `collect*()` methods of
/// `SerializerDataCollector`.
pub trait TraceCollector: Send + Sync {
    /// `collectSerialize(...)`.
    #[expect(clippy::too_many_arguments, reason = "upstream's signature")]
    fn collect_serialize(
        &self,
        trace_id: &str,
        data: &Value,
        format: &str,
        context: &Context,
        time: f64,
        caller: &PhpArray,
        name: &str,
    );

    /// `collectDeserialize(...)`.
    #[expect(clippy::too_many_arguments, reason = "upstream's signature")]
    fn collect_deserialize(
        &self,
        trace_id: &str,
        data: &Value,
        ty: &str,
        format: &str,
        context: &Context,
        time: f64,
        caller: &PhpArray,
        name: &str,
    );

    /// `collectNormalize(...)`.
    #[expect(clippy::too_many_arguments, reason = "upstream's signature")]
    fn collect_normalize(
        &self,
        trace_id: &str,
        data: &Value,
        format: Option<&str>,
        context: &Context,
        time: f64,
        caller: &PhpArray,
        name: &str,
    );

    /// `collectDenormalize(...)`.
    #[expect(clippy::too_many_arguments, reason = "upstream's signature")]
    fn collect_denormalize(
        &self,
        trace_id: &str,
        data: &Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
        time: f64,
        caller: &PhpArray,
        name: &str,
    );

    /// `collectEncode(...)`.
    #[expect(clippy::too_many_arguments, reason = "upstream's signature")]
    fn collect_encode(
        &self,
        trace_id: &str,
        data: &Value,
        format: Option<&str>,
        context: &Context,
        time: f64,
        caller: &PhpArray,
        name: &str,
    );

    /// `collectDecode(...)`.
    #[expect(clippy::too_many_arguments, reason = "upstream's signature")]
    fn collect_decode(
        &self,
        trace_id: &str,
        data: &Value,
        format: Option<&str>,
        context: &Context,
        time: f64,
        caller: &PhpArray,
        name: &str,
    );

    /// `collectNormalization($traceId, $normalizer, $time, $name)`.
    fn collect_normalization(&self, trace_id: &str, normalizer: &str, time: f64, name: &str);

    /// `collectDenormalization($traceId, $normalizer, $time, $name)`.
    fn collect_denormalization(&self, trace_id: &str, normalizer: &str, time: f64, name: &str);

    /// `collectEncoding($traceId, $encoder, $time, $name)`.
    fn collect_encoding(&self, trace_id: &str, encoder: &str, time: f64, name: &str);

    /// `collectDecoding($traceId, $encoder, $time, $name)`.
    fn collect_decoding(&self, trace_id: &str, encoder: &str, time: f64, name: &str);
}

#[derive(Default, Clone)]
struct State {
    base: DataCollector,
    /// `$dataGroupedByName`, `None` when unset.
    data_grouped_by_name: Option<PhpArray>,
    /// `$collected`: trace id => what was collected for it.
    collected: PhpArray,
}

/// `SerializerDataCollector`.
#[derive(Default)]
pub struct SerializerDataCollector {
    state: Mutex<State>,
}

impl std::fmt::Debug for SerializerDataCollector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SerializerDataCollector")
            .finish_non_exhaustive()
    }
}

fn format_value(format: Option<&str>) -> Value {
    format.map_or(Value::Null, Value::from)
}

fn array_of(value: Option<&Value>) -> PhpArray {
    match value {
        Some(Value::Array(array)) => array.clone(),
        _ => PhpArray::new(),
    }
}

fn float_of(value: Option<&Value>) -> f64 {
    match value {
        Some(Value::Float(f)) => *f,
        #[expect(clippy::cast_precision_loss, reason = "PHP's int to float")]
        Some(Value::Int(i)) => *i as f64,
        _ => 0.0,
    }
}

fn string_of(value: Option<&Value>) -> String {
    value
        .and_then(Value::to_php_string)
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// `getMethodLocation($class, $method)`: the short name of the class;
/// `false` for its file and line (see the module documentation).
fn method_location(class: &str) -> PhpArray {
    let short = class.rsplit('\\').next().unwrap_or(class);
    let mut location = PhpArray::new();
    location.insert("class", Value::from(short));
    location.insert("file", Value::Bool(false));
    location.insert("line", Value::Bool(false));
    location
}

/// `$a + $b`: the entries of `b` whose keys `a` lacks are added.
fn union(mut a: PhpArray, b: &PhpArray) -> PhpArray {
    for (key, value) in b.iter() {
        if a.get(key).is_none() {
            a.insert(key.clone(), value.clone());
        }
    }
    a
}

impl State {
    /// `$this->collected[$traceId] = array_merge($this->collected[$traceId]
    /// ?? [], $entries, ['method' => $method])`.
    fn merge(&mut self, trace_id: &str, entries: Vec<(&str, Value)>, method: &str) {
        let key = Key::from(trace_id);
        let mut collected = array_of(self.collected.get(&key));
        for (name, value) in entries {
            collected.insert(name, value);
        }
        collected.insert("method", Value::from(method));
        self.collected.insert(key, Value::Array(collected));
    }

    /// `collectNestedCall($this->collected[$traceId][$list], $class,
    /// $method, $time)`: aggregates the calls per class, except the last
    /// one.
    ///
    /// Nested calls end before the call that wraps them, so the last call
    /// is the outermost one.
    fn collect_nested_call(
        &mut self,
        (trace_id, list): (&str, &str),
        class: &str,
        method: &str,
        time: f64,
    ) {
        let key = Key::from(trace_id);
        let mut collected = array_of(self.collected.get(&key));
        let mut calls = array_of(collected.get_str(list));
        if let Some(outermost) = calls.get_str("last") {
            let outermost = array_of(Some(outermost));
            let last_class = Key::from(string_of(outermost.get(&Key::Int(0))).as_str());
            let mut nested = array_of(calls.get_str("nested"));
            let mut entry = array_of(nested.get(&last_class));
            if entry.is_empty() {
                entry.insert("time", Value::Float(0.0));
                entry.insert("calls", Value::Int(0));
                entry.insert(
                    "method",
                    outermost.get(&Key::Int(1)).cloned().unwrap_or(Value::Null),
                );
            }
            let time = float_of(entry.get_str("time")) + float_of(outermost.get(&Key::Int(2)));
            entry.insert("time", Value::Float(time));
            let count = match entry.get_str("calls") {
                Some(Value::Int(count)) => *count,
                _ => 0,
            };
            entry.insert("calls", Value::Int(count + 1));
            nested.insert(last_class, Value::Array(entry));
            calls.insert("nested", Value::Array(nested));
        }
        calls.insert(
            "last",
            Value::Array(PhpArray::list([
                Value::from(class),
                Value::from(method),
                Value::Float(time),
            ])),
        );
        collected.insert(list, Value::Array(calls));
        self.collected.insert(key, Value::Array(collected));
    }

    fn data(&self) -> PhpArray {
        array_of(Some(&self.base.data))
    }

    /// `getDataGroupedByName()`.
    fn grouped_by_name(&mut self) -> PhpArray {
        if let Some(grouped) = &self.data_grouped_by_name {
            return grouped.clone();
        }
        let mut grouped = PhpArray::new();
        for (method, items) in self.data().iter() {
            for item in array_of(Some(items)).values() {
                let name = Key::from(string_of(array_of(Some(item)).get_str("name")).as_str());
                let mut by_method = match grouped.get(&name) {
                    Some(Value::Array(existing)) => existing.clone(),
                    _ => data_template(),
                };
                let mut list = array_of(by_method.get(method));
                let _ = list.push(item.clone());
                by_method.insert(method.clone(), Value::Array(list));
                grouped.insert(name, Value::Array(by_method));
            }
        }
        self.data_grouped_by_name = Some(grouped.clone());
        grouped
    }

    /// `getNestedCalls($calls)` under `main_key` (the last call) and
    /// `list` (the others, by class).
    fn calls(data: &mut PhpArray, collected: &PhpArray, list: &str, main_key: &str) {
        let Some(Value::Array(calls)) = collected.get_str(list) else {
            return;
        };
        let outermost = array_of(calls.get_str("last"));
        let mut main = PhpArray::new();
        main.insert(
            "time",
            outermost.get(&Key::Int(2)).cloned().unwrap_or(Value::Null),
        );
        let class = string_of(outermost.get(&Key::Int(0)));
        data.insert(
            main_key,
            Value::Array(union(main, &method_location(&class))),
        );

        let mut nested = PhpArray::new();
        for (class, call) in array_of(calls.get_str("nested")).iter() {
            let call = array_of(Some(call));
            let mut entry = PhpArray::new();
            for key in ["time", "calls"] {
                entry.insert(key, call.get_str(key).cloned().unwrap_or(Value::Null));
            }
            let location = method_location(&string_of(Some(&class.to_value())));
            nested.insert(class.clone(), Value::Array(union(entry, &location)));
        }
        data.insert(list, Value::Array(nested));
    }
}

impl SerializerDataCollector {
    /// `new SerializerDataCollector()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// The collector `unserialize()` gives from its `__serialize()` data.
    pub fn from_serialized(data: &PhpArray) -> Self {
        let collector = Self::new();
        collector.state().base.unserialize(data);
        collector
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `getData($name)`: the data of all calls, or of the serializer
    /// named `name`.
    ///
    /// # Panics
    ///
    /// For a name no call had ("Undefined array key" in PHP).
    pub fn get_data(&self, name: Option<&str>) -> PhpArray {
        let mut state = self.state();
        match name {
            None => state.data(),
            Some(name) => match state.grouped_by_name().get_str(name) {
                Some(Value::Array(data)) => data.clone(),
                _ => panic!("Undefined array key \"{name}\""),
            },
        }
    }

    /// `getHandledCount($name)`.
    pub fn get_handled_count(&self, name: Option<&str>) -> usize {
        self.get_data(name)
            .values()
            .map(|items| array_of(Some(items)).len())
            .sum()
    }

    /// `getTotalTime()`.
    pub fn get_total_time(&self) -> f64 {
        let mut total = 0.0;
        let data = self.state().data();
        for handled in data.values() {
            for item in array_of(Some(handled)).values() {
                total += float_of(array_of(Some(item)).get_str("time"));
            }
        }
        total
    }

    /// `getSerializerNames()`.
    pub fn get_serializer_names(&self) -> Vec<String> {
        self.state()
            .grouped_by_name()
            .keys()
            .map(|key| String::from_utf8_lossy(&key.bytes()).into_owned())
            .collect()
    }

    fn collect_call(&self, trace_id: &str, entries: Vec<(&str, Value)>, method: &str) {
        self.state().merge(trace_id, entries, method);
    }
}

/// `unset($context[TraceableSerializer::DEBUG_TRACE_ID])`.
fn without_trace_id(context: &Context) -> Value {
    let mut context = context.clone();
    context.remove(&Key::from(DEBUG_TRACE_ID));
    Value::Array(context)
}

impl TraceCollector for SerializerDataCollector {
    fn collect_serialize(
        &self,
        trace_id: &str,
        data: &Value,
        format: &str,
        context: &Context,
        time: f64,
        caller: &PhpArray,
        name: &str,
    ) {
        self.collect_call(
            trace_id,
            vec![
                ("data", data.clone()),
                ("format", Value::from(format)),
                ("context", without_trace_id(context)),
                ("time", Value::Float(time)),
                ("caller", Value::Array(caller.clone())),
                ("name", Value::from(name)),
            ],
            "serialize",
        );
    }

    fn collect_deserialize(
        &self,
        trace_id: &str,
        data: &Value,
        ty: &str,
        format: &str,
        context: &Context,
        time: f64,
        caller: &PhpArray,
        name: &str,
    ) {
        self.collect_call(
            trace_id,
            vec![
                ("data", data.clone()),
                ("format", Value::from(format)),
                ("type", Value::from(ty)),
                ("context", without_trace_id(context)),
                ("time", Value::Float(time)),
                ("caller", Value::Array(caller.clone())),
                ("name", Value::from(name)),
            ],
            "deserialize",
        );
    }

    fn collect_normalize(
        &self,
        trace_id: &str,
        data: &Value,
        format: Option<&str>,
        context: &Context,
        time: f64,
        caller: &PhpArray,
        name: &str,
    ) {
        self.collect_call(
            trace_id,
            vec![
                ("data", data.clone()),
                ("format", format_value(format)),
                ("context", without_trace_id(context)),
                ("time", Value::Float(time)),
                ("caller", Value::Array(caller.clone())),
                ("name", Value::from(name)),
            ],
            "normalize",
        );
    }

    fn collect_denormalize(
        &self,
        trace_id: &str,
        data: &Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
        time: f64,
        caller: &PhpArray,
        name: &str,
    ) {
        self.collect_call(
            trace_id,
            vec![
                ("data", data.clone()),
                ("format", format_value(format)),
                ("type", Value::from(ty)),
                ("context", without_trace_id(context)),
                ("time", Value::Float(time)),
                ("caller", Value::Array(caller.clone())),
                ("name", Value::from(name)),
            ],
            "denormalize",
        );
    }

    fn collect_encode(
        &self,
        trace_id: &str,
        data: &Value,
        format: Option<&str>,
        context: &Context,
        time: f64,
        caller: &PhpArray,
        name: &str,
    ) {
        self.collect_call(
            trace_id,
            vec![
                ("data", data.clone()),
                ("format", format_value(format)),
                ("context", without_trace_id(context)),
                ("time", Value::Float(time)),
                ("caller", Value::Array(caller.clone())),
                ("name", Value::from(name)),
            ],
            "encode",
        );
    }

    fn collect_decode(
        &self,
        trace_id: &str,
        data: &Value,
        format: Option<&str>,
        context: &Context,
        time: f64,
        caller: &PhpArray,
        name: &str,
    ) {
        self.collect_call(
            trace_id,
            vec![
                ("data", data.clone()),
                ("format", format_value(format)),
                ("context", without_trace_id(context)),
                ("time", Value::Float(time)),
                ("caller", Value::Array(caller.clone())),
                ("name", Value::from(name)),
            ],
            "decode",
        );
    }

    fn collect_normalization(&self, trace_id: &str, normalizer: &str, time: f64, name: &str) {
        let _ = name;
        self.state().collect_nested_call(
            (trace_id, "normalization"),
            normalizer,
            "normalize",
            time,
        );
    }

    fn collect_denormalization(&self, trace_id: &str, normalizer: &str, time: f64, name: &str) {
        let _ = name;
        self.state().collect_nested_call(
            (trace_id, "normalization"),
            normalizer,
            "denormalize",
            time,
        );
    }

    fn collect_encoding(&self, trace_id: &str, encoder: &str, time: f64, name: &str) {
        let _ = name;
        self.state()
            .collect_nested_call((trace_id, "encoding"), encoder, "encode", time);
    }

    fn collect_decoding(&self, trace_id: &str, encoder: &str, time: f64, name: &str) {
        let _ = name;
        self.state()
            .collect_nested_call((trace_id, "encoding"), encoder, "decode", time);
    }
}

impl DataCollectorInterface for SerializerDataCollector {
    fn collect(
        &mut self,
        _request: &Request,
        _response: &Response,
        _exception: Option<&Throwable>,
    ) {
        // Everything is collected during the request, and formatted on kernel terminate.
    }

    fn get_name(&self) -> String {
        "serializer".to_owned()
    }

    fn reset(&mut self) {
        self.reset_data();
    }
}

impl LateDataCollectorInterface for SerializerDataCollector {
    fn late_collect(&mut self) {
        self.late_collect_data();
    }
}

impl SerializerDataCollector {
    /// `reset()`, through the shared collector.
    fn reset_data(&self) {
        let mut state = self.state();
        state.base.data = Value::Array(PhpArray::new());
        state.data_grouped_by_name = None;
        state.collected = PhpArray::new();
    }

    /// `clone $collector`: a collector with a copy of this one's data.
    fn cloned(&self) -> Self {
        Self {
            state: Mutex::new(self.state().clone()),
        }
    }

    /// `__serialize()`: `DataCollector`'s `data`.
    fn serialize_data(&self) -> PhpArray {
        self.state().base.serialize()
    }

    /// `lateCollect()`, through the shared collector.
    fn late_collect_data(&self) {
        let mut state = self.state();
        let mut result = data_template();
        let collected = std::mem::take(&mut state.collected);
        for collected in collected.values() {
            let collected = array_of(Some(collected));
            // `isset($collected['data'])`
            let Some(data_value) = collected
                .get_str("data")
                .filter(|v| !matches!(v, Value::Null))
            else {
                continue;
            };
            let mut data = PhpArray::new();
            data.insert("data", Value::new_object(state.base.clone_var(data_value)));
            data.insert("dataType", Value::from(data_value.debug_type()));
            data.insert(
                "type",
                collected.get_str("type").cloned().unwrap_or(Value::Null),
            );
            data.insert(
                "format",
                collected.get_str("format").cloned().unwrap_or(Value::Null),
            );
            data.insert(
                "time",
                collected.get_str("time").cloned().unwrap_or(Value::Null),
            );
            let context = collected.get_str("context").cloned().unwrap_or(Value::Null);
            data.insert("context", Value::new_object(state.base.clone_var(&context)));
            data.insert("normalization", Value::Array(PhpArray::new()));
            data.insert("encoding", Value::Array(PhpArray::new()));
            data.insert(
                "caller",
                collected.get_str("caller").cloned().unwrap_or(Value::Null),
            );
            data.insert(
                "name",
                collected.get_str("name").cloned().unwrap_or(Value::Null),
            );

            State::calls(&mut data, &collected, "normalization", "normalizer");
            State::calls(&mut data, &collected, "encoding", "encoder");

            let method = string_of(collected.get_str("method"));
            let mut list = array_of(result.get_str(&method));
            let _ = list.push(Value::Array(data));
            result.insert(method.as_str(), Value::Array(list));
        }
        state.collected = collected;
        state.base.data = Value::Array(result);
        state.data_grouped_by_name = None;
    }
}

/// The collector as the profiler holds it (`Profiler::add()`): it
/// shares the [`SerializerDataCollector`] with the traceable serializer,
/// normalizers and encoders, as PHP shares the object.
#[derive(Debug, Clone)]
pub struct ProfiledSerializerDataCollector(pub Arc<SerializerDataCollector>);

impl DataCollectorInterface for ProfiledSerializerDataCollector {
    fn collect(&mut self, request: &Request, response: &Response, exception: Option<&Throwable>) {
        let _ = (request, response, exception);
        // Everything is collected during the request, and formatted on kernel terminate.
    }

    fn get_name(&self) -> String {
        "serializer".to_owned()
    }

    fn reset(&mut self) {
        self.0.reset_data();
    }
}

impl ProfiledCollector for ProfiledSerializerDataCollector {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Serializer\\DataCollector\\SerializerDataCollector"
    }

    template_getters! { self, arguments;
        "getHandledCount" => {
            let count = self.0.get_handled_count(string_argument(arguments, 0).as_deref());
            Value::Int(i64::try_from(count).unwrap_or(i64::MAX))
        },
        "getTotalTime" => Value::Float(self.0.get_total_time()),
        "getSerializerNames" => Value::Array(PhpArray::list(
            self.0.get_serializer_names().into_iter().map(Value::from),
        )),
        "getData" => Value::Array(self.0.get_data(string_argument(arguments, 0).as_deref())),
    }

    fn serialize(&self) -> PhpArray {
        self.0.serialize_data()
    }

    fn clone_collector(&self) -> Box<dyn ProfiledCollector> {
        Box::new(Self(Arc::new(self.0.cloned())))
    }

    fn late_collect(&mut self) -> bool {
        self.0.late_collect_data();
        true
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}
