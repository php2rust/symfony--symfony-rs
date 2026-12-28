//! Port of
//! Symfony\Component\KeyManagement\DataCollector\KeyManagementDataCollector.php
//! (feature `data-collector`): what the debug decorators recorded during a
//! request.
//!
//! Only metadata is collected: the key of an operation, the number of
//! bytes in and out, the time. No plaintext, no ciphertext, no data key,
//! and of the AAD only whether there was one.
//!
//! Each call is added at once to three groupings (by caller, by key and by
//! service), so the size of what is held depends on the number of call
//! sites and keys, not on the number of payloads.
//!
//! The time of a group is a union, not a sum: an envelope call contains
//! the calls to the store and to the KMS that it makes.
//!
//! A clone of the collector shares what it records: a decorator has one,
//! and the profiler another.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/key-management DataCollector/KeyManagementDataCollector.php

use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::url::bin2hex;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::{
    DataCollector, DataCollectorInterface, LateDataCollectorInterface,
};
use symfony_http_kernel::exception::Throwable as KernelThrowable;
use symfony_http_kernel::profiler::ProfiledCollector;
use symfony_http_kernel::template_getters;

/// The layer of the component that a call went to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    Kms,
    Envelope,
    Store,
}

impl Layer {
    /// `LAYER_KMS`, `LAYER_ENVELOPE` or `LAYER_STORE`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Kms => "kms",
            Self::Envelope => "envelope",
            Self::Store => "store",
        }
    }
}

/// Where the application made a call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caller {
    /// The last part of the file name.
    pub name: String,
    pub file: String,
    pub line: u32,
}

/// One call of one decorator: the array given to `collectCall()`.
#[derive(Debug, Clone)]
#[expect(clippy::struct_excessive_bools, reason = "the fields of PHP's array")]
pub struct Call {
    pub layer: Layer,
    pub operation: &'static str,
    /// The name that the decorated service is configured under.
    pub service: PhpString,
    /// The class of the decorated object.
    pub backend: Option<String>,
    /// The master key or the scope.
    pub key: Option<PhpString>,
    /// The reference of the stored data key.
    pub reference: Option<PhpString>,
    /// Whether the envelope refers to a stored data key (`'stored' ===
    /// $format`).
    pub stored: bool,
    /// Whether there was associated data.
    pub aad: bool,
    pub bytes_in: Option<usize>,
    pub bytes_out: Option<usize>,
    pub start: f64,
    pub time: f64,
    pub error: Option<Thrown>,
    pub caller: Option<Caller>,
}

/// A call after `identify()` and `originOf()`.
#[expect(clippy::struct_excessive_bools, reason = "the fields of PHP's array")]
struct Seen<'a> {
    call: &'a Call,
    label: PhpString,
    kind: &'static str,
    core: bool,
    outermost: bool,
}

/// `TOTALS['layers']`.
#[derive(Debug, Clone, Copy, Default)]
struct Layers {
    kms: i64,
    envelope: i64,
    store: i64,
}

impl Layers {
    fn add(&mut self, layer: Layer) {
        *match layer {
            Layer::Kms => &mut self.kms,
            Layer::Envelope => &mut self.envelope,
            Layer::Store => &mut self.store,
        } += 1;
    }

    fn to_value(self) -> Value {
        pairs([
            ("kms", Value::Int(self.kms)),
            ("envelope", Value::Int(self.envelope)),
            ("store", Value::Int(self.store)),
        ])
    }
}

/// `TOTALS['origins']`.
#[derive(Debug, Clone, Copy, Default)]
struct Origins {
    core: i64,
    bridge: i64,
}

impl Origins {
    fn add(&mut self, core: bool) {
        *if core {
            &mut self.core
        } else {
            &mut self.bridge
        } += 1;
    }

    fn to_value(self) -> Value {
        pairs([
            ("core", Value::Int(self.core)),
            ("bridge", Value::Int(self.bridge)),
        ])
    }
}

/// `newGroup()`.
#[derive(Debug, Clone, Default)]
struct Group {
    ops: i64,
    layers: Layers,
    operations: Vec<(&'static str, i64)>,
    origins: Origins,
    bytes_in: i64,
    bytes_out: i64,
    time: f64,
    kms_time: f64,
    errors: i64,
    error: Option<Thrown>,
    /// The start and the end of the calls that one in progress can contain.
    segments: Vec<(f64, f64)>,
    /// What this kind of group has before the fields of all groups.
    of: Of,
}

#[derive(Debug, Clone, Default)]
enum Of {
    #[default]
    Nothing,
    Caller {
        caller: Option<Caller>,
        /// A set: the array has a label as key.
        keys: PhpArray,
    },
    Key {
        kind: &'static str,
        label: PhpString,
        data_keys: PhpArray,
        backends: PhpArray,
        aad: i64,
    },
    Service {
        backend: Option<String>,
    },
}

/// Groups by a PHP array key, in the order of the first call.
#[derive(Debug, Clone, Default)]
struct Groups {
    groups: Vec<(Key, Group)>,
    positions: HashMap<Key, usize>,
}

impl Groups {
    fn get(&mut self, key: Key, new: impl FnOnce() -> Of) -> &mut Group {
        let position = *self
            .positions
            .entry(key.clone())
            .or_insert(self.groups.len());
        if position == self.groups.len() {
            self.groups.push((
                key,
                Group {
                    of: new(),
                    ..Group::default()
                },
            ));
        }
        &mut self.groups[position].1
    }

    /// `finalize($groups)`: the most expensive one first.
    fn finalize(&self) -> Value {
        let mut groups: Vec<&Group> = self.groups.iter().map(|(_, group)| group).collect();
        groups.sort_by(|a, b| {
            b.time
                .partial_cmp(&a.time)
                .unwrap_or(Ordering::Equal)
                .then(b.ops.cmp(&a.ops))
        });
        Value::Array(PhpArray::list(groups.into_iter().map(Group::to_value)))
    }

    fn to_value(&self) -> Value {
        Value::Array(
            self.groups
                .iter()
                .map(|(key, group)| (key.clone(), group.to_value()))
                .collect(),
        )
    }
}

#[derive(Debug, Default)]
struct State {
    callers: Groups,
    keys: Groups,
    /// By layer, in the order of the first call.
    services: Vec<(Layer, Groups)>,
    totals: Group,
    /// The number of traced calls in progress.
    depth: usize,
    /// The start of the outermost call in progress.
    floor: f64,
    /// The label of the scope of each data key that this request saw.
    scope_of: HashMap<PhpString, PhpString>,
}

fn pairs<const N: usize>(pairs: [(&str, Value); N]) -> Value {
    Value::Array(
        pairs
            .into_iter()
            .map(|(key, value)| (Key::from(key), value))
            .collect(),
    )
}

fn size(bytes: Option<usize>) -> i64 {
    bytes.map_or(0, |bytes| i64::try_from(bytes).unwrap_or(i64::MAX))
}

/// `array_keys($set)`.
fn members(set: &PhpArray) -> Value {
    Value::Array(PhpArray::list(set.keys().map(Key::to_value)))
}

/// `printable($value)`: a reference is opaque bytes, and a template shows
/// it.
fn printable(value: &PhpString) -> PhpString {
    let bytes = value.as_bytes();
    let control = |byte: &u8| matches!(byte, 0..=8 | 0x0E..=0x1F | 0x7F);
    let hex;
    let shown = if std::str::from_utf8(bytes).is_err() || bytes.iter().any(control) {
        hex = bin2hex(bytes);
        &hex[..]
    } else {
        bytes
    };
    if shown.len() > 64 {
        PhpString::from([&shown[..64], b"..."].concat())
    } else {
        PhpString::from(shown)
    }
}

/// `originOf($backend)`: a bridge makes an operation a call over the
/// network. What the component does not ship counts as a bridge.
fn is_core(backend: Option<&str>) -> bool {
    backend.is_some_and(|backend| {
        backend.starts_with("Symfony\\Component\\KeyManagement\\")
            && !backend.contains("\\Bridge\\")
    })
}

impl Group {
    fn fold(&mut self, seen: &Seen<'_>, floor: f64) {
        let call = seen.call;
        self.ops += 1;
        self.layers.add(call.layer);
        self.origins.add(seen.core);
        match self
            .operations
            .iter_mut()
            .find(|(operation, _)| *operation == call.operation)
        {
            Some((_, count)) => *count += 1,
            None => self.operations.push((call.operation, 1)),
        }
        self.bytes_in += size(call.bytes_in);
        self.bytes_out += size(call.bytes_out);
        if call.layer == Layer::Kms {
            self.kms_time += call.time;
        }
        if let Some(error) = &call.error {
            self.errors += 1;
            self.error.get_or_insert_with(|| error.clone());
        }
        self.accumulate(seen, floor);
    }

    /// `accumulate($segments, $total, $call)`: adds the time of the call
    /// that is not counted yet.
    ///
    /// A nested call arrives before the call that made it. So a call opens
    /// a segment, or replaces the last segments, which it contains. Only
    /// the segments that a call in progress can contain are kept.
    fn accumulate(&mut self, seen: &Seen<'_>, floor: f64) {
        let start = seen.call.start;
        let end = start + seen.call.time;
        while let Some((last_start, last_end)) = self
            .segments
            .pop_if(|(last_start, last_end)| *last_start >= start && *last_end <= end)
        {
            self.time -= last_end - last_start;
        }
        self.time += end - start;
        if seen.outermost {
            self.segments.clear();
            return;
        }
        let done = self
            .segments
            .iter()
            .take_while(|(_, last_end)| *last_end <= floor)
            .count();
        self.segments.drain(..done);
        self.segments.push((start, end));
    }

    /// `strip($group)`.
    fn to_value(&self) -> Value {
        let mut array = PhpArray::new();
        match &self.of {
            Of::Nothing => {}
            Of::Caller { caller, keys } => {
                let (name, file, line) = caller.as_ref().map_or_else(
                    || (Value::string("unknown"), Value::Null, Value::Null),
                    |caller| {
                        (
                            Value::string(caller.name.as_str()),
                            Value::string(caller.file.as_str()),
                            Value::Int(i64::from(caller.line)),
                        )
                    },
                );
                array.insert("name", name);
                array.insert("file", file);
                array.insert("line", line);
                array.insert("keys", members(keys));
            }
            Of::Key {
                kind,
                label,
                data_keys,
                backends,
                aad,
            } => {
                array.insert("kind", Value::string(*kind));
                array.insert("label", Value::String(label.clone()));
                array.insert("data_keys", members(data_keys));
                array.insert("backends", members(backends));
                array.insert("aad", Value::Int(*aad));
            }
            Of::Service { backend } => {
                array.insert(
                    "backend",
                    backend.as_deref().map_or(Value::Null, Value::string),
                );
            }
        }
        array.insert("ops", Value::Int(self.ops));
        array.insert("layers", self.layers.to_value());
        array.insert(
            "operations",
            Value::Array(
                self.operations
                    .iter()
                    .map(|(operation, count)| (Key::from(*operation), Value::Int(*count)))
                    .collect(),
            ),
        );
        array.insert("origins", self.origins.to_value());
        array.insert("in", Value::Int(self.bytes_in));
        array.insert("out", Value::Int(self.bytes_out));
        array.insert("time", Value::Float(self.time));
        array.insert("kms_time", Value::Float(self.kms_time));
        array.insert("errors", Value::Int(self.errors));
        array.insert(
            "error",
            self.error.as_ref().map_or(Value::Null, |error| {
                pairs([
                    ("class", Value::string(error.class.as_str())),
                    ("message", Value::String(error.message.clone())),
                ])
            }),
        );
        Value::Array(array)
    }
}

impl State {
    /// `identify($call)`: the label and the kind of the key.
    ///
    /// A stored envelope has a reference and no scope. The calls that name
    /// both tell this request the scope of a reference.
    fn identify(&mut self, call: &Call) -> (PhpString, &'static str) {
        if let Some(key) = &call.key {
            let label = printable(key);
            if let Some(reference) = &call.reference {
                self.scope_of.insert(reference.clone(), label.clone());
            }
            let kind = if call.layer == Layer::Store || call.stored {
                KeyManagementDataCollector::KIND_SCOPE
            } else {
                KeyManagementDataCollector::KIND_MASTER_KEY
            };
            return (label, kind);
        }
        let Some(reference) = &call.reference else {
            return (
                PhpString::from("(none)"),
                KeyManagementDataCollector::KIND_MASTER_KEY,
            );
        };
        self.scope_of.get(reference).map_or_else(
            || {
                (
                    printable(reference),
                    KeyManagementDataCollector::KIND_DATA_KEY,
                )
            },
            |scope| (scope.clone(), KeyManagementDataCollector::KIND_SCOPE),
        )
    }

    fn collect_call(&mut self, call: &Call) {
        let (label, kind) = self.identify(call);
        self.depth = self.depth.saturating_sub(1);
        let seen = Seen {
            call,
            label,
            kind,
            core: is_core(call.backend.as_deref()),
            outermost: self.depth == 0,
        };

        let totals = &mut self.totals;
        totals.ops += 1;
        totals.layers.add(call.layer);
        totals.origins.add(seen.core);
        totals.bytes_in += size(call.bytes_in);
        totals.bytes_out += size(call.bytes_out);
        if call.layer == Layer::Kms {
            totals.kms_time += call.time;
        }
        if seen.outermost {
            totals.time += call.time;
            totals.errors += i64::from(call.error.is_some());
        }

        self.collect_caller(&seen);
        self.collect_key(&seen);
        self.collect_service(&seen);
    }

    fn collect_caller(&mut self, seen: &Seen<'_>) {
        let caller = &seen.call.caller;
        let id = caller.as_ref().map_or_else(String::new, |caller| {
            format!("{}:{}", caller.file, caller.line)
        });
        let group = self.callers.get(Key::from(id.as_str()), || Of::Caller {
            caller: caller.clone(),
            keys: PhpArray::new(),
        });
        group.fold(seen, self.floor);
        if let Of::Caller { keys, .. } = &mut group.of {
            keys.insert(Key::from_bytes(seen.label.as_bytes()), Value::Bool(true));
        }
    }

    fn collect_key(&mut self, seen: &Seen<'_>) {
        let label = &seen.label;
        let group = self
            .keys
            .get(Key::from_bytes(label.as_bytes()), || Of::Key {
                kind: seen.kind,
                label: label.clone(),
                data_keys: PhpArray::new(),
                backends: PhpArray::new(),
                aad: 0,
            });
        group.fold(seen, self.floor);
        if let Of::Key {
            kind,
            data_keys,
            backends,
            aad,
            ..
        } = &mut group.of
        {
            if let Some(backend) = &seen.call.backend {
                backends.insert(Key::from(backend.as_str()), Value::Bool(true));
            }
            if *kind == KeyManagementDataCollector::KIND_SCOPE
                && let Some(reference) = &seen.call.reference
            {
                data_keys.insert(
                    Key::from_bytes(printable(reference).as_bytes()),
                    Value::Bool(true),
                );
            }
            *aad += i64::from(seen.call.aad);
        }
    }

    fn collect_service(&mut self, seen: &Seen<'_>) {
        let call = seen.call;
        let position = self
            .services
            .iter()
            .position(|(layer, _)| *layer == call.layer)
            .unwrap_or_else(|| {
                self.services.push((call.layer, Groups::default()));
                self.services.len() - 1
            });
        self.services[position]
            .1
            .get(Key::from_bytes(call.service.as_bytes()), || Of::Service {
                backend: call.backend.clone(),
            })
            .fold(seen, self.floor);
    }

    /// `$this->totals`.
    fn totals(&self) -> Value {
        let totals = &self.totals;
        pairs([
            ("ops", Value::Int(totals.ops)),
            ("layers", totals.layers.to_value()),
            ("origins", totals.origins.to_value()),
            ("errors", Value::Int(totals.errors)),
            ("in", Value::Int(totals.bytes_in)),
            ("out", Value::Int(totals.bytes_out)),
            ("time", Value::Float(totals.time)),
            ("kms_time", Value::Float(totals.kms_time)),
        ])
    }
}

/// `class KeyManagementDataCollector`.
#[derive(Clone, Default)]
pub struct KeyManagementDataCollector {
    base: DataCollector,
    clients: Vec<PhpString>,
    state: Arc<Mutex<State>>,
}

impl std::fmt::Debug for KeyManagementDataCollector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeyManagementDataCollector")
            .field("clients", &self.clients)
            .finish_non_exhaustive()
    }
}

impl KeyManagementDataCollector {
    /// `KeyManagementDataCollector::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\DataCollector\\KeyManagementDataCollector";
    /// `KIND_MASTER_KEY`.
    pub const KIND_MASTER_KEY: &'static str = "master_key";
    /// `KIND_SCOPE`.
    pub const KIND_SCOPE: &'static str = "scope";
    /// `KIND_DATA_KEY`.
    pub const KIND_DATA_KEY: &'static str = "data_key";

    /// `new KeyManagementDataCollector($clients)`: the names of the
    /// configured clients.
    pub fn new(clients: Vec<PhpString>) -> Self {
        Self {
            clients,
            ..Self::default()
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `enter()`: marks the start of a traced call and gives it. A
    /// [`Self::collect_call`] must follow.
    pub fn enter(&self) -> f64 {
        let start = php2rs_compatibility_tools::value::clock::microtime();
        let mut state = self.state();
        state.depth += 1;
        if state.depth == 1 {
            state.floor = start;
        }
        start
    }

    /// `collectCall($call)`: adds one call. The time and a failure are
    /// counted in the totals for the outermost call only.
    pub fn collect_call(&self, call: &Call) {
        self.state().collect_call(call);
    }

    fn data(&self, key: &str) -> Option<&Value> {
        self.base.data.as_array()?.get(&Key::from(key))
    }

    fn array(&self, key: &str) -> PhpArray {
        self.data(key)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    }

    fn total(&self, key: &str) -> Option<&Value> {
        self.data("totals")?.as_array()?.get(&Key::from(key))
    }

    fn total_int(&self, key: &str) -> i64 {
        self.total(key)
            .map_or(0, php2rs_compatibility_tools::value::ops::to_int)
    }

    fn total_time(&self, key: &str) -> f64 {
        match self.total(key) {
            Some(Value::Float(time)) => *time,
            _ => 0.0,
        }
    }

    /// `getKmsCallCount()`, `getEnvelopeCallCount()` or
    /// `getStoreCallCount()`.
    pub fn get_call_count(&self, layer: Layer) -> i64 {
        self.total("layers")
            .and_then(Value::as_array)
            .and_then(|layers| layers.get(&Key::from(layer.name())))
            .map_or(0, php2rs_compatibility_tools::value::ops::to_int)
    }

    /// `getCallers()`: the call sites, the most expensive one first.
    pub fn get_callers(&self) -> PhpArray {
        self.array("callers")
    }

    /// `getKeys()`: the master keys, scopes and data keys, the most
    /// expensive one first.
    pub fn get_keys(&self) -> PhpArray {
        self.array("keys")
    }

    /// `getServices()`: by layer and by name.
    pub fn get_services(&self) -> PhpArray {
        self.array("services")
    }

    /// `getClients()`.
    pub fn get_clients(&self) -> PhpArray {
        self.array("clients")
    }

    /// `getOperationCount()`.
    pub fn get_operation_count(&self) -> i64 {
        self.total_int("ops")
    }

    /// `getErrorCount()`.
    pub fn get_error_count(&self) -> i64 {
        self.total_int("errors")
    }

    /// `getBytesIn()`.
    pub fn get_bytes_in(&self) -> i64 {
        self.total_int("in")
    }

    /// `getBytesOut()`.
    pub fn get_bytes_out(&self) -> i64 {
        self.total_int("out")
    }

    /// `getTotalTime()`: the time of the outermost calls.
    pub fn get_total_time(&self) -> f64 {
        self.total_time("time")
    }

    /// `getKmsTime()`.
    pub fn get_kms_time(&self) -> f64 {
        self.total_time("kms_time")
    }

    /// `__serialize()`.
    pub fn serialize(&self) -> PhpArray {
        self.base.serialize()
    }

    /// `__unserialize($data)`.
    pub fn unserialize(&mut self, data: &PhpArray) {
        self.base.unserialize(data);
    }
}

impl DataCollectorInterface for KeyManagementDataCollector {
    fn collect(
        &mut self,
        _request: &Request,
        _response: &Response,
        _exception: Option<&KernelThrowable>,
    ) {
    }

    fn get_name(&self) -> String {
        "key_management".to_owned()
    }

    fn reset(&mut self) {
        self.base.reset();
        *self.state() = State::default();
    }
}

impl LateDataCollectorInterface for KeyManagementDataCollector {
    fn late_collect(&mut self) {
        let data = {
            let state = self.state();
            pairs([
                ("callers", state.callers.finalize()),
                ("keys", state.keys.finalize()),
                (
                    "services",
                    Value::Array(
                        state
                            .services
                            .iter()
                            .map(|(layer, groups)| (Key::from(layer.name()), groups.to_value()))
                            .collect(),
                    ),
                ),
                (
                    "clients",
                    Value::Array(PhpArray::list(
                        self.clients.iter().cloned().map(Value::String),
                    )),
                ),
                ("totals", state.totals()),
            ])
        };
        self.base.data = data;
    }
}

impl ProfiledCollector for KeyManagementDataCollector {
    fn class(&self) -> &str {
        Self::CLASS
    }

    template_getters! { self, _arguments;
        "getCallers" => Value::Array(self.get_callers()),
        "getKeys" => Value::Array(self.get_keys()),
        "getServices" => Value::Array(self.get_services()),
        "getClients" => Value::Array(self.get_clients()),
        "getOperationCount" => Value::Int(self.get_operation_count()),
        "getKmsCallCount" => Value::Int(self.get_call_count(Layer::Kms)),
        "getEnvelopeCallCount" => Value::Int(self.get_call_count(Layer::Envelope)),
        "getStoreCallCount" => Value::Int(self.get_call_count(Layer::Store)),
        "getErrorCount" => Value::Int(self.get_error_count()),
        "getBytesIn" => Value::Int(self.get_bytes_in()),
        "getBytesOut" => Value::Int(self.get_bytes_out()),
        "getTotalTime" => Value::Float(self.get_total_time()),
        "getKmsTime" => Value::Float(self.get_kms_time()),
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
