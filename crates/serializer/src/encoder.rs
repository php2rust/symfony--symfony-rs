//! Port of Symfony\Component\Serializer\Encoder\EncoderInterface.php and
//! the other encoder interfaces, the chain encoder and decoder, and the
//! JSON encoder.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Encoder/EncoderInterface.php Encoder/DecoderInterface.php Encoder/ContextAwareEncoderInterface.php Encoder/ContextAwareDecoderInterface.php Encoder/NormalizationAwareInterface.php Encoder/ChainEncoder.php Encoder/ChainDecoder.php Encoder/JsonEncoder.php Encoder/JsonEncode.php Encoder/JsonDecode.php

pub mod csv_encoder;
mod document_type;
pub mod xml_encoder;
#[cfg(feature = "yaml")]
pub mod yaml_encoder;

use std::collections::HashMap;
use std::sync::{PoisonError, RwLock};

use php2rs_compatibility_tools::value::json::{
    self, EncodeFailure, JSON_PRESERVE_ZERO_FRACTION, JSON_THROW_ON_ERROR,
};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};

#[cfg(not(feature = "jsonlint"))]
use crate::exception::Class;
use crate::mapping::array_merge as array_merge_context;
use crate::{Component, Context, Error, Result, SerializerComponent};

/// `EncoderInterface` (with `ContextAwareEncoderInterface`'s context).
pub trait EncoderInterface: Send + Sync {
    /// `encode($data, $format, $context)`.
    ///
    /// # Errors
    ///
    /// `UnexpectedValueException` and its subclasses.
    fn encode(&self, data: &Value, format: &str, context: &Context) -> Result<PhpString>;

    /// `supportsEncoding($format, $context)`.
    fn supports_encoding(&self, format: &str, context: &Context) -> bool;

    /// `$this instanceof ContextAwareEncoderInterface`: the answer of
    /// [`Self::supports_encoding`] depends on the context, so it is not
    /// cached.
    fn is_context_aware(&self) -> bool {
        false
    }

    /// `$this instanceof NormalizationAwareInterface`: the encoder
    /// normalizes the data itself.
    fn is_normalization_aware(&self) -> bool {
        false
    }

    /// `ChainEncoder::needsNormalization()` when this is a chain encoder.
    ///
    /// # Errors
    ///
    /// `RuntimeException` when no encoder supports the format.
    fn chain_needs_normalization(&self, format: &str, context: &Context) -> Option<Result<bool>> {
        let _ = (format, context);
        None
    }

    /// `TraceableEncoder::needsNormalization()` when this is a traceable
    /// encoder (`$encoder instanceof TraceableEncoder`).
    fn traceable_needs_normalization(&self) -> Option<bool> {
        None
    }
}

/// `DecoderInterface` (with `ContextAwareDecoderInterface`'s context).
pub trait DecoderInterface: Send + Sync {
    /// `decode($data, $format, $context)`.
    ///
    /// # Errors
    ///
    /// `UnexpectedValueException` and its subclasses.
    fn decode(&self, data: &[u8], format: &str, context: &Context) -> Result<Value>;

    /// `supportsDecoding($format, $context)`.
    fn supports_decoding(&self, format: &str, context: &Context) -> bool;

    /// `$this instanceof ContextAwareDecoderInterface`.
    fn is_context_aware(&self) -> bool {
        false
    }
}

/// `ChainEncoder`.
#[derive(Debug)]
pub struct ChainEncoder {
    encoders: Vec<Component>,
    encoder_by_format: RwLock<HashMap<String, usize>>,
}

impl ChainEncoder {
    /// `new ChainEncoder($encoders)`: the components that are encoders.
    pub fn new(encoders: Vec<Component>) -> Self {
        Self {
            encoders,
            encoder_by_format: RwLock::new(HashMap::new()),
        }
    }

    fn get_encoder(&self, format: &str, context: &Context) -> Result<&dyn EncoderInterface> {
        let cached = self
            .encoder_by_format
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(format)
            .copied();
        if let Some(encoder) = cached
            .and_then(|i| self.encoders.get(i))
            .and_then(|c| c.as_encoder())
        {
            return Ok(encoder);
        }
        let mut cache = true;
        for (i, component) in self.encoders.iter().enumerate() {
            let Some(encoder) = component.as_encoder() else {
                continue;
            };
            cache = cache && !encoder.is_context_aware();
            if encoder.supports_encoding(format, context) {
                if cache {
                    self.encoder_by_format
                        .write()
                        .unwrap_or_else(PoisonError::into_inner)
                        .insert(format.to_owned(), i);
                }
                return Ok(encoder);
            }
        }
        Err(Error::runtime(format!(
            "No encoder found for format \"{format}\"."
        )))
    }

    /// `needsNormalization($format, $context)`.
    ///
    /// # Errors
    ///
    /// `RuntimeException` when no encoder supports the format.
    pub fn needs_normalization(&self, format: &str, context: &Context) -> Result<bool> {
        let encoder = self.get_encoder(format, context)?;
        if let Some(needs) = encoder.traceable_needs_normalization() {
            return Ok(needs);
        }
        if !encoder.is_normalization_aware() {
            return Ok(true);
        }
        encoder
            .chain_needs_normalization(format, context)
            .unwrap_or(Ok(false))
    }
}

impl EncoderInterface for ChainEncoder {
    fn encode(&self, data: &Value, format: &str, context: &Context) -> Result<PhpString> {
        self.get_encoder(format, context)?
            .encode(data, format, context)
    }

    fn supports_encoding(&self, format: &str, context: &Context) -> bool {
        self.get_encoder(format, context).is_ok()
    }

    fn is_context_aware(&self) -> bool {
        true
    }

    fn chain_needs_normalization(&self, format: &str, context: &Context) -> Option<Result<bool>> {
        Some(self.needs_normalization(format, context))
    }
}

impl SerializerComponent for ChainEncoder {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\Encoder\\ChainEncoder".to_owned()
    }

    fn as_encoder(&self) -> Option<&dyn EncoderInterface> {
        Some(self)
    }
}

/// `ChainDecoder`.
#[derive(Debug)]
pub struct ChainDecoder {
    decoders: Vec<Component>,
    decoder_by_format: RwLock<HashMap<String, usize>>,
}

impl ChainDecoder {
    /// `new ChainDecoder($decoders)`: the components that are decoders.
    pub fn new(decoders: Vec<Component>) -> Self {
        Self {
            decoders,
            decoder_by_format: RwLock::new(HashMap::new()),
        }
    }

    fn get_decoder(&self, format: &str, context: &Context) -> Result<&dyn DecoderInterface> {
        let cached = self
            .decoder_by_format
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(format)
            .copied();
        if let Some(decoder) = cached
            .and_then(|i| self.decoders.get(i))
            .and_then(|c| c.as_decoder())
        {
            return Ok(decoder);
        }
        let mut cache = true;
        for (i, component) in self.decoders.iter().enumerate() {
            let Some(decoder) = component.as_decoder() else {
                continue;
            };
            cache = cache && !decoder.is_context_aware();
            if decoder.supports_decoding(format, context) {
                if cache {
                    self.decoder_by_format
                        .write()
                        .unwrap_or_else(PoisonError::into_inner)
                        .insert(format.to_owned(), i);
                }
                return Ok(decoder);
            }
        }
        Err(Error::runtime(format!(
            "No decoder found for format \"{format}\"."
        )))
    }
}

impl DecoderInterface for ChainDecoder {
    fn decode(&self, data: &[u8], format: &str, context: &Context) -> Result<Value> {
        self.get_decoder(format, context)?
            .decode(data, format, context)
    }

    fn supports_decoding(&self, format: &str, context: &Context) -> bool {
        self.get_decoder(format, context).is_ok()
    }

    fn is_context_aware(&self) -> bool {
        true
    }
}

impl SerializerComponent for ChainDecoder {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\Encoder\\ChainDecoder".to_owned()
    }

    fn as_decoder(&self) -> Option<&dyn DecoderInterface> {
        Some(self)
    }
}

/// `JsonEncoder::FORMAT`.
pub const JSON_FORMAT: &str = "json";

/// `$context[$key] ?? $defaultContext[$key]`.
fn context_option<'a>(context: &'a Context, default: &'a Context, key: &str) -> Option<&'a Value> {
    match context.get(&Key::from(key)) {
        Some(value) if !matches!(value, Value::Null) => Some(value),
        _ => default.get(&Key::from(key)),
    }
}

/// `$value` as an int option (PHP passes it to an `int` parameter).
fn int_option(value: Option<&Value>) -> i64 {
    value.map_or(0, php2rs_compatibility_tools::value::ops::to_int)
}

/// `new \JsonException($error->message(), $error->code())`.
fn json_exception(error: json::JsonError) -> Thrown {
    Thrown::new("JsonException", error.message(), error.code())
}

/// `new NotEncodableValueException($e->getMessage(), 0, $e)`.
fn not_encodable_from(thrown: Thrown) -> Error {
    Error::not_encodable(thrown.message.to_string_lossy()).with_previous(Error::php(thrown))
}

/// `JsonEncode`.
#[derive(Debug, Clone)]
pub struct JsonEncode {
    default_context: Context,
}

impl JsonEncode {
    /// `JsonEncode::OPTIONS`.
    pub const OPTIONS: &'static str = "json_encode_options";

    /// `new JsonEncode($defaultContext)`.
    pub fn new(default_context: &Context) -> Self {
        let mut defaults = PhpArray::new();
        defaults.insert(
            Key::from(Self::OPTIONS),
            Value::Int(JSON_PRESERVE_ZERO_FRACTION),
        );
        Self {
            default_context: array_merge_context(&defaults, default_context),
        }
    }
}

impl Default for JsonEncode {
    fn default() -> Self {
        Self::new(&PhpArray::new())
    }
}

impl EncoderInterface for JsonEncode {
    fn encode(&self, data: &Value, _format: &str, context: &Context) -> Result<PhpString> {
        let options = int_option(context_option(
            context,
            &self.default_context,
            Self::OPTIONS,
        ));
        let encoded = match json::encode(data, options, 512) {
            Ok(encoded) => encoded,
            Err(EncodeFailure::Json { error, previous }) => {
                let mut thrown = json_exception(error);
                if let Some(previous) = previous {
                    thrown = thrown.append_previous(previous);
                }
                return Err(not_encodable_from(thrown));
            }
            Err(EncodeFailure::Thrown(thrown)) => return Err(Error::php(thrown)),
        };
        if options & JSON_THROW_ON_ERROR != 0 {
            return Ok(PhpString::from(encoded.json.unwrap_or_default()));
        }
        if let Some(error) = encoded.error
            && (encoded.json.is_none() || options & json::JSON_PARTIAL_OUTPUT_ON_ERROR == 0)
        {
            return Err(Error::not_encodable(error.message()));
        }
        Ok(PhpString::from(encoded.json.unwrap_or_default()))
    }

    fn supports_encoding(&self, format: &str, _context: &Context) -> bool {
        format == JSON_FORMAT
    }
}

/// `JsonDecode`.
#[derive(Debug, Clone)]
pub struct JsonDecode {
    default_context: Context,
}

impl JsonDecode {
    /// `JsonDecode::ASSOCIATIVE`.
    pub const ASSOCIATIVE: &'static str = "json_decode_associative";
    /// `JsonDecode::DETAILED_ERROR_MESSAGES`.
    pub const DETAILED_ERROR_MESSAGES: &'static str = "json_decode_detailed_errors";
    /// `JsonDecode::OPTIONS`.
    pub const OPTIONS: &'static str = "json_decode_options";
    /// `JsonDecode::RECURSION_DEPTH`.
    pub const RECURSION_DEPTH: &'static str = "json_decode_recursion_depth";

    /// `JSON_OBJECT_AS_ARRAY`.
    const JSON_OBJECT_AS_ARRAY: i64 = 1;
    /// `JSON_BIGINT_AS_STRING`.
    const JSON_BIGINT_AS_STRING: i64 = 2;

    /// `new JsonDecode($defaultContext)`.
    pub fn new(default_context: &Context) -> Self {
        let mut defaults = PhpArray::new();
        defaults.insert(Key::from(Self::ASSOCIATIVE), Value::Bool(false));
        defaults.insert(Key::from(Self::DETAILED_ERROR_MESSAGES), Value::Bool(false));
        defaults.insert(Key::from(Self::OPTIONS), Value::Int(0));
        defaults.insert(Key::from(Self::RECURSION_DEPTH), Value::Int(512));
        Self {
            default_context: array_merge_context(&defaults, default_context),
        }
    }
}

impl Default for JsonDecode {
    fn default() -> Self {
        Self::new(&PhpArray::new())
    }
}

impl DecoderInterface for JsonDecode {
    fn decode(&self, data: &[u8], _format: &str, context: &Context) -> Result<Value> {
        let defaults = &self.default_context;
        let associative = context_option(context, defaults, Self::ASSOCIATIVE).cloned();
        let depth = int_option(context_option(context, defaults, Self::RECURSION_DEPTH));
        let options = int_option(context_option(context, defaults, Self::OPTIONS));
        // `json_decode($data, null, ...)` reads JSON_OBJECT_AS_ARRAY.
        let assoc = match associative {
            None | Some(Value::Null) => options & Self::JSON_OBJECT_AS_ARRAY != 0,
            Some(value) => value.is_truthy(),
        };
        if depth <= 0 {
            return Err(Error::php(Thrown::new(
                "ValueError",
                "json_decode(): Argument #3 ($depth) must be greater than 0",
                0,
            )));
        }
        let depth = usize::try_from(depth).unwrap_or(usize::MAX);
        let bigint = options & Self::JSON_BIGINT_AS_STRING != 0;
        let decoded = if assoc {
            json::decode_assoc(data, depth, bigint)
        } else {
            json::decode_object(data, depth, bigint)
        };
        match decoded {
            Ok(value) => Ok(value),
            Err(error) if options & JSON_THROW_ON_ERROR != 0 => {
                Err(not_encodable_from(json_exception(error)))
            }
            Err(error) => {
                let detailed = context_option(context, defaults, Self::DETAILED_ERROR_MESSAGES)
                    .is_some_and(Value::is_truthy);
                if detailed {
                    return Err(detailed_error(data, error.message()));
                }
                Err(Error::not_encodable(error.message()))
            }
        }
    }

    fn supports_decoding(&self, format: &str, _context: &Context) -> bool {
        format == JSON_FORMAT
    }
}

/// The `json_decode_detailed_errors` exception: the message of
/// `(new JsonParser())->lint($data)`, or `json_last_error_msg()` when the
/// lint finds nothing.
#[cfg(feature = "jsonlint")]
fn detailed_error(data: &[u8], error_message: &str) -> Error {
    let message = match json_lint::JsonParser::new().lint(data, 0) {
        Ok(Some(exception)) => String::from_utf8_lossy(exception.message()).into_owned(),
        Ok(None) => String::new(),
        Err(error) => String::from_utf8_lossy(&error.message()).into_owned(),
    };
    if message.is_empty() {
        Error::not_encodable(error_message)
    } else {
        Error::not_encodable(message)
    }
}

/// Without seld/jsonlint (feature `jsonlint` off): the
/// `UnsupportedException` of upstream's `class_exists()` check.
#[cfg(not(feature = "jsonlint"))]
fn detailed_error(_data: &[u8], _error_message: &str) -> Error {
    Error::new(
        Class::Unsupported,
        format!(
            "Enabling \"{}\" serializer option requires seld/jsonlint. Try running \"composer require seld/jsonlint\".",
            JsonDecode::DETAILED_ERROR_MESSAGES
        ),
    )
}

/// `JsonEncoder`.
#[derive(Debug, Clone)]
pub struct JsonEncoder {
    encoding_impl: JsonEncode,
    decoding_impl: JsonDecode,
    default_context: Context,
}

impl JsonEncoder {
    /// `JsonEncoder::FORMAT`.
    pub const FORMAT: &'static str = JSON_FORMAT;

    /// `new JsonEncoder($encodingImpl, $decodingImpl, $defaultContext)`.
    pub fn new(
        encoding_impl: Option<JsonEncode>,
        decoding_impl: Option<JsonDecode>,
        default_context: &Context,
    ) -> Self {
        let mut defaults = PhpArray::new();
        defaults.insert(Key::from(JsonDecode::ASSOCIATIVE), Value::Bool(true));
        let default_context = array_merge_context(&defaults, default_context);
        Self {
            encoding_impl: encoding_impl.unwrap_or_else(|| JsonEncode::new(&default_context)),
            decoding_impl: decoding_impl.unwrap_or_else(|| JsonDecode::new(&default_context)),
            default_context,
        }
    }
}

impl Default for JsonEncoder {
    fn default() -> Self {
        Self::new(None, None, &PhpArray::new())
    }
}

impl SerializerComponent for JsonEncode {
    fn default_context(&self) -> Option<PhpArray> {
        Some(self.default_context.clone())
    }

    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\Encoder\\JsonEncode".to_owned()
    }

    fn as_encoder(&self) -> Option<&dyn EncoderInterface> {
        Some(self)
    }
}

impl SerializerComponent for JsonDecode {
    fn default_context(&self) -> Option<PhpArray> {
        Some(self.default_context.clone())
    }

    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\Encoder\\JsonDecode".to_owned()
    }

    fn as_decoder(&self) -> Option<&dyn DecoderInterface> {
        Some(self)
    }
}

impl EncoderInterface for JsonEncoder {
    fn encode(&self, data: &Value, _format: &str, context: &Context) -> Result<PhpString> {
        let context = array_merge_context(&self.default_context, context);
        self.encoding_impl.encode(data, Self::FORMAT, &context)
    }

    fn supports_encoding(&self, format: &str, _context: &Context) -> bool {
        format == Self::FORMAT
    }
}

impl DecoderInterface for JsonEncoder {
    fn decode(&self, data: &[u8], _format: &str, context: &Context) -> Result<Value> {
        let context = array_merge_context(&self.default_context, context);
        self.decoding_impl.decode(data, Self::FORMAT, &context)
    }

    fn supports_decoding(&self, format: &str, _context: &Context) -> bool {
        format == Self::FORMAT
    }
}

impl SerializerComponent for JsonEncoder {
    fn default_context(&self) -> Option<PhpArray> {
        Some(self.default_context.clone())
    }

    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\Encoder\\JsonEncoder".to_owned()
    }

    fn as_encoder(&self) -> Option<&dyn EncoderInterface> {
        Some(self)
    }

    fn as_decoder(&self) -> Option<&dyn DecoderInterface> {
        Some(self)
    }
}
