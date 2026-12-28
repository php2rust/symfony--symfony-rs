//! ChainEncoderTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Encoder/ChainEncoderTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_serializer::encoder::{ChainEncoder, EncoderInterface};
use php2rs_rustfony_serializer::exception::Class;
use php2rs_rustfony_serializer::{Component, Context, Result, SerializerComponent};

use super::{MAP_1, MAP_2, ReturnMap, array, foo_context, lookup};

const FORMAT_1: &str = "format1";
const FORMAT_2: &str = "format2";
const FORMAT_3: &str = "format3";

/// A stub of `ContextAwareEncoderInterface` or `EncoderInterface`.
#[derive(Debug)]
struct EncoderStub {
    map: &'static ReturnMap,
    context_aware: bool,
    result: &'static str,
    encode_calls: AtomicUsize,
}

impl EncoderStub {
    fn new(map: &'static ReturnMap, context_aware: bool, result: &'static str) -> Arc<Self> {
        Arc::new(Self {
            map,
            context_aware,
            result,
            encode_calls: AtomicUsize::new(0),
        })
    }
}

impl EncoderInterface for EncoderStub {
    fn encode(&self, _data: &Value, _format: &str, _context: &Context) -> Result<PhpString> {
        self.encode_calls.fetch_add(1, Ordering::SeqCst);
        Ok(PhpString::from(self.result))
    }

    fn supports_encoding(&self, format: &str, context: &Context) -> bool {
        lookup(self.map, format, context)
    }

    fn is_context_aware(&self) -> bool {
        self.context_aware
    }
}

impl SerializerComponent for EncoderStub {
    fn debug_type(&self) -> String {
        "EncoderInterface".to_owned()
    }

    fn as_encoder(&self) -> Option<&dyn EncoderInterface> {
        Some(self)
    }
}

/// `createEncoder1()`.
fn create_encoder_1(result: &'static str) -> Arc<EncoderStub> {
    EncoderStub::new(&MAP_1, true, result)
}

/// `createEncoder2()`.
fn create_encoder_2(result: &'static str) -> Arc<EncoderStub> {
    EncoderStub::new(&MAP_2, false, result)
}

fn chain(encoders: &[Arc<EncoderStub>]) -> ChainEncoder {
    ChainEncoder::new(
        encoders
            .iter()
            .map(|encoder| Arc::clone(encoder) as Component)
            .collect(),
    )
}

/// `NormalizationAwareEncoder`.
#[derive(Debug)]
struct NormalizationAwareEncoder;

impl EncoderInterface for NormalizationAwareEncoder {
    fn encode(&self, _data: &Value, _format: &str, _context: &Context) -> Result<PhpString> {
        Ok(PhpString::from(""))
    }

    fn supports_encoding(&self, _format: &str, _context: &Context) -> bool {
        true
    }

    fn is_normalization_aware(&self) -> bool {
        true
    }
}

impl SerializerComponent for NormalizationAwareEncoder {
    fn debug_type(&self) -> String {
        "NormalizationAwareEncoder".to_owned()
    }

    fn as_encoder(&self) -> Option<&dyn EncoderInterface> {
        Some(self)
    }
}

fn encode(chain: &ChainEncoder, format: &str, context: &PhpArray) -> String {
    chain
        .encode(&Value::from(""), format, context)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

#[test]
fn testSupportsEncoding() {
    let chain_encoder = chain(&[create_encoder_1("result1"), create_encoder_2("result2")]);
    let empty = PhpArray::new();

    assert!(chain_encoder.supports_encoding(FORMAT_1, &empty));
    assert_eq!(encode(&chain_encoder, FORMAT_1, &empty), "result1");

    assert!(chain_encoder.supports_encoding(FORMAT_2, &empty));
    assert_eq!(encode(&chain_encoder, FORMAT_2, &empty), "result2");

    assert!(!chain_encoder.supports_encoding(FORMAT_3, &empty));

    assert!(chain_encoder.supports_encoding(FORMAT_3, &foo_context("bar")));
    assert_eq!(
        encode(&chain_encoder, FORMAT_3, &foo_context("bar")),
        "result1"
    );

    assert!(chain_encoder.supports_encoding(FORMAT_3, &foo_context("bar2")));
    assert_eq!(
        encode(&chain_encoder, FORMAT_3, &foo_context("bar2")),
        "result2"
    );
}

#[test]
fn testEncode() {
    let encoder_1 = create_encoder_1("");
    let encoder_2 = create_encoder_2("foo:123");
    let chain_encoder = chain(&[Arc::clone(&encoder_1), Arc::clone(&encoder_2)]);

    let data = Value::Array(array(&[("foo", Value::Int(123))]));
    assert_eq!(
        chain_encoder
            .encode(&data, FORMAT_2, &PhpArray::new())
            .unwrap()
            .to_string_lossy(),
        "foo:123"
    );
    assert_eq!(encoder_1.encode_calls.load(Ordering::SeqCst), 0);
    assert_eq!(encoder_2.encode_calls.load(Ordering::SeqCst), 1);
}

#[test]
fn testEncodeUnsupportedFormat() {
    let chain_encoder = chain(&[create_encoder_1(""), create_encoder_2("")]);
    let data = Value::Array(array(&[("foo", Value::Int(123))]));
    let error = chain_encoder
        .encode(&data, FORMAT_3, &PhpArray::new())
        .unwrap_err();
    assert_eq!(error.class, Class::Runtime);
}

#[test]
fn testNeedsNormalizationBasic() {
    let chain_encoder = chain(&[create_encoder_1(""), create_encoder_2("")]);

    assert!(
        chain_encoder
            .needs_normalization(FORMAT_1, &PhpArray::new())
            .unwrap()
    );
    assert!(
        chain_encoder
            .needs_normalization(FORMAT_2, &PhpArray::new())
            .unwrap()
    );
}

#[test]
fn testNeedsNormalizationNormalizationAware() {
    let sut = ChainEncoder::new(vec![Arc::new(NormalizationAwareEncoder) as Component]);

    assert!(!sut.needs_normalization(FORMAT_1, &PhpArray::new()).unwrap());
}

/// `createStub(TraceableEncoder::class)` with `needsNormalization()` and
/// `supportsEncoding()` configured.
#[derive(Debug)]
struct TraceableEncoderStub {
    needs_normalization: bool,
}

impl EncoderInterface for TraceableEncoderStub {
    fn encode(&self, _data: &Value, _format: &str, _context: &Context) -> Result<PhpString> {
        Ok(PhpString::from(""))
    }

    fn supports_encoding(&self, _format: &str, _context: &Context) -> bool {
        true
    }

    fn traceable_needs_normalization(&self) -> Option<bool> {
        Some(self.needs_normalization)
    }
}

impl SerializerComponent for TraceableEncoderStub {
    fn debug_type(&self) -> String {
        "MockObject_TraceableEncoder".to_owned()
    }

    fn as_encoder(&self) -> Option<&dyn EncoderInterface> {
        Some(self)
    }
}

#[test]
fn testNeedsNormalizationTraceableEncoder() {
    let traceable_encoder: Component = Arc::new(TraceableEncoderStub {
        needs_normalization: true,
    });

    assert!(
        ChainEncoder::new(vec![traceable_encoder])
            .needs_normalization("format", &PhpArray::new())
            .unwrap()
    );

    let traceable_encoder: Component = Arc::new(TraceableEncoderStub {
        needs_normalization: false,
    });

    assert!(
        !ChainEncoder::new(vec![traceable_encoder])
            .needs_normalization("format", &PhpArray::new())
            .unwrap()
    );
}
