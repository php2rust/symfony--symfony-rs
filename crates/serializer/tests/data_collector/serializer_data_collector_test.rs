//! SerializerDataCollectorTest.php at symfony/serializer.
//! `assertArrayHasKey('file')`/`('line')` hold: the keys are there, with
//! `false` (a ported class has no PHP source file).
//!
//! Upstream: symfony/serializer Tests/DataCollector/SerializerDataCollectorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_serializer::data_collector::{SerializerDataCollector, TraceCollector};
use php2rs_rustfony_serializer::debug::{
    TraceableEncoder, TraceableNormalizer, TraceableSerializer,
};
use php2rs_rustfony_serializer::encoder::JsonEncoder;
use php2rs_rustfony_serializer::normalizer::{
    DateTimeNormalizer, ObjectNormalizer, ObjectNormalizerArgs,
};
use php2rs_rustfony_serializer::{Serializer, SerializerInterface};
use symfony_http_kernel::data_collector::{DataCollectorInterface, LateDataCollectorInterface};
use symfony_var_dumper::Data;

const DATE_TIME_NORMALIZER: &str = "Symfony\\Component\\Serializer\\Normalizer\\DateTimeNormalizer";
const OBJECT_NORMALIZER: &str = "Symfony\\Component\\Serializer\\Normalizer\\ObjectNormalizer";
const BACKED_ENUM_NORMALIZER: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\BackedEnumNormalizer";
const JSON_ENCODER: &str = "Symfony\\Component\\Serializer\\Encoder\\JsonEncoder";
const CSV_ENCODER: &str = "Symfony\\Component\\Serializer\\Encoder\\CsvEncoder";

fn caller() -> PhpArray {
    php_array!["name" => "Foo.php", "file" => "src/Foo.php", "line" => 123]
}

fn context() -> PhpArray {
    php_array!["foo" => "bar"]
}

fn data() -> Value {
    Value::from("data")
}

/// `$array[$key]`.
fn at(value: &Value, key: impl Into<Key>) -> Value {
    let key = key.into();
    match value {
        Value::Array(array) => array
            .get(&key)
            .cloned()
            .unwrap_or_else(|| panic!("no key {key:?}")),
        other => panic!("not an array: {other:?}"),
    }
}

fn path(value: &Value, keys: &[&str]) -> Value {
    keys.iter().fold(value.clone(), |value, key| {
        if let Ok(index) = key.parse::<i64>() {
            at(&value, index)
        } else {
            at(&value, *key)
        }
    })
}

fn has_key(value: &Value, key: &str) -> bool {
    matches!(value, Value::Array(array) if array.get(&Key::from(key)).is_some())
}

/// `castCollectedData()`: the cloned `data` and `context` as values.
fn cast_collected_data(collected_data: &PhpArray) -> Value {
    let mut result = PhpArray::new();
    for (method, items) in collected_data.iter() {
        let mut list = PhpArray::new();
        if let Value::Array(items) = items {
            for item in items.values() {
                let Value::Array(mut item) = item.clone() else {
                    panic!("not an item");
                };
                let cloned = |key: &str, recursive: bool| {
                    let value = item.get(&Key::from(key)).cloned().unwrap_or(Value::Null);
                    Data::from_value(&value)
                        .expect("a Data")
                        .get_value(recursive)
                };
                let data = cloned("data", false);
                let context = cloned("context", true);
                item.insert("data", data);
                item.insert("context", context);
                let _ = list.push(Value::Array(item));
            }
        }
        result.insert(method.clone(), Value::Array(list));
    }
    Value::Array(result)
}

/// The item `castCollectedData()` gives for a call with no
/// normalization or encoding.
fn expected_item(ty: Option<&str>) -> Value {
    Value::Array(php_array![Value::Array(php_array![
        "data" => "data",
        "dataType" => "string",
        "type" => ty.map_or(Value::Null, Value::from),
        "format" => "format",
        "time" => 1.0,
        "context" => context(),
        "normalization" => PhpArray::new(),
        "encoding" => PhpArray::new(),
        "caller" => caller(),
        "name" => "default",
    ])])
}

#[test]
fn testCollectSerialize() {
    let mut data_collector = SerializerDataCollector::new();

    data_collector.collect_serialize(
        "traceIdOne",
        &data(),
        "format",
        &context(),
        1.0,
        &caller(),
        "default",
    );
    data_collector.collect_deserialize(
        "traceIdTwo",
        &data(),
        "type",
        "format",
        &context(),
        1.0,
        &caller(),
        "default",
    );

    data_collector.late_collect();
    let collected_data = cast_collected_data(&data_collector.get_data(None));

    assert_eq!(expected_item(None), at(&collected_data, "serialize"));
    assert_eq!(
        expected_item(Some("type")),
        at(&collected_data, "deserialize")
    );
}

#[test]
fn testCollectNormalize() {
    let mut data_collector = SerializerDataCollector::new();

    data_collector.collect_normalize(
        "traceIdOne",
        &data(),
        Some("format"),
        &context(),
        1.0,
        &caller(),
        "default",
    );
    data_collector.collect_denormalize(
        "traceIdTwo",
        &data(),
        "type",
        Some("format"),
        &context(),
        1.0,
        &caller(),
        "default",
    );

    data_collector.late_collect();
    let collected_data = cast_collected_data(&data_collector.get_data(None));

    assert_eq!(expected_item(None), at(&collected_data, "normalize"));
    assert_eq!(
        expected_item(Some("type")),
        at(&collected_data, "denormalize")
    );
}

#[test]
fn testCollectEncode() {
    let mut data_collector = SerializerDataCollector::new();

    data_collector.collect_encode(
        "traceIdOne",
        &data(),
        Some("format"),
        &context(),
        1.0,
        &caller(),
        "default",
    );
    data_collector.collect_decode(
        "traceIdTwo",
        &data(),
        Some("format"),
        &context(),
        1.0,
        &caller(),
        "default",
    );

    data_collector.late_collect();
    let collected_data = cast_collected_data(&data_collector.get_data(None));

    assert_eq!(expected_item(None), at(&collected_data, "encode"));
    assert_eq!(expected_item(None), at(&collected_data, "decode"));
}

/// The asserts of one method's main and nested calls.
fn assert_calls(
    collected: &Value,
    method: &str,
    main: &str,
    list: &str,
    first: (&str, &str),
    second: (&str, &str),
) {
    let item = path(collected, &[method, "0"]);
    assert_eq!(Value::Float(10.0), path(&item, &[main, "time"]));
    assert_eq!(Value::from(second.1), path(&item, &[main, "class"]));
    assert!(has_key(&at(&item, main), "file"));
    assert!(has_key(&at(&item, main), "line"));

    let nested = at(&at(&item, list), first.0);
    assert_eq!(Value::Float(3.0), at(&nested, "time"));
    assert_eq!(Value::Int(2), at(&nested, "calls"));
    assert_eq!(Value::from(first.1), at(&nested, "class"));
    assert!(has_key(&nested, "file"));
    assert!(has_key(&nested, "line"));

    let nested = at(&at(&item, list), second.0);
    assert_eq!(Value::Float(5.0), at(&nested, "time"));
    assert_eq!(Value::Int(1), at(&nested, "calls"));
    assert_eq!(Value::from(second.1), at(&nested, "class"));
    assert!(has_key(&nested, "file"));
    assert!(has_key(&nested, "line"));
}

#[test]
fn testCollectNormalization() {
    let mut data_collector = SerializerDataCollector::new();

    data_collector.collect_normalize(
        "traceIdOne",
        &data(),
        Some("format"),
        &context(),
        20.0,
        &caller(),
        "default",
    );
    data_collector.collect_denormalize(
        "traceIdTwo",
        &data(),
        "type",
        Some("format"),
        &context(),
        20.0,
        &caller(),
        "default",
    );

    data_collector.collect_normalization("traceIdOne", DATE_TIME_NORMALIZER, 1.0, "default");
    data_collector.collect_normalization("traceIdOne", DATE_TIME_NORMALIZER, 2.0, "default");
    data_collector.collect_normalization("traceIdOne", OBJECT_NORMALIZER, 5.0, "default");
    data_collector.collect_normalization("traceIdOne", OBJECT_NORMALIZER, 10.0, "default");

    data_collector.collect_normalization("traceIdTwo", DATE_TIME_NORMALIZER, 1.0, "default");
    data_collector.collect_normalization("traceIdTwo", DATE_TIME_NORMALIZER, 2.0, "default");
    data_collector.collect_normalization("traceIdTwo", OBJECT_NORMALIZER, 5.0, "default");
    data_collector.collect_normalization("traceIdTwo", OBJECT_NORMALIZER, 10.0, "default");

    data_collector.late_collect();
    let collected_data = Value::Array(data_collector.get_data(None));

    for method in ["normalize", "denormalize"] {
        assert_calls(
            &collected_data,
            method,
            "normalizer",
            "normalization",
            (DATE_TIME_NORMALIZER, "DateTimeNormalizer"),
            (OBJECT_NORMALIZER, "ObjectNormalizer"),
        );
    }
}

#[test]
fn testCollectEncoding() {
    let mut data_collector = SerializerDataCollector::new();

    data_collector.collect_encode(
        "traceIdOne",
        &data(),
        Some("format"),
        &context(),
        20.0,
        &caller(),
        "default",
    );
    data_collector.collect_decode(
        "traceIdTwo",
        &data(),
        Some("format"),
        &context(),
        20.0,
        &caller(),
        "default",
    );

    data_collector.collect_encoding("traceIdOne", JSON_ENCODER, 1.0, "default");
    data_collector.collect_encoding("traceIdOne", JSON_ENCODER, 2.0, "default");
    data_collector.collect_encoding("traceIdOne", CSV_ENCODER, 5.0, "default");
    data_collector.collect_encoding("traceIdOne", CSV_ENCODER, 10.0, "default");

    data_collector.collect_decoding("traceIdTwo", JSON_ENCODER, 1.0, "default");
    data_collector.collect_decoding("traceIdTwo", JSON_ENCODER, 2.0, "default");
    data_collector.collect_decoding("traceIdTwo", CSV_ENCODER, 5.0, "default");
    data_collector.collect_decoding("traceIdTwo", CSV_ENCODER, 10.0, "default");

    data_collector.late_collect();
    let collected_data = Value::Array(data_collector.get_data(None));

    for method in ["encode", "decode"] {
        assert_calls(
            &collected_data,
            method,
            "encoder",
            "encoding",
            (JSON_ENCODER, "JsonEncoder"),
            (CSV_ENCODER, "CsvEncoder"),
        );
    }
}

/// `['time' => $time, 'calls' => $calls] + $this->getMethodLocation($class,
/// ...)`: `file` and `line` are `false` here.
fn call(class: &str, time: f64, calls: Option<i64>) -> PhpArray {
    let mut item = php_array!["time" => time];
    if let Some(calls) = calls {
        item.insert("calls", Value::Int(calls));
    }
    item.insert("class", Value::from(class.rsplit('\\').next().unwrap()));
    item.insert("file", Value::Bool(false));
    item.insert("line", Value::Bool(false));
    item
}

#[track_caller]
fn assert_same(expected: PhpArray, actual: &Value) {
    let expected = Value::Array(expected);
    assert!(actual.identical(&expected), "{actual:?} !== {expected:?}");
}

#[test]
fn testCollectNestedCallsPerClass() {
    let mut data_collector = SerializerDataCollector::new();

    for (class, time) in [
        (DATE_TIME_NORMALIZER, 1.0),
        (BACKED_ENUM_NORMALIZER, 2.0),
        (DATE_TIME_NORMALIZER, 4.0),
        (OBJECT_NORMALIZER, 8.0),
    ] {
        data_collector.collect_normalization("traceIdOne", class, time, "default");
    }
    data_collector.collect_encoding("traceIdOne", JSON_ENCODER, 16.0, "default");
    data_collector.collect_serialize(
        "traceIdOne",
        &data(),
        "json",
        &PhpArray::new(),
        32.0,
        &caller(),
        "default",
    );

    for (class, time) in [
        (DATE_TIME_NORMALIZER, 1.0),
        (OBJECT_NORMALIZER, 2.0),
        (OBJECT_NORMALIZER, 4.0),
    ] {
        data_collector.collect_denormalization("traceIdTwo", class, time, "default");
    }
    data_collector.collect_decoding("traceIdTwo", JSON_ENCODER, 8.0, "default");
    data_collector.collect_decoding("traceIdTwo", CSV_ENCODER, 16.0, "default");
    data_collector.collect_deserialize(
        "traceIdTwo",
        &data(),
        "type",
        "json",
        &PhpArray::new(),
        32.0,
        &caller(),
        "default",
    );

    data_collector.late_collect();
    let collected_data = Value::Array(data_collector.get_data(None));

    let serialize = path(&collected_data, &["serialize", "0"]);
    assert_same(
        call(OBJECT_NORMALIZER, 8.0, None),
        &at(&serialize, "normalizer"),
    );
    assert_same(
        php_array![
            DATE_TIME_NORMALIZER => call(DATE_TIME_NORMALIZER, 5.0, Some(2)),
            BACKED_ENUM_NORMALIZER => call(BACKED_ENUM_NORMALIZER, 2.0, Some(1)),
        ],
        &at(&serialize, "normalization"),
    );
    assert_same(call(JSON_ENCODER, 16.0, None), &at(&serialize, "encoder"));
    assert_same(PhpArray::new(), &at(&serialize, "encoding"));

    let deserialize = path(&collected_data, &["deserialize", "0"]);
    assert_same(
        call(OBJECT_NORMALIZER, 4.0, None),
        &at(&deserialize, "normalizer"),
    );
    assert_same(
        php_array![
            DATE_TIME_NORMALIZER => call(DATE_TIME_NORMALIZER, 1.0, Some(1)),
            OBJECT_NORMALIZER => call(OBJECT_NORMALIZER, 2.0, Some(1)),
        ],
        &at(&deserialize, "normalization"),
    );
    assert_same(call(CSV_ENCODER, 16.0, None), &at(&deserialize, "encoder"));
    assert_same(
        php_array![JSON_ENCODER => call(JSON_ENCODER, 8.0, Some(1))],
        &at(&deserialize, "encoding"),
    );
}

#[test]
fn testCollectTracedSerialize() {
    let data_collector = Arc::new(SerializerDataCollector::new());
    let nested = Serializer::new(
        vec![
            Arc::new(TraceableNormalizer::new(
                Arc::new(DateTimeNormalizer::default()),
                data_collector.clone(),
                "default",
            )),
            Arc::new(TraceableNormalizer::new(
                Arc::new(ObjectNormalizer::new(ObjectNormalizerArgs::default()).unwrap()),
                data_collector.clone(),
                "default",
            )),
        ],
        vec![Arc::new(TraceableEncoder::new(
            Arc::new(JsonEncoder::default()),
            data_collector.clone(),
            "default",
        ))],
        PhpArray::new(),
    )
    .unwrap();
    let serializer = TraceableSerializer::new(nested, data_collector.clone(), "default").unwrap();

    let date = Value::new_object(DateTimeImmutable::new("2026-09-27 12:00:00 UTC", None).unwrap());
    let child = StdClass::object(php_array!["date" => date.clone()]);
    let object = StdClass::object(php_array!["date" => date, "child" => child]);

    assert_eq!(
        r#"{"date":"2026-09-27T12:00:00+00:00","child":{"date":"2026-09-27T12:00:00+00:00"}}"#,
        serializer
            .serialize(&object, "json", &php_array!["foo" => "bar"])
            .unwrap()
            .to_string_lossy()
    );
    drop(serializer);

    let mut data_collector = Arc::into_inner(data_collector).expect("the only owner");
    data_collector.late_collect();

    assert_eq!(1, data_collector.get_handled_count(None));

    let collected_data = data_collector.get_data(None);
    let collected = path(&cast_collected_data(&collected_data), &["serialize", "0"]);

    assert_eq!(Value::from("stdClass"), at(&collected, "dataType"));
    assert_eq!(Value::Array(context()), at(&collected, "context"));
    assert_eq!(
        Value::from("ObjectNormalizer"),
        path(&collected, &["normalizer", "class"])
    );
    let Value::Array(normalization) = at(&collected, "normalization") else {
        panic!("not an array");
    };
    let calls: PhpArray = normalization
        .iter()
        .map(|(class, item)| (class.clone(), at(item, "calls")))
        .collect();
    assert_eq!(
        php_array![DATE_TIME_NORMALIZER => 2, OBJECT_NORMALIZER => 1],
        calls
    );
    assert_eq!(
        Value::from("JsonEncoder"),
        path(&collected, &["encoder", "class"])
    );
    assert_eq!(Value::Array(PhpArray::new()), at(&collected, "encoding"));
}

#[test]
fn testCountHandled() {
    let mut data_collector = SerializerDataCollector::new();

    let (dt, fm, cx, cl) = (data(), Some("format"), context(), caller());
    data_collector.collect_serialize("traceIdOne", &dt, "format", &cx, 1.0, &cl, "default");
    data_collector.collect_deserialize(
        "traceIdTwo",
        &dt,
        "type",
        "format",
        &cx,
        1.0,
        &cl,
        "default",
    );
    data_collector.collect_normalize("traceIdThree", &dt, fm, &cx, 20.0, &cl, "default");
    data_collector.collect_denormalize("traceIdFour", &dt, "type", fm, &cx, 20.0, &cl, "default");
    data_collector.collect_encode("traceIdFive", &dt, fm, &cx, 20.0, &cl, "default");
    data_collector.collect_decode("traceIdSix", &dt, fm, &cx, 20.0, &cl, "default");
    data_collector.collect_serialize("traceIdSeven", &dt, "format", &cx, 1.0, &cl, "default");

    data_collector.late_collect();

    assert_eq!(7, data_collector.get_handled_count(None));
}

#[test]
fn testGetTotalTime() {
    let mut data_collector = SerializerDataCollector::new();

    let (dt, fm, cx, cl) = (data(), Some("format"), context(), caller());
    data_collector.collect_serialize("traceIdOne", &dt, "format", &cx, 1.0, &cl, "default");
    data_collector.collect_deserialize(
        "traceIdTwo",
        &dt,
        "type",
        "format",
        &cx,
        2.0,
        &cl,
        "default",
    );
    data_collector.collect_normalize("traceIdThree", &dt, fm, &cx, 3.0, &cl, "default");
    data_collector.collect_denormalize("traceIdFour", &dt, "type", fm, &cx, 4.0, &cl, "default");
    data_collector.collect_encode("traceIdFive", &dt, fm, &cx, 5.0, &cl, "default");
    data_collector.collect_decode("traceIdSix", &dt, fm, &cx, 6.0, &cl, "default");
    data_collector.collect_serialize("traceIdSeven", &dt, "format", &cx, 7.0, &cl, "default");

    data_collector.late_collect();

    assert_eq!(28.0, data_collector.get_total_time());
}

#[test]
fn testReset() {
    let mut data_collector = SerializerDataCollector::new();

    data_collector.collect_serialize(
        "traceIdOne",
        &data(),
        "format",
        &context(),
        1.0,
        &caller(),
        "default",
    );
    data_collector.late_collect();

    assert_ne!(PhpArray::new(), data_collector.get_data(None));

    data_collector.reset();
    assert_eq!(PhpArray::new(), data_collector.get_data(None));
}

#[test]
fn testDoNotCollectPartialTraces() {
    let mut data_collector = SerializerDataCollector::new();

    data_collector.collect_normalization("traceIdOne", DATE_TIME_NORMALIZER, 1.0, "default");
    data_collector.collect_denormalization("traceIdTwo", DATE_TIME_NORMALIZER, 1.0, "default");
    data_collector.collect_encoding("traceIdThree", CSV_ENCODER, 10.0, "default");
    data_collector.collect_decoding("traceIdFour", JSON_ENCODER, 1.0, "default");

    data_collector.late_collect();

    let data = Value::Array(data_collector.get_data(None));

    for method in [
        "serialize",
        "deserialize",
        "normalize",
        "denormalize",
        "encode",
        "decode",
    ] {
        assert_eq!(Value::Array(PhpArray::new()), at(&data, method), "{method}");
    }
}

#[test]
fn testNamedSerializers() {
    let mut data_collector = SerializerDataCollector::new();

    let (dt, fm, cx, cl) = (data(), Some("format"), context(), caller());
    data_collector.collect_normalization("traceIdOne", DATE_TIME_NORMALIZER, 3.0, "default");
    data_collector.collect_encoding("traceIdOne", CSV_ENCODER, 4.0, "default");
    data_collector.collect_serialize("traceIdOne", &dt, "format", &cx, 7.0, &cl, "default");
    data_collector.collect_normalization("traceIdTwo", OBJECT_NORMALIZER, 3.0, "default");
    data_collector.collect_normalize("traceIdTwo", &dt, fm, &cx, 5.0, &cl, "default");

    data_collector.collect_encoding("traceIdThree", JSON_ENCODER, 4.0, "api");
    data_collector.collect_encode("traceIdThree", &dt, fm, &cx, 5.0, &cl, "api");
    data_collector.collect_denormalization("traceIdFour", DATE_TIME_NORMALIZER, 3.0, "api");
    data_collector.collect_decoding("traceIdFour", CSV_ENCODER, 4.0, "api");
    data_collector.collect_deserialize("traceIdFour", &dt, "type", "format", &cx, 7.0, &cl, "api");
    data_collector.collect_denormalization("traceIdFive", OBJECT_NORMALIZER, 3.0, "api");
    data_collector.collect_denormalize("traceIdFive", &dt, "type", fm, &cx, 5.0, &cl, "api");
    data_collector.collect_decoding("traceIdSix", JSON_ENCODER, 4.0, "api");
    data_collector.collect_decode("traceIdSix", &dt, fm, &cx, 5.0, &cl, "api");

    data_collector.late_collect();

    assert_eq!(6, data_collector.get_handled_count(None));

    let st = |v: &str| Value::from(v);
    let default_checks = |collected: &Value| {
        assert_eq!(st("default"), path(collected, &["serialize", "0", "name"]));
        assert_eq!(
            st("DateTimeNormalizer"),
            path(collected, &["serialize", "0", "normalizer", "class"])
        );
        assert_eq!(
            st("CsvEncoder"),
            path(collected, &["serialize", "0", "encoder", "class"])
        );
        assert_eq!(st("default"), path(collected, &["normalize", "0", "name"]));
        assert_eq!(
            st("ObjectNormalizer"),
            path(collected, &["normalize", "0", "normalizer", "class"])
        );
    };
    let api_checks = |collected: &Value| {
        assert_eq!(st("api"), path(collected, &["encode", "0", "name"]));
        assert_eq!(
            st("JsonEncoder"),
            path(collected, &["encode", "0", "encoder", "class"])
        );
        assert_eq!(st("api"), path(collected, &["deserialize", "0", "name"]));
        assert_eq!(
            st("DateTimeNormalizer"),
            path(collected, &["deserialize", "0", "normalizer", "class"])
        );
        assert_eq!(
            st("CsvEncoder"),
            path(collected, &["deserialize", "0", "encoder", "class"])
        );
        assert_eq!(st("api"), path(collected, &["denormalize", "0", "name"]));
        assert_eq!(
            st("ObjectNormalizer"),
            path(collected, &["denormalize", "0", "normalizer", "class"])
        );
        assert_eq!(st("api"), path(collected, &["decode", "0", "name"]));
        assert_eq!(
            st("JsonEncoder"),
            path(collected, &["decode", "0", "encoder", "class"])
        );
    };
    let empty = Value::Array(PhpArray::new());

    let collected_data = Value::Array(data_collector.get_data(None));
    default_checks(&collected_data);
    api_checks(&collected_data);

    assert_eq!(
        vec!["default".to_owned(), "api".to_owned()],
        data_collector.get_serializer_names()
    );

    assert_eq!(2, data_collector.get_handled_count(Some("default")));

    let collected_data = Value::Array(data_collector.get_data(Some("default")));
    default_checks(&collected_data);
    for method in ["encode", "deserialize", "denormalize", "decode"] {
        assert_eq!(empty, at(&collected_data, method), "{method}");
    }

    assert_eq!(4, data_collector.get_handled_count(Some("api")));

    let collected_data = Value::Array(data_collector.get_data(Some("api")));
    for method in ["serialize", "normalize"] {
        assert_eq!(empty, at(&collected_data, method), "{method}");
    }
    api_checks(&collected_data);
}
