//! StreamedJsonResponseTest.php at symfony/http-foundation v8.2.2. Names
//! and assertions are PHPUnit's.
//!
//! PHP arrays are php-value arrays; a generator is a [`Generator`], the
//! test's anonymous classes are small [`PhpObject`]s answering
//! `instanceof` as theirs do. What `send()` echoed is read from the
//! recorded output in place of `ob_start()`/`ob_get_clean()`.
//!
//! Upstream: symfony/http-foundation Tests/StreamedJsonResponseTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Weak};

use php2rs_compatibility_tools::value::json::{
    JSON_FORCE_OBJECT, JSON_HEX_QUOT, JSON_INVALID_UTF8_IGNORE, JSON_NUMERIC_CHECK,
    JSON_PRETTY_PRINT, JSON_UNESCAPED_SLASHES, JSON_UNESCAPED_UNICODE,
};
use php2rs_compatibility_tools::value::object::{ArrayObject, StdClass};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value};
use php2rs_rustfony_http_foundation::generator::Generator;
use php2rs_rustfony_http_foundation::header_bag::HeaderValues;
use php2rs_rustfony_http_foundation::json_response::JsonResponse;
use php2rs_rustfony_http_foundation::php::{Globals, OutputCall, set_globals, with_output};
use php2rs_rustfony_http_foundation::response::Response;
use php2rs_rustfony_http_foundation::streamed_json_response;
use rstest::rstest;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const NO_HEADERS: [(&str, HeaderValues); 0] = [];

fn s(text: &str) -> Value {
    Value::string(text)
}

/// `['key' => value, ...]`.
fn map(pairs: Vec<(&str, Value)>) -> Value {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(key, value);
    }
    Value::Array(array)
}

fn list(values: Vec<Value>) -> Value {
    Value::Array(PhpArray::list(values))
}

fn generator(pairs: Vec<(Value, Value)>) -> Value {
    Generator::new(pairs.into_iter().map(Ok)).object()
}

fn send(response: &mut Response) -> Result<String, Box<dyn std::error::Error>> {
    set_globals(Globals::default());
    response.send(true)?;
    let echoed: Vec<u8> = with_output(|o| {
        o.calls
            .iter()
            .filter_map(|call| match call {
                OutputCall::Echo(text) => Some(text.as_bytes().to_vec()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .concat()
    });
    Ok(String::from_utf8(echoed)?)
}

fn create_send_response(data: Value) -> Result<String, Box<dyn std::error::Error>> {
    create_send_response_with(data, JsonResponse::DEFAULT_ENCODING_OPTIONS)
}

/// `createSendResponse($data, $encodingOptions)`.
fn create_send_response_with(
    data: Value,
    encoding_options: i64,
) -> Result<String, Box<dyn std::error::Error>> {
    let mut response = streamed_json_response::new(data, 200, NO_HEADERS, encoding_options)?;
    send(&mut response)
}

fn generator_simple(test: &str, length: i64) -> Value {
    let test = test.to_owned();
    Generator::values((1..=length).map(move |i| Ok(s(&format!("{test} {i}"))))).object()
}

fn generator_array(test: &str, length: i64) -> Value {
    let test = test.to_owned();
    Generator::values(
        (1..=length).map(move |i| Ok(map(vec![("title", s(&format!("{test} {i}")))]))),
    )
    .object()
}

/// `new class implements \IteratorAggregate { getIterator() }`, and with
/// `\JsonSerializable` too when `json` is given.
#[derive(Debug)]
struct Aggregate {
    iterator: PhpArray,
    json: Option<Value>,
}

impl PhpObject for Aggregate {
    fn class(&self) -> &'static str {
        "IteratorAggregate@anonymous"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn json_serialize(&self) -> Option<Result<Value, Thrown>> {
        self.json.clone().map(Ok)
    }

    fn instance_of(&self, class: &str) -> bool {
        match class {
            "Traversable" | "IteratorAggregate" => true,
            "JsonSerializable" => self.json.is_some(),
            _ => false,
        }
    }

    fn traverse(&self) -> Option<Result<Vec<(Value, Value)>, Thrown>> {
        Some(Ok(self
            .iterator
            .iter()
            .map(|(k, v)| (k.clone().into(), v.clone()))
            .collect()))
    }
}

#[test]
fn testResponseSimpleList() -> TestResult {
    let content = create_send_response(map(vec![(
        "_embedded",
        map(vec![
            ("articles", generator_simple("Article", 3)),
            ("news", generator_simple("News", 3)),
        ]),
    )]))?;

    assert_eq!(
        r#"{"_embedded":{"articles":["Article 1","Article 2","Article 3"],"news":["News 1","News 2","News 3"]}}"#,
        content
    );
    Ok(())
}

#[test]
fn testResponseSimpleGenerator() -> TestResult {
    let content = create_send_response(generator_simple("Article", 3))?;

    assert_eq!(r#"["Article 1","Article 2","Article 3"]"#, content);
    Ok(())
}

#[test]
fn testResponseNestedGenerator() -> TestResult {
    let content = create_send_response(generator(vec![
        (s("articles"), generator_simple("Article", 3)),
        (s("news"), generator_simple("News", 3)),
    ]))?;

    assert_eq!(
        r#"{"articles":["Article 1","Article 2","Article 3"],"news":["News 1","News 2","News 3"]}"#,
        content
    );
    Ok(())
}

#[test]
fn testResponseEmptyList() -> TestResult {
    let content = create_send_response(map(vec![(
        "_embedded",
        map(vec![("articles", generator_simple("Article", 0))]),
    )]))?;

    assert_eq!(r#"{"_embedded":{"articles":[]}}"#, content);
    Ok(())
}

#[test]
fn testResponseObjectsList() -> TestResult {
    let content = create_send_response(map(vec![(
        "_embedded",
        map(vec![("articles", generator_array("Article", 3))]),
    )]))?;

    assert_eq!(
        r#"{"_embedded":{"articles":[{"title":"Article 1"},{"title":"Article 2"},{"title":"Article 3"}]}}"#,
        content
    );
    Ok(())
}

#[test]
fn testResponseWithoutGenerator() -> TestResult {
    // while it is not the intended usage, all kind of iterables should be supported for good DX
    let content = create_send_response(map(vec![(
        "_embedded",
        map(vec![(
            "articles",
            list(vec![s("Article 1"), s("Article 2"), s("Article 3")]),
        )]),
    )]))?;

    assert_eq!(
        r#"{"_embedded":{"articles":["Article 1","Article 2","Article 3"]}}"#,
        content
    );
    Ok(())
}

#[test]
fn testResponseWithPlaceholder() -> TestResult {
    // the placeholder must not conflict with generator injection
    let content = create_send_response(map(vec![
        (
            "_embedded",
            map(vec![
                ("articles", generator_array("Article", 3)),
                ("placeholder", s("__symfony_json__")),
                ("news", generator_simple("News", 3)),
            ]),
        ),
        ("placeholder", s("__symfony_json__")),
    ]))?;

    assert_eq!(
        r#"{"_embedded":{"articles":[{"title":"Article 1"},{"title":"Article 2"},{"title":"Article 3"}],"placeholder":"__symfony_json__","news":["News 1","News 2","News 3"]},"placeholder":"__symfony_json__"}"#,
        content
    );
    Ok(())
}

#[test]
fn testResponseWithMixedKeyType() -> TestResult {
    let content = create_send_response(map(vec![(
        "_embedded",
        map(vec![
            (
                "list",
                generator(vec![(Value::Int(0), s("test")), (s("key"), s("value"))]),
            ),
            (
                "map",
                generator(vec![(s("key"), s("value")), (Value::Int(0), s("test"))]),
            ),
            (
                "integer",
                generator(vec![(Value::Int(1), s("one")), (Value::Int(3), s("three"))]),
            ),
        ]),
    )]))?;

    assert_eq!(
        r#"{"_embedded":{"list":["test","value"],"map":{"key":"value","0":"test"},"integer":{"1":"one","3":"three"}}}"#,
        content
    );
    Ok(())
}

#[test]
fn testResponseOtherTraversable() -> TestResult {
    let mut storage = PhpArray::new();
    storage.insert("__symfony_json__", s("__symfony_json__"));
    let array_object = Value::Object(Arc::new(ArrayObject::new(storage.clone())));

    let iterator_aggregate = Value::Object(Arc::new(Aggregate {
        iterator: PhpArray::list([s("__symfony_json__")]),
        json: None,
    }));

    let json_serializable = Value::Object(Arc::new(Aggregate {
        iterator: PhpArray::list([s("This should be ignored")]),
        json: Some(Value::Array(storage)),
    }));

    // while Generators should be used for performance reasons, the object should also work with any Traversable
    // to make things easier for a developer
    let content = create_send_response(map(vec![
        ("arrayObject", array_object),
        ("iteratorAggregate", iterator_aggregate),
        ("jsonSerializable", json_serializable),
        // add a Generator to make sure it still work in combination with other Traversable objects
        ("articles", generator_array("Article", 3)),
    ]))?;

    assert_eq!(
        r#"{"arrayObject":{"__symfony_json__":"__symfony_json__"},"iteratorAggregate":["__symfony_json__"],"jsonSerializable":{"__symfony_json__":"__symfony_json__"},"articles":[{"title":"Article 1"},{"title":"Article 2"},{"title":"Article 3"}]}"#,
        content
    );
    Ok(())
}

#[test]
fn testPlaceholderAsKeyAndValueInStructure() -> TestResult {
    let content = create_send_response(map(vec![
        ("__symfony_json__", s("__symfony_json__")),
        ("articles", generator_array("Article", 3)),
    ]))?;

    assert_eq!(
        r#"{"__symfony_json__":"__symfony_json__","articles":[{"title":"Article 1"},{"title":"Article 2"},{"title":"Article 3"}]}"#,
        content
    );
    Ok(())
}

#[test]
fn testResponseStatusCode() -> TestResult {
    let response = streamed_json_response::new(
        list(vec![]),
        201,
        NO_HEADERS,
        JsonResponse::DEFAULT_ENCODING_OPTIONS,
    )?;

    assert_eq!(201, response.get_status_code());
    Ok(())
}

#[test]
fn testPlaceholderAsObjectStructure() -> TestResult {
    let mut properties = PhpArray::new();
    properties.insert("__symfony_json__", s("foo"));
    properties.insert("bar", s("__symfony_json__"));
    let object = StdClass::object(properties);

    let content = create_send_response(map(vec![
        ("object", object),
        // add a Generator to make sure it still work in combination with other object holding placeholders
        ("articles", generator_array("Article", 3)),
    ]))?;

    assert_eq!(
        r#"{"object":{"__symfony_json__":"foo","bar":"__symfony_json__"},"articles":[{"title":"Article 1"},{"title":"Article 2"},{"title":"Article 3"}]}"#,
        content
    );
    Ok(())
}

#[test]
fn testResponseHeaders() -> TestResult {
    let response = streamed_json_response::new(
        list(vec![]),
        200,
        [("X-Test", HeaderValues::from("Test"))],
        JsonResponse::DEFAULT_ENCODING_OPTIONS,
    )?;

    assert_eq!(Some("Test".into()), response.headers().get("X-Test", None));
    Ok(())
}

#[test]
fn testCustomContentType() -> TestResult {
    let response = streamed_json_response::new(
        list(vec![]),
        200,
        [(
            "Content-Type",
            HeaderValues::from("application/json+stream"),
        )],
        JsonResponse::DEFAULT_ENCODING_OPTIONS,
    )?;

    assert_eq!(
        Some("application/json+stream".into()),
        response.headers().get("Content-Type", None)
    );
    Ok(())
}

#[test]
fn testEncodingOptions() -> TestResult {
    let mut response = streamed_json_response::new(
        map(vec![(
            "_embedded",
            map(vec![
                ("count", s("2")), // options are applied to the initial json encode
                (
                    "values",
                    generator(vec![
                        (s("with/unescaped/slash"), s("With/a/slash")), // options are applied to key and values
                        (s("3"), s("3")), // numeric check for value, but not for the key
                    ]),
                ),
            ]),
        )]),
        200,
        NO_HEADERS,
        JSON_UNESCAPED_SLASHES | JSON_NUMERIC_CHECK,
    )?;

    let content = send(&mut response)?;

    assert_eq!(
        r#"{"_embedded":{"count":2,"values":{"with/unescaped/slash":"With/a/slash","3":3}}}"#,
        content
    );
    Ok(())
}

#[test]
fn testPlaceholderAsKeyOfNestedArray() -> TestResult {
    let content = create_send_response(map(vec![
        ("__symfony_json__", map(vec![("title", s("Example"))])),
        ("items", generator_simple("Item", 1)),
    ]))?;

    assert_eq!(
        r#"{"__symfony_json__":{"title":"Example"},"items":["Item 1"]}"#,
        content
    );
    Ok(())
}

/// `provideStringsContainingThePlaceholder()`.
#[rstest]
#[case::value_ends_with_a_quote_and_the_placeholder(list(vec![s(r#"say "__symfony_json__"#)]))]
#[case::quoted_placeholder_inside_a_value(list(vec![s(r#"a"__symfony_json__"b"#)]))]
#[case::key_ends_with_a_quote_and_the_placeholder(map(vec![(r#"a"__symfony_json__"#, Value::Int(1))]))]
#[case::backslash_quote_and_placeholder(list(vec![s(r#"say \"__symfony_json__"#)]))]
#[case::value_ends_with_a_backslash_before_a_real_placeholder(list(vec![s(r"path\")]))]
fn testStringsContainingThePlaceholderAreNotSplit(
    #[case] data: Value,
    #[values(
        0,
        JSON_HEX_QUOT,
        JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE,
        JSON_PRETTY_PRINT
    )]
    encoding_options: i64,
) -> TestResult {
    let with_items = |items: Value| {
        let mut array = data.as_array().cloned().unwrap_or_default();
        array.insert("items", items);
        Value::Array(array)
    };
    let expected = with_items(list(vec![s("Item 1")]));

    let mut response = streamed_json_response::new(
        with_items(generator_simple("Item", 1)),
        200,
        NO_HEADERS,
        encoding_options,
    )?;
    let content = send(&mut response)?;

    // streamed generators are not pretty printed, so compare the decoded data
    let decoded =
        php2rs_compatibility_tools::value::json::decode_assoc(content.as_bytes(), 512, false)
            .map_err(|error| format!("{error:?}: {content}"))?;
    assert!(expected.identical(&decoded), "{content}");
    Ok(())
}

/// Arrays hold no references here: the object of the caller's array is
/// the one that is streamed, and it stays as it is.
#[test]
fn testStreamingDoesNotReplaceReferencedObjects() -> TestResult {
    let mut title = PhpArray::new();
    title.insert("title", s("Example"));
    let item = StdClass::object(title);
    let data = map(vec![("items", list(vec![item.clone()]))]);

    assert_eq!(
        r#"{"items":[{"title":"Example"}]}"#,
        create_send_response(data.clone())?
    );
    assert!(data.identical(&map(vec![("items", list(vec![item]))])));
    Ok(())
}

/// An array cannot hold itself here: one that is nested too deep stands
/// for it.
/// The `\IteratorAggregate` that yields itself.
#[derive(Debug)]
struct Collection {
    this: Weak<Self>,
    calls: AtomicUsize,
}

impl PhpObject for Collection {
    fn class(&self) -> &'static str {
        "IteratorAggregate@anonymous"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        matches!(class, "Traversable" | "IteratorAggregate")
    }

    fn traverse(&self) -> Option<Result<Vec<(Value, Value)>, Thrown>> {
        if self.calls.fetch_add(1, Ordering::Relaxed) >= 2 {
            return Some(Err(Thrown::new(
                "LogicException",
                "Unbounded recursion.",
                0,
            )));
        }
        let this = self.this.upgrade()?;
        let children = map(vec![("children", Value::Object(this))]);
        Some(Ok(vec![(Value::Int(0), children)]))
    }
}

#[test]
fn testSelfReferencingIterableThrowsAJsonException() -> TestResult {
    let collection = Arc::new_cyclic(|this| Collection {
        this: this.clone(),
        calls: AtomicUsize::new(0),
    });

    let error = create_send_response(Value::Object(collection))
        .err()
        .ok_or("JsonException")?;

    // \JSON_ERROR_RECURSION
    assert!(error.to_string().contains("Recursion detected"), "{error}");
    Ok(())
}

#[test]
fn testPlaceholderAfterAQuoteInAString() -> TestResult {
    let content = create_send_response_with(
        map(vec![
            ("title", s("\"__symfony_json__")),
            ("items", generator_simple("Item", 1)),
        ]),
        0,
    )?;

    assert_eq!(
        r#"{"title":"\"__symfony_json__","items":["Item 1"]}"#,
        content
    );
    Ok(())
}

#[test]
fn testPlaceholderAfterIgnoringInvalidUtf8() -> TestResult {
    let mut data = PhpArray::new();
    data.insert(
        "title",
        Value::String(PhpString::from(&b"__symfony\xFF_json__"[..])),
    );
    data.insert(Key::from_bytes(b"__symfony_json__\xFF"), Value::Bool(true));
    data.insert("items", generator_simple("Item", 1));
    let content = create_send_response_with(Value::Array(data), JSON_INVALID_UTF8_IGNORE)?;

    assert_eq!(
        r#"{"title":"__symfony_json__","__symfony_json__":true,"items":["Item 1"]}"#,
        content
    );
    Ok(())
}

#[test]
fn testSelfReferencingArrayRespectsTheJsonDepthLimit() -> TestResult {
    let nested = (0..512).fold(map(vec![("title", s("Example"))]), |inner, _| {
        map(vec![("title", s("Example")), ("self", inner)])
    });

    let error = create_send_response(nested).err().ok_or("JsonException")?;

    assert!(
        error.to_string().contains("Maximum stack depth exceeded"),
        "{error}"
    );
    Ok(())
}

#[test]
fn testForceObjectAppliesToGenerators() -> TestResult {
    let mut response = streamed_json_response::new(
        map(vec![
            ("list", generator_simple("Item", 2)),
            ("empty", generator_simple("Item", 0)),
        ]),
        200,
        NO_HEADERS,
        JSON_FORCE_OBJECT,
    )?;

    assert_eq!(
        r#"{"list":{"0":"Item 1","1":"Item 2"},"empty":{}}"#,
        send(&mut response)?
    );
    Ok(())
}
