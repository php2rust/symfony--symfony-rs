//! Port of Symfony\Component\Serializer\Debug\*.php: the serializer,
//! normalizers and encoders that report their calls and timings to the
//! [`SerializerDataCollector`](crate::data_collector::SerializerDataCollector).
//!
//! `getCaller()` reads PHP's call stack; here the caller is the Rust
//! code that called the traceable serializer's method
//! (`#[track_caller]`): exact when the method is called on the
//! `TraceableSerializer` itself, and the place of the dynamic call
//! otherwise. The trace id is `bin2hex(random_bytes(4))` from the OS
//! (`getrandom`); the times are `microtime(true)` differences.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Debug/TraceableNormalizer.php Debug/TraceableEncoder.php Debug/TraceableSerializer.php

use std::fmt::Write as _;
use std::panic::Location;
use std::sync::Arc;

use php2rs_compatibility_tools::value::clock::microtime;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};

use crate::data_collector::TraceCollector;
use crate::encoder::{DecoderInterface, EncoderInterface};
use crate::normalizer::{
    DenormalizerAwareInterface, DenormalizerInterface, NormalizerAwareInterface,
    NormalizerInterface, SupportedTypes, SupportedTypesInterface,
};
use crate::php::ArrayExt as _;
use crate::{
    Component, Context, Error, Link, Result, SerializerAwareInterface, SerializerComponent,
    SerializerInterface,
};

/// `TraceableSerializer::DEBUG_TRACE_ID`.
pub const DEBUG_TRACE_ID: &str = "debug_trace_id";

const NORMALIZER_INTERFACE: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\NormalizerInterface";
const DENORMALIZER_INTERFACE: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\DenormalizerInterface";
const ENCODER_INTERFACE: &str = "Symfony\\Component\\Serializer\\Encoder\\EncoderInterface";
const DECODER_INTERFACE: &str = "Symfony\\Component\\Serializer\\Encoder\\DecoderInterface";

/// `new \BadMethodCallException(...)` for a nested object that lacks the
/// interface of `method`.
fn bad_method_call(method: &str, nested: &str, interface: &str) -> Error {
    Error::php(Thrown::new(
        "BadMethodCallException",
        format!(
            "The \"{method}()\" method cannot be called as nested {nested} doesn't implements \"{interface}\"."
        ),
        0,
    ))
}

/// `$context[TraceableSerializer::DEBUG_TRACE_ID] ?? null`, when truthy.
fn trace_id(context: &Context) -> Option<String> {
    let id = context.get_str(DEBUG_TRACE_ID)?;
    if !id.is_truthy() {
        return None;
    }
    id.to_php_string().map(|s| s.to_string_lossy().into_owned())
}

/// `TraceableNormalizer`.
#[derive(Debug, Clone)]
pub struct TraceableNormalizer {
    normalizer: Component,
    data_collector: Arc<dyn TraceCollector>,
    serializer_name: String,
}

impl std::fmt::Debug for dyn TraceCollector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TraceCollector")
    }
}

impl TraceableNormalizer {
    /// `new TraceableNormalizer($normalizer, $dataCollector,
    /// $serializerName)`.
    pub fn new(
        normalizer: Component,
        data_collector: Arc<dyn TraceCollector>,
        serializer_name: &str,
    ) -> Self {
        Self {
            normalizer,
            data_collector,
            serializer_name: serializer_name.to_owned(),
        }
    }
}

impl SupportedTypesInterface for TraceableNormalizer {
    fn get_supported_types(&self, format: Option<&str>) -> SupportedTypes {
        if let Some(normalizer) = self.normalizer.as_normalizer() {
            return normalizer.get_supported_types(format);
        }
        if let Some(denormalizer) = self.normalizer.as_denormalizer() {
            return denormalizer.get_supported_types(format);
        }
        SupportedTypes::default()
    }
}

impl NormalizerInterface for TraceableNormalizer {
    fn normalize(&self, data: &Value, format: Option<&str>, context: &Context) -> Result<Value> {
        let Some(normalizer) = self.normalizer.as_normalizer() else {
            return Err(bad_method_call(
                "Symfony\\Component\\Serializer\\Debug\\TraceableNormalizer::normalize",
                "normalizer",
                NORMALIZER_INTERFACE,
            ));
        };
        let start_time = microtime();
        let result = normalizer.normalize(data, format, context)?;
        let time = microtime() - start_time;

        if let Some(trace_id) = trace_id(context) {
            self.data_collector.collect_normalization(
                &trace_id,
                &self.normalizer.debug_type(),
                time,
                &self.serializer_name,
            );
        }
        Ok(result)
    }

    fn supports_normalization(
        &self,
        data: &Value,
        format: Option<&str>,
        context: &Context,
    ) -> Result<bool> {
        match self.normalizer.as_normalizer() {
            Some(normalizer) => normalizer.supports_normalization(data, format, context),
            None => Ok(false),
        }
    }
}

impl DenormalizerInterface for TraceableNormalizer {
    fn denormalize(
        &self,
        data: Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        let Some(denormalizer) = self.normalizer.as_denormalizer() else {
            return Err(bad_method_call(
                "Symfony\\Component\\Serializer\\Debug\\TraceableNormalizer::denormalize",
                "normalizer",
                DENORMALIZER_INTERFACE,
            ));
        };
        let start_time = microtime();
        let result = denormalizer.denormalize(data, ty, format, context)?;
        let time = microtime() - start_time;

        if let Some(trace_id) = trace_id(context) {
            self.data_collector.collect_denormalization(
                &trace_id,
                &self.normalizer.debug_type(),
                time,
                &self.serializer_name,
            );
        }
        Ok(result)
    }

    fn supports_denormalization(
        &self,
        data: &Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<bool> {
        match self.normalizer.as_denormalizer() {
            Some(denormalizer) => denormalizer.supports_denormalization(data, ty, format, context),
            None => Ok(false),
        }
    }
}

impl SerializerAwareInterface for TraceableNormalizer {
    fn set_serializer(&self, serializer: Link) {
        if let Some(aware) = self.normalizer.as_serializer_aware() {
            aware.set_serializer(serializer);
        }
    }
}

impl NormalizerAwareInterface for TraceableNormalizer {
    fn set_normalizer(&self, normalizer: Link) {
        if let Some(aware) = self.normalizer.as_normalizer_aware() {
            aware.set_normalizer(normalizer);
        }
    }
}

impl DenormalizerAwareInterface for TraceableNormalizer {
    fn set_denormalizer(&self, denormalizer: Link) {
        if let Some(aware) = self.normalizer.as_denormalizer_aware() {
            aware.set_denormalizer(denormalizer);
        }
    }
}

impl SerializerComponent for TraceableNormalizer {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\Debug\\TraceableNormalizer".to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }

    fn as_serializer_aware(&self) -> Option<&dyn SerializerAwareInterface> {
        Some(self)
    }

    fn as_normalizer_aware(&self) -> Option<&dyn NormalizerAwareInterface> {
        Some(self)
    }

    fn as_denormalizer_aware(&self) -> Option<&dyn DenormalizerAwareInterface> {
        Some(self)
    }
}

/// `TraceableEncoder`.
#[derive(Debug, Clone)]
pub struct TraceableEncoder {
    encoder: Component,
    data_collector: Arc<dyn TraceCollector>,
    serializer_name: String,
}

impl TraceableEncoder {
    /// `new TraceableEncoder($encoder, $dataCollector, $serializerName)`.
    pub fn new(
        encoder: Component,
        data_collector: Arc<dyn TraceCollector>,
        serializer_name: &str,
    ) -> Self {
        Self {
            encoder,
            data_collector,
            serializer_name: serializer_name.to_owned(),
        }
    }

    /// `needsNormalization()`: whether the nested encoder is not
    /// `NormalizationAwareInterface`.
    pub fn needs_normalization(&self) -> bool {
        !self
            .encoder
            .as_encoder()
            .is_some_and(EncoderInterface::is_normalization_aware)
    }
}

impl EncoderInterface for TraceableEncoder {
    fn encode(&self, data: &Value, format: &str, context: &Context) -> Result<PhpString> {
        let Some(encoder) = self.encoder.as_encoder() else {
            return Err(bad_method_call(
                "Symfony\\Component\\Serializer\\Debug\\TraceableEncoder::encode",
                "encoder",
                ENCODER_INTERFACE,
            ));
        };
        let start_time = microtime();
        let result = encoder.encode(data, format, context)?;
        let time = microtime() - start_time;

        if let Some(trace_id) = trace_id(context) {
            self.data_collector.collect_encoding(
                &trace_id,
                &self.encoder.debug_type(),
                time,
                &self.serializer_name,
            );
        }
        Ok(result)
    }

    fn supports_encoding(&self, format: &str, context: &Context) -> bool {
        self.encoder
            .as_encoder()
            .is_some_and(|encoder| encoder.supports_encoding(format, context))
    }

    fn traceable_needs_normalization(&self) -> Option<bool> {
        Some(self.needs_normalization())
    }
}

impl DecoderInterface for TraceableEncoder {
    fn decode(&self, data: &[u8], format: &str, context: &Context) -> Result<Value> {
        let Some(decoder) = self.encoder.as_decoder() else {
            return Err(bad_method_call(
                "Symfony\\Component\\Serializer\\Debug\\TraceableEncoder::decode",
                "encoder",
                DECODER_INTERFACE,
            ));
        };
        let start_time = microtime();
        let result = decoder.decode(data, format, context)?;
        let time = microtime() - start_time;

        if let Some(trace_id) = trace_id(context) {
            self.data_collector.collect_decoding(
                &trace_id,
                &self.encoder.debug_type(),
                time,
                &self.serializer_name,
            );
        }
        Ok(result)
    }

    fn supports_decoding(&self, format: &str, context: &Context) -> bool {
        self.encoder
            .as_decoder()
            .is_some_and(|decoder| decoder.supports_decoding(format, context))
    }
}

impl SerializerAwareInterface for TraceableEncoder {
    fn set_serializer(&self, serializer: Link) {
        if let Some(aware) = self.encoder.as_serializer_aware() {
            aware.set_serializer(serializer);
        }
    }
}

impl SerializerComponent for TraceableEncoder {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\Debug\\TraceableEncoder".to_owned()
    }

    fn as_encoder(&self) -> Option<&dyn EncoderInterface> {
        Some(self)
    }

    fn as_decoder(&self) -> Option<&dyn DecoderInterface> {
        Some(self)
    }

    fn as_serializer_aware(&self) -> Option<&dyn SerializerAwareInterface> {
        Some(self)
    }
}

/// `TraceableSerializer`.
#[derive(Debug, Clone)]
pub struct TraceableSerializer {
    serializer: Component,
    data_collector: Arc<dyn TraceCollector>,
    serializer_name: String,
}

/// `bin2hex(random_bytes(4))`.
fn new_trace_id() -> String {
    let mut bytes = [0u8; 4];
    if getrandom::fill(&mut bytes).is_err() {
        // PHP throws when the OS has no randomness; a fixed id only merges
        // the traces of the calls that share it
        return "00000000".to_owned();
    }
    bytes.iter().fold(String::new(), |mut hex, b| {
        let _ = write!(hex, "{b:02x}");
        hex
    })
}

/// `getCaller()`: the file and line of the Rust caller.
fn caller(location: &Location<'_>) -> PhpArray {
    let file = location.file().replace('\\', "/");
    let name = file.rsplit('/').next().unwrap_or(&file).to_owned();
    let mut caller = PhpArray::new();
    caller.insert("name", Value::from(name));
    caller.insert("file", Value::from(location.file()));
    caller.insert("line", Value::Int(i64::from(location.line())));
    caller
}

/// `$context[self::DEBUG_TRACE_ID] = $traceId`.
fn traced(context: &Context) -> (String, Context) {
    let id = new_trace_id();
    let mut context = context.clone();
    context.insert(DEBUG_TRACE_ID, Value::from(id.as_str()));
    (id, context)
}

fn missing(interface: &str) -> Error {
    Error::php(Thrown::new(
        "TypeError",
        format!(
            "Symfony\\Component\\Serializer\\Debug\\TraceableSerializer::__construct(): Argument #1 ($serializer) must be of type Symfony\\Component\\Serializer\\SerializerInterface&Symfony\\Component\\Serializer\\Normalizer\\NormalizerInterface&Symfony\\Component\\Serializer\\Normalizer\\DenormalizerInterface&Symfony\\Component\\Serializer\\Encoder\\EncoderInterface&Symfony\\Component\\Serializer\\Encoder\\DecoderInterface, an object without {interface} given"
        ),
        0,
    ))
}

impl TraceableSerializer {
    /// `new TraceableSerializer($serializer, $dataCollector,
    /// $serializerName)`.
    ///
    /// # Errors
    ///
    /// A `TypeError` when the serializer lacks one of the five interfaces
    /// the parameter's type asks for.
    pub fn new(
        serializer: Component,
        data_collector: Arc<dyn TraceCollector>,
        serializer_name: &str,
    ) -> Result<Self> {
        let checks: [(bool, &str); 5] = [
            (serializer.as_serializer().is_some(), "SerializerInterface"),
            (serializer.as_normalizer().is_some(), "NormalizerInterface"),
            (
                serializer.as_denormalizer().is_some(),
                "DenormalizerInterface",
            ),
            (serializer.as_encoder().is_some(), "EncoderInterface"),
            (serializer.as_decoder().is_some(), "DecoderInterface"),
        ];
        if let Some((_, interface)) = checks.iter().find(|(ok, _)| !ok) {
            return Err(missing(interface));
        }
        Ok(Self {
            serializer,
            data_collector,
            serializer_name: serializer_name.to_owned(),
        })
    }

    /// The nested serializer as `interface` (`new()` checked them all).
    fn nested<'a, T: ?Sized>(
        &'a self,
        get: impl FnOnce(&'a dyn SerializerComponent) -> Option<&'a T>,
        interface: &str,
    ) -> Result<&'a T> {
        get(self.serializer.as_ref()).ok_or_else(|| missing(interface))
    }
}

impl SerializerInterface for TraceableSerializer {
    #[track_caller]
    fn serialize(&self, data: &Value, format: &str, context: &Context) -> Result<PhpString> {
        let location = Location::caller();
        let (trace_id, context) = traced(context);
        let start_time = microtime();
        let result = self
            .nested(|c| c.as_serializer(), "SerializerInterface")?
            .serialize(data, format, &context)?;
        let time = microtime() - start_time;
        self.data_collector.collect_serialize(
            &trace_id,
            data,
            format,
            &context,
            time,
            &caller(location),
            &self.serializer_name,
        );
        Ok(result)
    }

    #[track_caller]
    fn deserialize(
        &self,
        data: &Value,
        ty: &str,
        format: &str,
        context: &Context,
    ) -> Result<Value> {
        let location = Location::caller();
        let (trace_id, context) = traced(context);
        let start_time = microtime();
        let result = self
            .nested(|c| c.as_serializer(), "SerializerInterface")?
            .deserialize(data, ty, format, &context)?;
        let time = microtime() - start_time;
        self.data_collector.collect_deserialize(
            &trace_id,
            data,
            ty,
            format,
            &context,
            time,
            &caller(location),
            &self.serializer_name,
        );
        Ok(result)
    }
}

impl SupportedTypesInterface for TraceableSerializer {
    fn get_supported_types(&self, format: Option<&str>) -> SupportedTypes {
        self.serializer
            .as_normalizer()
            .map_or_else(SupportedTypes::default, |normalizer| {
                normalizer.get_supported_types(format)
            })
    }
}

impl NormalizerInterface for TraceableSerializer {
    #[track_caller]
    fn normalize(&self, data: &Value, format: Option<&str>, context: &Context) -> Result<Value> {
        let location = Location::caller();
        let (trace_id, context) = traced(context);
        let normalizer = self.nested(|c| c.as_normalizer(), "NormalizerInterface")?;
        let start_time = microtime();
        let result = normalizer.normalize(data, format, &context)?;
        let time = microtime() - start_time;
        self.data_collector.collect_normalize(
            &trace_id,
            data,
            format,
            &context,
            time,
            &caller(location),
            &self.serializer_name,
        );
        Ok(result)
    }

    fn supports_normalization(
        &self,
        data: &Value,
        format: Option<&str>,
        context: &Context,
    ) -> Result<bool> {
        self.nested(|c| c.as_normalizer(), "NormalizerInterface")?
            .supports_normalization(data, format, context)
    }
}

impl DenormalizerInterface for TraceableSerializer {
    #[track_caller]
    fn denormalize(
        &self,
        data: Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        let location = Location::caller();
        let (trace_id, context) = traced(context);
        let denormalizer = self.nested(|c| c.as_denormalizer(), "DenormalizerInterface")?;
        let start_time = microtime();
        let result = denormalizer.denormalize(data.clone(), ty, format, &context)?;
        let time = microtime() - start_time;
        self.data_collector.collect_denormalize(
            &trace_id,
            &data,
            ty,
            format,
            &context,
            time,
            &caller(location),
            &self.serializer_name,
        );
        Ok(result)
    }

    fn supports_denormalization(
        &self,
        data: &Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<bool> {
        self.nested(|c| c.as_denormalizer(), "DenormalizerInterface")?
            .supports_denormalization(data, ty, format, context)
    }
}

impl EncoderInterface for TraceableSerializer {
    #[track_caller]
    fn encode(&self, data: &Value, format: &str, context: &Context) -> Result<PhpString> {
        let location = Location::caller();
        let (trace_id, context) = traced(context);
        let encoder = self.nested(|c| c.as_encoder(), "EncoderInterface")?;
        let start_time = microtime();
        let result = encoder.encode(data, format, &context)?;
        let time = microtime() - start_time;
        self.data_collector.collect_encode(
            &trace_id,
            data,
            Some(format),
            &context,
            time,
            &caller(location),
            &self.serializer_name,
        );
        Ok(result)
    }

    fn supports_encoding(&self, format: &str, context: &Context) -> bool {
        self.serializer
            .as_encoder()
            .is_some_and(|encoder| encoder.supports_encoding(format, context))
    }
}

impl DecoderInterface for TraceableSerializer {
    #[track_caller]
    fn decode(&self, data: &[u8], format: &str, context: &Context) -> Result<Value> {
        let location = Location::caller();
        let (trace_id, context) = traced(context);
        let decoder = self.nested(|c| c.as_decoder(), "DecoderInterface")?;
        let start_time = microtime();
        let result = decoder.decode(data, format, &context)?;
        let time = microtime() - start_time;
        self.data_collector.collect_decode(
            &trace_id,
            &Value::from(PhpString::from(data.to_vec())),
            Some(format),
            &context,
            time,
            &caller(location),
            &self.serializer_name,
        );
        Ok(result)
    }

    fn supports_decoding(&self, format: &str, context: &Context) -> bool {
        self.serializer
            .as_decoder()
            .is_some_and(|decoder| decoder.supports_decoding(format, context))
    }
}

impl SerializerComponent for TraceableSerializer {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\Debug\\TraceableSerializer".to_owned()
    }

    fn as_serializer(&self) -> Option<&dyn SerializerInterface> {
        Some(self)
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }

    fn as_encoder(&self) -> Option<&dyn EncoderInterface> {
        Some(self)
    }

    fn as_decoder(&self) -> Option<&dyn DecoderInterface> {
        Some(self)
    }
}
