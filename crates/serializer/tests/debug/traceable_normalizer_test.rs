//! Upstream: symfony/serializer Tests/Debug/TraceableNormalizerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_serializer::data_collector::SerializerDataCollector;
use php2rs_rustfony_serializer::debug::{DEBUG_TRACE_ID, TraceableNormalizer};
use php2rs_rustfony_serializer::normalizer::{DenormalizerInterface, NormalizerInterface};

use super::{Call, Interfaces, Nested, Recorder, unique_name};

const NORMALIZER: Interfaces = Interfaces {
    serializer: false,
    normalizer: true,
    denormalizer: false,
    encoder: false,
    decoder: false,
};

const DENORMALIZER: Interfaces = Interfaces {
    serializer: false,
    normalizer: false,
    denormalizer: true,
    encoder: false,
    decoder: false,
};

fn collector() -> Arc<SerializerDataCollector> {
    Arc::new(SerializerDataCollector::new())
}

#[test]
fn testForwardsToNormalizer() {
    let normalizer = Nested::returning(
        "MockObject_NormalizerInterface",
        NORMALIZER,
        Value::from("normalized"),
    );
    let denormalizer = Nested::returning(
        "MockObject_DenormalizerInterface",
        DENORMALIZER,
        Value::from("denormalized"),
    );

    assert_eq!(
        Value::from("normalized"),
        TraceableNormalizer::new(normalizer.clone(), collector(), "default")
            .normalize(&Value::from("data"), Some("format"), &PhpArray::new())
            .unwrap()
    );
    assert_eq!(
        Value::from("denormalized"),
        TraceableNormalizer::new(denormalizer.clone(), collector(), "default")
            .denormalize(
                Value::from("data"),
                "type",
                Some("format"),
                &PhpArray::new()
            )
            .unwrap()
    );
    assert_eq!(
        vec![Call {
            method: "normalize",
            arguments: vec![
                Value::from("data"),
                Value::from("format"),
                Value::Array(PhpArray::new())
            ],
        }],
        normalizer.calls()
    );
    assert_eq!(
        vec![Call {
            method: "denormalize",
            arguments: vec![
                Value::from("data"),
                Value::from("type"),
                Value::from("format"),
                Value::Array(PhpArray::new()),
            ],
        }],
        denormalizer.calls()
    );
}

#[test]
fn testCollectNormalizationData() {
    let serializer_name = unique_name();

    let normalizer = Nested::new("MockObject_NormalizerInterface", NORMALIZER);
    let denormalizer = Nested::new("MockObject_DenormalizerInterface", DENORMALIZER);

    let data_collector = Arc::new(Recorder::default());

    let context = php_array![DEBUG_TRACE_ID => "debug"];
    TraceableNormalizer::new(normalizer, data_collector.clone(), &serializer_name)
        .normalize(&Value::from("data"), Some("format"), &context)
        .unwrap();
    TraceableNormalizer::new(denormalizer, data_collector.clone(), &serializer_name)
        .denormalize(Value::from("data"), "type", Some("format"), &context)
        .unwrap();

    let calls = data_collector.calls();
    assert_eq!(2, calls.len());
    assert_eq!("collectNormalization", calls[0].method);
    assert_eq!(
        Value::from("MockObject_NormalizerInterface"),
        calls[0].arguments[0]
    );
    assert_eq!("collectDenormalization", calls[1].method);
    assert_eq!(
        Value::from("MockObject_DenormalizerInterface"),
        calls[1].arguments[0]
    );
    for call in &calls {
        assert_eq!("debug", call.trace_id);
        assert!(matches!(call.arguments[1], Value::Float(_)));
        assert_eq!(serializer_name, call.name);
    }
}

#[test]
fn testNotCollectNormalizationDataIfNoDebugTraceId() {
    let normalizer = Nested::new("MockObject_NormalizerInterface", NORMALIZER);
    let denormalizer = Nested::new("MockObject_DenormalizerInterface", DENORMALIZER);

    let data_collector = Arc::new(Recorder::default());

    TraceableNormalizer::new(normalizer, data_collector.clone(), "default")
        .normalize(&Value::from("data"), Some("format"), &PhpArray::new())
        .unwrap();
    TraceableNormalizer::new(denormalizer, data_collector.clone(), "default")
        .denormalize(
            Value::from("data"),
            "type",
            Some("format"),
            &PhpArray::new(),
        )
        .unwrap();

    assert!(data_collector.calls().is_empty());
}

#[test]
fn testCannotNormalizeIfNotNormalizer() {
    let error = TraceableNormalizer::new(
        Nested::new("MockObject_DenormalizerInterface", DENORMALIZER),
        collector(),
        "default",
    )
    .normalize(&Value::from("data"), None, &PhpArray::new())
    .unwrap_err();
    assert!(error.is_a("BadMethodCallException"));
}

#[test]
fn testCannotDenormalizeIfNotDenormalizer() {
    let error = TraceableNormalizer::new(
        Nested::new("MockObject_NormalizerInterface", NORMALIZER),
        collector(),
        "default",
    )
    .denormalize(Value::from("data"), "type", None, &PhpArray::new())
    .unwrap_err();
    assert!(error.is_a("BadMethodCallException"));
}

#[test]
fn testSupports() {
    let normalizer = Nested::supporting("MockObject_NormalizerInterface", NORMALIZER);
    let denormalizer = Nested::supporting("MockObject_DenormalizerInterface", DENORMALIZER);

    let traceable_normalizer = TraceableNormalizer::new(normalizer, collector(), "default");
    let traceable_denormalizer = TraceableNormalizer::new(denormalizer, collector(), "default");

    let data = Value::from("data");
    let context = PhpArray::new();
    assert!(
        traceable_normalizer
            .supports_normalization(&data, None, &context)
            .unwrap()
    );
    assert!(
        traceable_denormalizer
            .supports_denormalization(&data, "type", None, &context)
            .unwrap()
    );
    assert!(
        !traceable_normalizer
            .supports_denormalization(&data, "type", None, &context)
            .unwrap()
    );
    assert!(
        !traceable_denormalizer
            .supports_normalization(&data, None, &context)
            .unwrap()
    );
}
