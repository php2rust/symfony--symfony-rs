//! Tests of the traceable serializer, normalizers and encoders, and the
//! PHPUnit doubles they share: [`Nested`] stands for the mocked nested
//! object (it answers the configured value and records its calls), and
//! [`Recorder`] for the mocked `SerializerDataCollector` (it records the
//! `collect*()` calls).
//!
//! Upstream: none

mod traceable_encoder_test;
mod traceable_normalizer_test;
mod traceable_serializer_test;

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_serializer::data_collector::TraceCollector;
use php2rs_rustfony_serializer::debug::DEBUG_TRACE_ID;
use php2rs_rustfony_serializer::encoder::{DecoderInterface, EncoderInterface};
use php2rs_rustfony_serializer::normalizer::{
    DenormalizerInterface, NormalizerInterface, SupportedTypes, SupportedTypesInterface,
};
use php2rs_rustfony_serializer::{Context, Result, SerializerComponent, SerializerInterface};

/// One call a double received: the method and its arguments (the context
/// last).
#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    pub method: &'static str,
    pub arguments: Vec<Value>,
}

/// The interfaces a [`Nested`] double implements.
#[derive(Debug, Clone, Copy, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag per interface, as `instanceof` answers"
)]
pub struct Interfaces {
    pub serializer: bool,
    pub normalizer: bool,
    pub denormalizer: bool,
    pub encoder: bool,
    pub decoder: bool,
}

/// A `createMock()`/`createStub()` of the nested object.
#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the configured answers of a PHPUnit double"
)]
pub struct Nested {
    pub class: &'static str,
    pub interfaces: Interfaces,
    /// What every method returns (`''` for a stub).
    pub returns: Value,
    /// What the `supports*()` methods return.
    pub supports: bool,
    /// Whether each method returns its past participle (`'serialized'`,
    /// `'normalized'`, ...) rather than [`Self::returns`].
    pub returns_past_participle: bool,
    /// Whether every call must carry a string trace id in its context
    /// (`testAddDebugTraceIdInContext`).
    pub expects_trace_id: bool,
    pub calls: Mutex<Vec<Call>>,
}

impl Nested {
    pub fn new(class: &'static str, interfaces: Interfaces) -> Arc<Self> {
        Arc::new(Self {
            class,
            interfaces,
            returns: Value::from(""),
            supports: false,
            expects_trace_id: false,
            returns_past_participle: false,
            calls: Mutex::new(Vec::new()),
        })
    }

    pub fn returning(class: &'static str, interfaces: Interfaces, returns: Value) -> Arc<Self> {
        Arc::new(Self {
            class,
            interfaces,
            returns,
            supports: false,
            expects_trace_id: false,
            returns_past_participle: false,
            calls: Mutex::new(Vec::new()),
        })
    }

    /// A stub whose `supports*()` methods return `true`.
    pub fn supporting(class: &'static str, interfaces: Interfaces) -> Arc<Self> {
        Arc::new(Self {
            class,
            interfaces,
            returns: Value::from(""),
            supports: true,
            expects_trace_id: false,
            returns_past_participle: false,
            calls: Mutex::new(Vec::new()),
        })
    }

    /// A stub that checks the trace id of every call's context.
    pub fn checking_trace_id(class: &'static str, interfaces: Interfaces) -> Arc<Self> {
        Arc::new(Self {
            class,
            interfaces,
            returns: Value::from(""),
            supports: false,
            expects_trace_id: true,
            returns_past_participle: false,
            calls: Mutex::new(Vec::new()),
        })
    }

    /// A mock whose methods return their past participle.
    pub fn past_participles(class: &'static str, interfaces: Interfaces) -> Arc<Self> {
        Arc::new(Self {
            class,
            interfaces,
            returns: Value::Null,
            supports: true,
            expects_trace_id: false,
            returns_past_participle: true,
            calls: Mutex::new(Vec::new()),
        })
    }

    pub fn calls(&self) -> Vec<Call> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn record(&self, method: &'static str, mut arguments: Vec<Value>, context: &Context) -> Value {
        if self.expects_trace_id {
            assert!(
                matches!(context.get(&DEBUG_TRACE_ID.into()), Some(Value::String(_))),
                "{method}: no trace id"
            );
        }
        arguments.push(Value::Array(context.clone()));
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Call { method, arguments });
        if self.returns_past_participle {
            return Value::from(format!("{method}d"));
        }
        self.returns.clone()
    }

    fn string(value: &Value) -> PhpString {
        value.to_php_string().unwrap_or_default()
    }
}

impl SerializerInterface for Nested {
    fn serialize(&self, data: &Value, format: &str, context: &Context) -> Result<PhpString> {
        Ok(Self::string(&self.record(
            "serialize",
            vec![data.clone(), Value::from(format)],
            context,
        )))
    }

    fn deserialize(
        &self,
        data: &Value,
        ty: &str,
        format: &str,
        context: &Context,
    ) -> Result<Value> {
        Ok(self.record(
            "deserialize",
            vec![data.clone(), Value::from(ty), Value::from(format)],
            context,
        ))
    }
}

impl SupportedTypesInterface for Nested {
    fn get_supported_types(&self, _: Option<&str>) -> SupportedTypes {
        // `['*' => false]`
        vec![("*".to_owned(), Some(false))]
    }
}

fn format_value(format: Option<&str>) -> Value {
    format.map_or(Value::Null, Value::from)
}

impl NormalizerInterface for Nested {
    fn normalize(&self, data: &Value, format: Option<&str>, context: &Context) -> Result<Value> {
        Ok(self.record(
            "normalize",
            vec![data.clone(), format_value(format)],
            context,
        ))
    }

    fn supports_normalization(&self, _: &Value, _: Option<&str>, _: &Context) -> Result<bool> {
        Ok(self.supports)
    }
}

impl DenormalizerInterface for Nested {
    fn denormalize(
        &self,
        data: Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        Ok(self.record(
            "denormalize",
            vec![data, Value::from(ty), format_value(format)],
            context,
        ))
    }

    fn supports_denormalization(
        &self,
        _: &Value,
        _: &str,
        _: Option<&str>,
        _: &Context,
    ) -> Result<bool> {
        Ok(self.supports)
    }
}

impl EncoderInterface for Nested {
    fn encode(&self, data: &Value, format: &str, context: &Context) -> Result<PhpString> {
        Ok(Self::string(&self.record(
            "encode",
            vec![data.clone(), Value::from(format)],
            context,
        )))
    }

    fn supports_encoding(&self, _: &str, _: &Context) -> bool {
        self.supports
    }
}

impl DecoderInterface for Nested {
    fn decode(&self, data: &[u8], format: &str, context: &Context) -> Result<Value> {
        Ok(self.record(
            "decode",
            vec![
                Value::from(PhpString::from(data.to_vec())),
                Value::from(format),
            ],
            context,
        ))
    }

    fn supports_decoding(&self, _: &str, _: &Context) -> bool {
        self.supports
    }
}

impl SerializerComponent for Nested {
    fn debug_type(&self) -> String {
        self.class.to_owned()
    }

    fn as_serializer(&self) -> Option<&dyn SerializerInterface> {
        self.interfaces
            .serializer
            .then_some(self as &dyn SerializerInterface)
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        self.interfaces
            .normalizer
            .then_some(self as &dyn NormalizerInterface)
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        self.interfaces
            .denormalizer
            .then_some(self as &dyn DenormalizerInterface)
    }

    fn as_encoder(&self) -> Option<&dyn EncoderInterface> {
        self.interfaces
            .encoder
            .then_some(self as &dyn EncoderInterface)
    }

    fn as_decoder(&self) -> Option<&dyn DecoderInterface> {
        self.interfaces
            .decoder
            .then_some(self as &dyn DecoderInterface)
    }
}

/// One `collect*()` call: the method, the trace id, the other arguments
/// (the context as an array, the time as a float, the caller as an
/// array) and the serializer name.
#[derive(Debug, Clone)]
pub struct Collected {
    pub method: &'static str,
    pub trace_id: String,
    pub arguments: Vec<Value>,
    pub name: String,
}

/// `createMock(SerializerDataCollector::class)`.
#[derive(Debug, Default)]
pub struct Recorder {
    pub calls: Mutex<Vec<Collected>>,
}

impl Recorder {
    pub fn calls(&self) -> Vec<Collected> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn push(&self, method: &'static str, trace_id: &str, arguments: Vec<Value>, name: &str) {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Collected {
                method,
                trace_id: trace_id.to_owned(),
                arguments,
                name: name.to_owned(),
            });
    }

    #[expect(clippy::too_many_arguments, reason = "upstream's signature")]
    fn call(
        &self,
        method: &'static str,
        trace_id: &str,
        mut arguments: Vec<Value>,
        context: &Context,
        time: f64,
        caller: &PhpArray,
        name: &str,
    ) {
        arguments.push(Value::Array(context.clone()));
        arguments.push(Value::Float(time));
        arguments.push(Value::Array(caller.clone()));
        self.push(method, trace_id, arguments, name);
    }
}

impl TraceCollector for Recorder {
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
        self.call(
            "collectSerialize",
            trace_id,
            vec![data.clone(), Value::from(format)],
            context,
            time,
            caller,
            name,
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
        self.call(
            "collectDeserialize",
            trace_id,
            vec![data.clone(), Value::from(ty), Value::from(format)],
            context,
            time,
            caller,
            name,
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
        self.call(
            "collectNormalize",
            trace_id,
            vec![data.clone(), format_value(format)],
            context,
            time,
            caller,
            name,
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
        self.call(
            "collectDenormalize",
            trace_id,
            vec![data.clone(), Value::from(ty), format_value(format)],
            context,
            time,
            caller,
            name,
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
        self.call(
            "collectEncode",
            trace_id,
            vec![data.clone(), format_value(format)],
            context,
            time,
            caller,
            name,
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
        self.call(
            "collectDecode",
            trace_id,
            vec![data.clone(), format_value(format)],
            context,
            time,
            caller,
            name,
        );
    }

    fn collect_normalization(&self, trace_id: &str, normalizer: &str, time: f64, name: &str) {
        self.push(
            "collectNormalization",
            trace_id,
            vec![Value::from(normalizer), Value::Float(time)],
            name,
        );
    }

    fn collect_denormalization(&self, trace_id: &str, normalizer: &str, time: f64, name: &str) {
        self.push(
            "collectDenormalization",
            trace_id,
            vec![Value::from(normalizer), Value::Float(time)],
            name,
        );
    }

    fn collect_encoding(&self, trace_id: &str, encoder: &str, time: f64, name: &str) {
        self.push(
            "collectEncoding",
            trace_id,
            vec![Value::from(encoder), Value::Float(time)],
            name,
        );
    }

    fn collect_decoding(&self, trace_id: &str, encoder: &str, time: f64, name: &str) {
        self.push(
            "collectDecoding",
            trace_id,
            vec![Value::from(encoder), Value::Float(time)],
            name,
        );
    }
}

/// `uniqid('name', true)`: a name no other test uses.
pub fn unique_name() -> String {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    format!("name{}", NEXT.fetch_add(1, Ordering::SeqCst))
}
