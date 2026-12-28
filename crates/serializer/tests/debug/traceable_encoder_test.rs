//! Upstream: symfony/serializer Tests/Debug/TraceableEncoderTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_serializer::data_collector::SerializerDataCollector;
use php2rs_rustfony_serializer::debug::{DEBUG_TRACE_ID, TraceableEncoder};
use php2rs_rustfony_serializer::encoder::{DecoderInterface, EncoderInterface};

use super::{Call, Interfaces, Nested, Recorder, unique_name};

const ENCODER: Interfaces = Interfaces {
    serializer: false,
    normalizer: false,
    denormalizer: false,
    encoder: true,
    decoder: false,
};

const DECODER: Interfaces = Interfaces {
    serializer: false,
    normalizer: false,
    denormalizer: false,
    encoder: false,
    decoder: true,
};

fn collector() -> Arc<SerializerDataCollector> {
    Arc::new(SerializerDataCollector::new())
}

#[test]
fn testForwardsToEncoder() {
    let encoder = Nested::returning(
        "MockObject_EncoderInterface",
        ENCODER,
        Value::from("encoded"),
    );
    let decoder = Nested::returning(
        "MockObject_DecoderInterface",
        DECODER,
        Value::from("decoded"),
    );

    assert_eq!(
        PhpString::from("encoded"),
        TraceableEncoder::new(encoder.clone(), collector(), "default")
            .encode(&Value::from("data"), "format", &PhpArray::new())
            .unwrap()
    );
    assert_eq!(
        Value::from("decoded"),
        TraceableEncoder::new(decoder.clone(), collector(), "default")
            .decode(b"data", "format", &PhpArray::new())
            .unwrap()
    );
    let expected = |method| {
        vec![Call {
            method,
            arguments: vec![
                Value::from("data"),
                Value::from("format"),
                Value::Array(PhpArray::new()),
            ],
        }]
    };
    assert_eq!(expected("encode"), encoder.calls());
    assert_eq!(expected("decode"), decoder.calls());
}

#[test]
fn testCollectEncodingData() {
    let serializer_name = unique_name();

    let encoder = Nested::new("MockObject_EncoderInterface", ENCODER);
    let decoder = Nested::new("MockObject_DecoderInterface", DECODER);

    let data_collector = Arc::new(Recorder::default());

    let context = php_array![DEBUG_TRACE_ID => "debug"];
    TraceableEncoder::new(encoder, data_collector.clone(), &serializer_name)
        .encode(&Value::from("data"), "format", &context)
        .unwrap();
    TraceableEncoder::new(decoder, data_collector.clone(), &serializer_name)
        .decode(b"data", "format", &context)
        .unwrap();

    let calls = data_collector.calls();
    assert_eq!(2, calls.len());
    assert_eq!("collectEncoding", calls[0].method);
    assert_eq!(
        Value::from("MockObject_EncoderInterface"),
        calls[0].arguments[0]
    );
    assert_eq!("collectDecoding", calls[1].method);
    assert_eq!(
        Value::from("MockObject_DecoderInterface"),
        calls[1].arguments[0]
    );
    for call in &calls {
        assert_eq!("debug", call.trace_id);
        assert!(matches!(call.arguments[1], Value::Float(_)));
        assert_eq!(serializer_name, call.name);
    }
}

#[test]
fn testNotCollectEncodingDataIfNoDebugTraceId() {
    let encoder = Nested::new("MockObject_EncoderInterface", ENCODER);
    let decoder = Nested::new("MockObject_DecoderInterface", DECODER);

    let data_collector = Arc::new(Recorder::default());

    TraceableEncoder::new(encoder, data_collector.clone(), "default")
        .encode(&Value::from("data"), "format", &PhpArray::new())
        .unwrap();
    TraceableEncoder::new(decoder, data_collector.clone(), "default")
        .decode(b"data", "format", &PhpArray::new())
        .unwrap();

    assert!(data_collector.calls().is_empty());
}

#[test]
fn testCannotEncodeIfNotEncoder() {
    let error = TraceableEncoder::new(
        Nested::new("MockObject_DecoderInterface", DECODER),
        collector(),
        "default",
    )
    .encode(&Value::from("data"), "format", &PhpArray::new())
    .unwrap_err();
    assert!(error.is_a("BadMethodCallException"));
}

#[test]
fn testCannotDecodeIfNotDecoder() {
    let error = TraceableEncoder::new(
        Nested::new("MockObject_EncoderInterface", ENCODER),
        collector(),
        "default",
    )
    .decode(b"data", "format", &PhpArray::new())
    .unwrap_err();
    assert!(error.is_a("BadMethodCallException"));
}

#[test]
fn testSupports() {
    let encoder = Nested::supporting("MockObject_EncoderInterface", ENCODER);
    let decoder = Nested::supporting("MockObject_DecoderInterface", DECODER);

    let traceable_encoder = TraceableEncoder::new(encoder, collector(), "default");
    let traceable_decoder = TraceableEncoder::new(decoder, collector(), "default");

    let context = PhpArray::new();
    assert!(traceable_encoder.supports_encoding("data", &context));
    assert!(traceable_decoder.supports_decoding("data", &context));
    assert!(!traceable_encoder.supports_decoding("data", &context));
    assert!(!traceable_decoder.supports_encoding("data", &context));
}
