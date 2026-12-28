//! The Serializer with deeply nested objects, against PHP
//! (`data/depth.json`, `oracle/recorders/serializer_depth.php`). PHP keeps
//! the frames of its functions on the heap, so `deserialize()` follows a
//! document as deep as the decoder reads it: 511 objects in JSON
//! (`json_decode()` with depth 512) and 256 in XML (libxml), and
//! `serialize()` writes them back. Arrays that the application made have
//! no limit: `CsvEncoder` writes 1,000 levels of them. The port does the
//! same on the stack of a request's thread (2 MiB), and the XML documents
//! also on the 1 MiB that the main thread has on Windows.
//!
//! Upstream: none

use std::sync::Arc;
use std::thread;

use php2rs_compatibility_tools::value::reflection::engine;
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Value};
use php2rs_rustfony_serializer::encoder::JsonEncoder;
use php2rs_rustfony_serializer::encoder::csv_encoder::CsvEncoder;
use php2rs_rustfony_serializer::encoder::xml_encoder::XmlEncoder;
use php2rs_rustfony_serializer::normalizer::{
    ArrayDenormalizer, ObjectNormalizer, ObjectNormalizerArgs,
};
use php2rs_rustfony_serializer::{Error, Serializer, SerializerInterface};
use serde_json::Value as Json;
use symfony_property_info::PropertyInfoExtractor;
use symfony_property_info::extractor::{PhpDocExtractor, ReflectionExtractor};

use crate::declared;

/// The stack of a thread that Rust starts with no size given.
const THREAD_STACK: usize = 2 * 1024 * 1024;

/// The stack of the main thread on Windows.
const MAIN_THREAD_STACK_ON_WINDOWS: usize = 1024 * 1024;

fn data() -> Json {
    serde_json::from_str(include_str!("data/depth.json")).unwrap()
}

/// The recorder's serializer.
fn serializer() -> Arc<Serializer> {
    declared::declare();
    let extractor = Arc::new(PropertyInfoExtractor::new(
        Vec::new(),
        vec![
            Arc::new(PhpDocExtractor::default()),
            Arc::new(ReflectionExtractor::default()),
        ],
        Vec::new(),
        Vec::new(),
        Vec::new(),
    ));
    let object_normalizer = ObjectNormalizer::new(ObjectNormalizerArgs {
        property_type_extractor: Some(extractor),
        ..ObjectNormalizerArgs::default()
    })
    .unwrap();
    Serializer::new(
        vec![
            Arc::new(ArrayDenormalizer::default()),
            Arc::new(object_normalizer),
        ],
        vec![
            Arc::new(JsonEncoder::default()),
            Arc::new(XmlEncoder::default()),
            Arc::new(CsvEncoder::default()),
        ],
        PhpArray::new(),
    )
    .unwrap()
}

/// `$before . str_repeat($open, $levels) . $inside . str_repeat($close,
/// $levels) . $after`.
fn document(case: &Json) -> String {
    let text = |key: &str| case[key].as_str().unwrap();
    let levels = usize::try_from(case["levels"].as_u64().unwrap()).unwrap();
    [
        text("before"),
        &text("open").repeat(levels),
        text("inside"),
        &text("close").repeat(levels),
        text("after"),
    ]
    .concat()
}

/// The next object of the chain: `$object->partner`, or
/// `$object->collection[0]`.
fn next(object: &Object) -> Option<Object> {
    let property = if engine::property_exists(object, "partner") {
        "partner"
    } else {
        "collection"
    };
    match engine::read_property(object, property).ok()? {
        Value::Object(partner) => Some(partner),
        Value::Array(collection) => match collection.get(&Key::Int(0))? {
            Value::Object(first) => Some(first.clone()),
            _ => None,
        },
        _ => None,
    }
}

/// The number of objects in the chain that starts at `value`.
fn objects(value: &Value) -> u64 {
    let mut count = 0;
    let mut current = value.as_object().cloned();
    while let Some(object) = current {
        count += 1;
        current = next(&object);
    }
    count
}

/// `['class' => $e::class, 'message' => $e->getMessage()]`.
fn thrown(error: &Error) -> Json {
    serde_json::json!({ "class": error.class_name(), "message": error.get_message() })
}

/// `$data = 'x'; for ($i = 0; $i < $levels; ++$i) { $data = ['a' => $data]; }`
fn arrays(levels: u64) -> Value {
    let mut data = Value::from("x");
    for _ in 0..levels {
        let mut array = PhpArray::new();
        array.insert("a", data);
        data = Value::Array(array);
    }
    data
}

/// What the recorder writes for one case, without the document's parts.
fn answer(serializer: &Serializer, case: &Json) -> Json {
    let text = |key: &str| case[key].as_str().unwrap();
    let context = PhpArray::new();
    if case.get("class").is_none() {
        // Arrays that the application made
        let data = arrays(case["levels"].as_u64().unwrap());
        return match serializer.serialize(&data, text("format"), &context) {
            Ok(output) => serde_json::json!({ "serialized": output.to_string_lossy() }),
            Err(error) => serde_json::json!({ "serialize_exception": thrown(&error) }),
        };
    }
    let document = Value::from(document(case).as_str());
    let object = match serializer.deserialize(&document, text("class"), text("format"), &context) {
        Ok(object) => object,
        Err(error) => return serde_json::json!({ "exception": thrown(&error) }),
    };
    let count = objects(&object);
    match serializer.serialize(&object, text("format"), &context) {
        Ok(output) => serde_json::json!({
            "objects": count,
            "serialized": output.to_string_lossy(),
        }),
        Err(error) => serde_json::json!({
            "objects": count,
            "serialize_exception": thrown(&error),
        }),
    }
}

/// The recorded answer of one case.
fn recorded(case: &Json) -> Json {
    let mut answer = serde_json::Map::new();
    for key in ["objects", "serialized", "serialize_exception", "exception"] {
        if let Some(value) = case.get(key) {
            answer.insert(key.to_owned(), value.clone());
        }
    }
    Json::Object(answer)
}

/// The cases of `format` (all cases with `None`) whose answer is not the
/// recorded one, on a thread with `stack` bytes of stack.
fn failures(stack: usize, format: Option<&'static str>) -> Vec<String> {
    let data = data();
    thread::Builder::new()
        .stack_size(stack)
        .spawn(move || {
            let serializer = serializer();
            let mut failures = Vec::new();
            for case in data["cases"].as_array().unwrap() {
                if format.is_some_and(|format| case["format"] != format) {
                    continue;
                }
                let name = format!("{} with {} levels", case["name"], case["levels"]);
                let answer = answer(&serializer, case);
                let recorded = recorded(case);
                if answer != recorded {
                    failures.push(format!("{name}:\n  port: {answer}\n  PHP:  {recorded}"));
                }
            }
            failures
        })
        .unwrap()
        .join()
        .unwrap()
}

#[test]
fn deeply_nested_objects_give_what_php_gives() {
    let failures = failures(THREAD_STACK, None);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_xml_documents_give_what_php_gives_on_the_main_thread_of_windows() {
    let failures = failures(MAIN_THREAD_STACK_ON_WINDOWS, Some("xml"));
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_recording_has_documents_on_each_side_of_the_limits() {
    let data = data();
    assert_eq!(data["php"], "8.4.27");
    assert_eq!(data["libxml"], "2.9.14");
    let cases = data["cases"].as_array().unwrap();
    let deepest = |name: &str, key: &str| {
        cases
            .iter()
            .filter(|case| case["name"] == name && case.get(key).is_some())
            .map(|case| case["levels"].as_u64().unwrap())
            .max()
    };
    let first_refused = |name: &str| {
        cases
            .iter()
            .filter(|case| case["name"] == name && case.get("exception").is_some())
            .map(|case| case["levels"].as_u64().unwrap())
            .min()
    };
    assert_eq!(
        [
            (deepest("partner", "serialized"), first_refused("partner")),
            (
                deepest("collection", "serialized"),
                first_refused("collection")
            ),
            (
                deepest("partner in XML", "serialized"),
                first_refused("partner in XML")
            ),
            (
                deepest("arrays to CSV", "serialized"),
                first_refused("arrays to CSV")
            ),
        ],
        [
            (Some(510), Some(511)),
            (Some(255), Some(256)),
            (Some(255), Some(256)),
            (Some(1000), None),
        ]
    );
}
