//! ChainDecoderTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Encoder/ChainDecoderTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_serializer::encoder::{ChainDecoder, DecoderInterface};
use php2rs_rustfony_serializer::exception::Class;
use php2rs_rustfony_serializer::{Component, Context, Result, SerializerComponent};

use super::{MAP_1, MAP_2, ReturnMap, foo_context, lookup};

const FORMAT_1: &str = "format1";
const FORMAT_2: &str = "format2";
const FORMAT_3: &str = "format3";

/// A stub of `ContextAwareDecoderInterface` or `DecoderInterface`.
#[derive(Debug)]
struct DecoderStub {
    map: &'static ReturnMap,
    context_aware: bool,
    result: &'static str,
    decode_calls: AtomicUsize,
}

impl DecoderStub {
    fn new(map: &'static ReturnMap, context_aware: bool, result: &'static str) -> Arc<Self> {
        Arc::new(Self {
            map,
            context_aware,
            result,
            decode_calls: AtomicUsize::new(0),
        })
    }
}

impl DecoderInterface for DecoderStub {
    fn decode(&self, _data: &[u8], _format: &str, _context: &Context) -> Result<Value> {
        self.decode_calls.fetch_add(1, Ordering::SeqCst);
        Ok(Value::from(self.result))
    }

    fn supports_decoding(&self, format: &str, context: &Context) -> bool {
        lookup(self.map, format, context)
    }

    fn is_context_aware(&self) -> bool {
        self.context_aware
    }
}

impl SerializerComponent for DecoderStub {
    fn debug_type(&self) -> String {
        "DecoderInterface".to_owned()
    }

    fn as_decoder(&self) -> Option<&dyn DecoderInterface> {
        Some(self)
    }
}

/// `createDecoder1()`.
fn create_decoder_1(result: &'static str) -> Arc<DecoderStub> {
    DecoderStub::new(&MAP_1, true, result)
}

/// `createDecoder2()`.
fn create_decoder_2(result: &'static str) -> Arc<DecoderStub> {
    DecoderStub::new(&MAP_2, false, result)
}

fn chain(decoders: &[Arc<DecoderStub>]) -> ChainDecoder {
    ChainDecoder::new(
        decoders
            .iter()
            .map(|decoder| Arc::clone(decoder) as Component)
            .collect(),
    )
}

fn decode(chain: &ChainDecoder, format: &str, context: &PhpArray) -> Value {
    chain.decode(b"", format, context).unwrap()
}

#[test]
fn testSupportsDecoding() {
    let chain_decoder = chain(&[create_decoder_1("result1"), create_decoder_2("result2")]);
    let empty = PhpArray::new();

    assert!(chain_decoder.supports_decoding(FORMAT_1, &empty));
    assert_eq!(
        decode(&chain_decoder, FORMAT_1, &empty),
        Value::from("result1")
    );

    assert!(chain_decoder.supports_decoding(FORMAT_2, &empty));
    assert_eq!(
        decode(&chain_decoder, FORMAT_2, &empty),
        Value::from("result2")
    );

    assert!(!chain_decoder.supports_decoding(FORMAT_3, &empty));

    assert!(chain_decoder.supports_decoding(FORMAT_3, &foo_context("bar")));
    assert_eq!(
        decode(&chain_decoder, FORMAT_3, &foo_context("bar")),
        Value::from("result1")
    );

    assert!(chain_decoder.supports_decoding(FORMAT_3, &foo_context("bar2")));
    assert_eq!(
        decode(&chain_decoder, FORMAT_3, &foo_context("bar2")),
        Value::from("result2")
    );
}

#[test]
fn testDecode() {
    let decoder_1 = create_decoder_1("");
    let decoder_2 = create_decoder_2("");
    let chain_decoder = chain(&[Arc::clone(&decoder_1), Arc::clone(&decoder_2)]);

    chain_decoder
        .decode(b"string_to_decode", FORMAT_2, &PhpArray::new())
        .unwrap();
    assert_eq!(decoder_1.decode_calls.load(Ordering::SeqCst), 0);
    assert_eq!(decoder_2.decode_calls.load(Ordering::SeqCst), 1);
}

#[test]
fn testDecodeUnsupportedFormat() {
    let chain_decoder = chain(&[create_decoder_1(""), create_decoder_2("")]);
    let error = chain_decoder
        .decode(b"string_to_decode", FORMAT_3, &PhpArray::new())
        .unwrap_err();
    assert_eq!(error.class, Class::Runtime);
}
