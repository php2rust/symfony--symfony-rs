//! Upstream: symfony/messenger Tests/Transport/Serialization/Normalizer/FlattenExceptionNormalizerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use php2rs_rustfony_messenger::stamp::FlattenExceptionObject;
use php2rs_rustfony_messenger::transport::serialization::MESSENGER_SERIALIZATION_CONTEXT;
use php2rs_rustfony_messenger::transport::serialization::normalizer::FlattenExceptionNormalizer;
use symfony_error_handler::FlattenException;
use symfony_serializer::Context;
use symfony_serializer::normalizer::{DenormalizerInterface, NormalizerInterface};

use crate::support::std_class;

fn normalizer() -> FlattenExceptionNormalizer {
    FlattenExceptionNormalizer::new()
}

/// `getMessengerContext()`.
fn messenger_context() -> Context {
    let mut context = PhpArray::new();
    context.insert(
        Key::from(MESSENGER_SERIALIZATION_CONTEXT),
        Value::Bool(true),
    );
    context
}

fn value(exception: FlattenException) -> Value {
    FlattenExceptionObject::value(&Arc::new(exception))
}

fn field(array: &PhpArray, name: &str) -> Value {
    array.get(&Key::from(name)).cloned().unwrap_or(Value::Null)
}

fn s(text: &str) -> Value {
    Value::from(text)
}

#[test]
fn testSupportsNormalization() {
    let normalizer = normalizer();
    let exception = value(FlattenException::new());
    assert!(
        normalizer
            .supports_normalization(&exception, None, &messenger_context())
            .unwrap()
    );
    assert!(
        !normalizer
            .supports_normalization(&exception, None, &PhpArray::new())
            .unwrap()
    );
    assert!(
        !normalizer
            .supports_normalization(&Value::Object(std_class()), None, &PhpArray::new())
            .unwrap()
    );
}

/// `provideFlattenException()`.
fn provide_flatten_exception() -> Vec<(&'static str, FlattenException)> {
    vec![
        (
            "instance from exception",
            FlattenException::create_from_throwable(
                &Thrown::new("RuntimeException", "foo", 42),
                None,
                PhpArray::new(),
            ),
        ),
        (
            "instance with previous exception",
            FlattenException::create_from_throwable(
                &Thrown::new("RuntimeException", "foo", 42).append_previous(Thrown::new(
                    "Exception",
                    "",
                    0,
                )),
                None,
                PhpArray::new(),
            ),
        ),
        (
            "instance with headers",
            FlattenException::create_from_throwable(
                &Thrown::new("RuntimeException", "foo", 42),
                Some(404),
                {
                    let mut headers = PhpArray::new();
                    headers.insert(Key::from("Foo"), s("Bar"));
                    headers
                },
            ),
        ),
    ]
}

#[test]
fn testNormalize() {
    let subject = normalizer();
    for (name, exception) in provide_flatten_exception() {
        let output = subject
            .normalize(&value(exception.clone()), None, &messenger_context())
            .unwrap();
        let normalized = output.as_array().unwrap();
        let previous = exception.get_previous().map_or(Value::Null, |previous| {
            subject
                .normalize(
                    &FlattenExceptionObject::value(previous),
                    None,
                    &PhpArray::new(),
                )
                .unwrap()
        });

        assert_eq!(
            Value::String(exception.get_message().clone()),
            field(normalized, "message"),
            "{name}"
        );
        assert_eq!(
            exception.get_code().clone(),
            field(normalized, "code"),
            "{name}"
        );
        assert_eq!(
            Value::Int(exception.get_status_code()),
            field(normalized, "status"),
            "{name}"
        );
        assert_eq!(
            Value::Array(exception.get_headers().clone()),
            field(normalized, "headers"),
            "{name}"
        );
        assert_eq!(
            s(exception.get_class()),
            field(normalized, "class"),
            "{name}"
        );
        assert_eq!(
            Value::String(exception.get_file().clone()),
            field(normalized, "file"),
            "{name}"
        );
        assert_eq!(
            Value::Int(exception.get_line()),
            field(normalized, "line"),
            "{name}"
        );
        assert_eq!(previous, field(normalized, "previous"), "{name}");
        let expected_trace = PhpArray::list(exception.get_trace().iter().map(|frame| {
            let mut frame = frame.clone();
            frame.remove(&Key::from("args"));
            Value::Array(frame)
        }));
        assert_eq!(
            Value::Array(expected_trace),
            field(normalized, "trace"),
            "{name}"
        );
        assert_eq!(
            Value::String(exception.get_trace_as_string().clone()),
            field(normalized, "trace_as_string"),
            "{name}"
        );
        assert_eq!(
            Value::String(exception.get_status_text().clone()),
            field(normalized, "status_text"),
            "{name}"
        );
    }
}

fn frame(entries: &[(&str, Value)]) -> PhpArray {
    let mut frame = PhpArray::new();
    for (k, v) in entries {
        frame.insert(Key::from(*k), v.clone());
    }
    frame
}

#[test]
fn testNormalizeStripsTraceArgs() {
    let mut exception = FlattenException::create_from_throwable(
        &Thrown::new("RuntimeException", "boom", 0),
        None,
        PhpArray::new(),
    );

    let mut trace = exception.get_trace().to_vec();
    trace.push(frame(&[
        ("namespace", s("")),
        ("short_class", s("")),
        ("class", s("")),
        ("type", s("")),
        ("function", s("fromPdf")),
        ("file", s("foo.php")),
        ("line", Value::Int(1)),
        (
            "args",
            Value::Array(PhpArray::list([
                Value::Array(PhpArray::list([s("string"), s("valid utf8")])),
                Value::Array(PhpArray::list([
                    s("string"),
                    Value::String(PhpString::from(&b"\x80\x81\xfe"[..])),
                ])),
            ])),
        ),
    ]));
    exception.set_raw_trace(trace);

    let normalized = normalizer()
        .normalize(&value(exception), None, &messenger_context())
        .unwrap();

    let normalized = normalized.as_array().unwrap();
    for frame in field(normalized, "trace").as_array().unwrap().values() {
        assert!(!frame.as_array().unwrap().contains_key(&Key::from("args")));
    }

    assert!(
        php2rs_compatibility_tools::value::json::encode(
            &Value::Array(normalized.clone()),
            JSON_THROW_ON_ERROR,
            512
        )
        .is_ok()
    );
}

#[test]
fn testSupportsDenormalization() {
    let normalizer = normalizer();
    assert!(
        !normalizer
            .supports_denormalization(
                &Value::Null,
                FlattenException::CLASS,
                None,
                &PhpArray::new()
            )
            .unwrap()
    );
    assert!(
        normalizer
            .supports_denormalization(
                &Value::Null,
                FlattenException::CLASS,
                None,
                &messenger_context()
            )
            .unwrap()
    );
    assert!(
        !normalizer
            .supports_denormalization(&Value::Null, "stdClass", None, &PhpArray::new())
            .unwrap()
    );
}

/// `\JSON_THROW_ON_ERROR`.
const JSON_THROW_ON_ERROR: i64 = 4_194_304;

const TEST_CLASS: &str = "Symfony\\Component\\Messenger\\Tests\\Transport\\Serialization\\Normalizer\\FlattenExceptionNormalizerTest";

fn trace() -> Value {
    Value::Array(PhpArray::list([Value::Array(frame(&[
        ("namespace", s("")),
        ("short_class", s("")),
        ("class", s("")),
        ("type", s("")),
        ("function", s("")),
        ("file", s("foo.php")),
        ("line", Value::Int(123)),
        ("args", Value::Array(PhpArray::new())),
    ]))]))
}

fn content_type() -> Value {
    Value::Array(frame(&[("Content-Type", s("application/json"))]))
}

#[test]
fn testDenormalizeValidData() {
    let trace_as_string = format!("#0 foo.php(123): foo(){}#1 bar.php(456): bar()", "\n");
    let previous = frame(&[
        ("message", s("Previous exception")),
        ("code", Value::Int(0)),
        ("class", s(FlattenException::CLASS)),
        ("file", s("foo.php")),
        ("line", Value::Int(123)),
        ("headers", content_type()),
        ("status_text", s("Whoops, looks like something went wrong.")),
        ("trace", trace()),
        ("trace_as_string", s(&trace_as_string)),
    ]);
    let normalized = frame(&[
        ("message", s("Something went foobar.")),
        ("code", Value::Int(42)),
        ("status", Value::Int(404)),
        ("headers", content_type()),
        ("class", s(TEST_CLASS)),
        ("file", s("foo.php")),
        ("line", Value::Int(123)),
        ("previous", Value::Array(previous.clone())),
        ("trace", trace()),
        ("trace_as_string", s(&trace_as_string)),
        ("status_text", s("Whoops, looks like something went wrong.")),
    ]);
    let exception = normalizer()
        .denormalize(
            Value::Array(normalized.clone()),
            FlattenException::CLASS,
            None,
            &PhpArray::new(),
        )
        .unwrap();

    let exception = &exception
        .as_object()
        .unwrap()
        .downcast_ref::<FlattenExceptionObject>()
        .expect("a FlattenException")
        .0;
    assert_eq!(
        field(&normalized, "message"),
        Value::String(exception.get_message().clone())
    );
    assert_eq!(field(&normalized, "code"), exception.get_code().clone());
    assert_eq!(
        field(&normalized, "status"),
        Value::Int(exception.get_status_code())
    );
    assert_eq!(
        field(&normalized, "headers"),
        Value::Array(exception.get_headers().clone())
    );
    assert_eq!(field(&normalized, "class"), s(exception.get_class()));
    assert_eq!(
        field(&normalized, "file"),
        Value::String(exception.get_file().clone())
    );
    assert_eq!(field(&normalized, "line"), Value::Int(exception.get_line()));
    assert_eq!(
        field(&normalized, "trace"),
        Value::Array(PhpArray::list(
            exception.get_trace().iter().cloned().map(Value::Array)
        ))
    );
    assert_eq!(
        field(&normalized, "trace_as_string"),
        Value::String(exception.get_trace_as_string().clone())
    );
    assert_eq!(
        field(&normalized, "status_text"),
        Value::String(exception.get_status_text().clone())
    );

    let previous_exception = exception.get_previous().expect("a FlattenException");
    assert_eq!(
        field(&previous, "message"),
        Value::String(previous_exception.get_message().clone())
    );
    assert_eq!(
        field(&previous, "code"),
        previous_exception.get_code().clone()
    );
    assert_eq!(
        field(&previous, "status_text"),
        Value::String(previous_exception.get_status_text().clone())
    );
}

#[test]
fn testDenormalizeInvalidData() {
    // keys as ObjectNormalizer writes them
    let data = frame(&[
        ("message", s("Something went foobar.")),
        ("code", Value::Int(42)),
        ("headers", Value::Array(PhpArray::new())),
        ("class", s(TEST_CLASS)),
        ("file", s("foo.php")),
        ("line", Value::Int(123)),
        ("statusText", s("Internal Server Error")),
        ("trace", Value::Array(PhpArray::new())),
        ("traceAsString", s("")),
    ]);
    let error = normalizer()
        .denormalize(
            Value::Array(data),
            FlattenException::CLASS,
            None,
            &PhpArray::new(),
        )
        .expect_err("a NotNormalizableValueException");
    assert!(
        error.is_a("Symfony\\Component\\Serializer\\Exception\\NotNormalizableValueException"),
        "{error:?}"
    );
}
