//! TraceableSerializerTest.php at symfony/serializer. The test file's own
//! `Serializer` class (every method returns its past participle, every
//! `supports*()` true) is [`Nested::past_participles`]. The caller is the
//! Rust code that called the traceable serializer (see `debug.rs`), so
//! the caller tests check `file!()` and `line!()` of the call.
//!
//! Upstream: symfony/serializer Tests/Debug/TraceableSerializerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_serializer::SerializerInterface;
use php2rs_rustfony_serializer::data_collector::{SerializerDataCollector, TraceCollector};
use php2rs_rustfony_serializer::debug::TraceableSerializer;
use php2rs_rustfony_serializer::encoder::{DecoderInterface, EncoderInterface};
use php2rs_rustfony_serializer::normalizer::{DenormalizerInterface, NormalizerInterface};
use symfony_http_kernel::data_collector::LateDataCollectorInterface;

use super::{Interfaces, Nested, Recorder, unique_name};

const ALL: Interfaces = Interfaces {
    serializer: true,
    normalizer: true,
    denormalizer: true,
    encoder: true,
    decoder: true,
};

/// The six methods, called as upstream's tests call them.
fn call_all(serializer: &TraceableSerializer) {
    let data = Value::from("data");
    let context = PhpArray::new();
    serializer.serialize(&data, "format", &context).unwrap();
    serializer
        .deserialize(&data, "type", "format", &context)
        .unwrap();
    serializer
        .normalize(&data, Some("format"), &context)
        .unwrap();
    serializer
        .denormalize(data.clone(), "type", Some("format"), &context)
        .unwrap();
    serializer.encode(&data, "format", &context).unwrap();
    serializer.decode(b"data", "format", &context).unwrap();
}

#[test]
fn testForwardsToSerializer() {
    let serializer = Nested::past_participles("MockObject_Serializer", ALL);

    let traceable_serializer = TraceableSerializer::new(
        serializer.clone(),
        Arc::new(SerializerDataCollector::new()),
        "default",
    )
    .unwrap();

    let data = Value::from("data");
    let context = PhpArray::new();
    assert_eq!(
        PhpString::from("serialized"),
        traceable_serializer
            .serialize(&data, "format", &context)
            .unwrap()
    );
    assert_eq!(
        Value::from("deserialized"),
        traceable_serializer
            .deserialize(&data, "type", "format", &context)
            .unwrap()
    );
    assert_eq!(
        Value::from("normalized"),
        traceable_serializer
            .normalize(&data, Some("format"), &context)
            .unwrap()
    );
    assert_eq!(
        Value::from("denormalized"),
        traceable_serializer
            .denormalize(data.clone(), "type", Some("format"), &context)
            .unwrap()
    );
    assert_eq!(
        PhpString::from("encoded"),
        traceable_serializer
            .encode(&data, "format", &context)
            .unwrap()
    );
    assert_eq!(
        Value::from("decoded"),
        traceable_serializer
            .decode(b"data", "format", &context)
            .unwrap()
    );

    let calls = serializer.calls();
    let methods: Vec<&str> = calls.iter().map(|call| call.method).collect();
    assert_eq!(
        vec![
            "serialize",
            "deserialize",
            "normalize",
            "denormalize",
            "encode",
            "decode"
        ],
        methods
    );
    for call in &calls {
        let (context, arguments) = call.arguments.split_last().unwrap();
        assert!(matches!(context, Value::Array(_)));
        let expected: Vec<Value> = if matches!(call.method, "deserialize" | "denormalize") {
            vec![
                Value::from("data"),
                Value::from("type"),
                Value::from("format"),
            ]
        } else {
            vec![Value::from("data"), Value::from("format")]
        };
        assert_eq!(expected, arguments, "{}", call.method);
    }
}

#[test]
fn testCollectData() {
    let serializer_name = unique_name();

    let data_collector = Arc::new(Recorder::default());

    let traceable_serializer = TraceableSerializer::new(
        Nested::past_participles(
            "Symfony\\Component\\Serializer\\Tests\\Debug\\Serializer",
            ALL,
        ),
        data_collector.clone(),
        &serializer_name,
    )
    .unwrap();

    call_all(&traceable_serializer);

    let calls = data_collector.calls();
    let methods: Vec<&str> = calls.iter().map(|call| call.method).collect();
    assert_eq!(
        vec![
            "collectSerialize",
            "collectDeserialize",
            "collectNormalize",
            "collectDenormalize",
            "collectEncode",
            "collectDecode",
        ],
        methods
    );
    for call in &calls {
        let n = call.arguments.len();
        let (head, tail) = call.arguments.split_at(n - 3);
        let expected: Vec<Value> =
            if matches!(call.method, "collectDeserialize" | "collectDenormalize") {
                vec![
                    Value::from("data"),
                    Value::from("type"),
                    Value::from("format"),
                ]
            } else {
                vec![Value::from("data"), Value::from("format")]
            };
        assert_eq!(expected, head, "{}", call.method);
        // isArray(), isFloat(), isArray()
        assert!(matches!(tail[0], Value::Array(_)));
        assert!(matches!(tail[1], Value::Float(_)));
        assert!(matches!(tail[2], Value::Array(_)));
        assert_ne!("", call.trace_id);
        assert_eq!(serializer_name, call.name);
    }
}

#[test]
fn testAddDebugTraceIdInContext() {
    let serializer = Nested::checking_trace_id("MockObject_Serializer", ALL);

    let traceable_serializer = TraceableSerializer::new(
        serializer.clone(),
        Arc::new(SerializerDataCollector::new()),
        "default",
    )
    .unwrap();

    call_all(&traceable_serializer);
    assert_eq!(6, serializer.calls().len());
}

/// `$collector->getData()['normalize'][0]['caller']` after
/// `lateCollect()`.
fn normalize_caller(collector: Arc<SerializerDataCollector>) -> Value {
    let mut collector = Arc::into_inner(collector).unwrap();
    collector.late_collect();
    let data = collector.get_data(None);
    let Some(Value::Array(normalize)) = data.get(&"normalize".into()) else {
        panic!("no normalize data");
    };
    let Some(Value::Array(first)) = normalize.get(&0.into()) else {
        panic!("no normalize call");
    };
    first.get(&"caller".into()).unwrap().clone()
}

fn expected_caller(line: u32) -> Value {
    Value::Array(php_array![
        "name" => "traceable_serializer_test.rs",
        "file" => file!(),
        "line" => i64::from(line),
    ])
}

fn new_serializer(collector: &Arc<SerializerDataCollector>) -> TraceableSerializer {
    let serializer =
        php2rs_rustfony_serializer::Serializer::new(Vec::new(), Vec::new(), PhpArray::new())
            .unwrap();
    let collector: Arc<dyn TraceCollector> = collector.clone();
    TraceableSerializer::new(serializer, collector, "default").unwrap()
}

#[test]
fn testCollectedCaller() {
    let collector = Arc::new(SerializerDataCollector::new());
    let traceable_serializer = new_serializer(&collector);

    let (data, context) = (Value::from("data"), PhpArray::new());
    let result = traceable_serializer.normalize(&data, None, &context);
    let line = line!() - 1;
    result.unwrap();
    drop(traceable_serializer);

    assert_eq!(expected_caller(line), normalize_caller(collector));
}

#[test]
fn testCollectedCallerFromArrayMap() {
    let collector = Arc::new(SerializerDataCollector::new());
    let traceable_serializer = new_serializer(&collector);

    let (data, c) = ([Value::from("data")], PhpArray::new());
    // the line of the call, read where the call is
    let results: Vec<_> = data
        .iter()
        .map(|d| (traceable_serializer.normalize(d, None, &c), line!()))
        .collect();
    let line = results[0].1;
    assert!(results.iter().all(|(result, _)| result.is_ok()));
    drop(traceable_serializer);

    assert_eq!(expected_caller(line), normalize_caller(collector));
}
