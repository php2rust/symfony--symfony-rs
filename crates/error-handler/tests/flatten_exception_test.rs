//! Port of Symfony\Component\ErrorHandler\Tests\Exception\FlattenExceptionTest.php.
//!
//! The PHP throwables are [`Thrown`] values: their file and line are the
//! `file` and `line` properties. The tests that throw http-kernel
//! exceptions (`testStatusCode`, `testHeadersForHttpException`,
//! `testCreate`) are in symfony-http-kernel's tests, as http-kernel
//! depends on this crate.
//!
//! Upstream: symfony/error-handler Tests/Exception/FlattenExceptionTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use php2rs_rustfony_error_handler::engine::{self, ClassEntry};
use php2rs_rustfony_error_handler::{FlattenException, Throwable};

fn thrown(class: &str, message: &str, code: i64) -> Thrown {
    let mut thrown = Thrown::new(class, message, code);
    thrown.properties.insert(
        "file",
        Value::String(PhpString::from("/app/tests/FlattenExceptionTest.php")),
    );
    thrown.properties.insert("line", Value::Int(42));
    thrown
}

/// `flattenDataProvider()`.
fn flatten_data_provider() -> [(Thrown, &'static str); 2] {
    [
        (thrown("Exception", "test", 123), "Exception"),
        (thrown("Error", "test", 123), "Error"),
    ]
}

/// `stringAndIntDataProvider()`.
fn string_and_int_data_provider() -> [Thrown; 2] {
    let mut string_code = thrown(
        "Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\StringErrorCodeException",
        "test2",
        0,
    );
    string_code
        .properties
        .insert("code", Value::String(PhpString::from("42S02")));
    [thrown("Exception", "test1", 123), string_code]
}

fn flatten(exception: &Thrown) -> FlattenException {
    FlattenException::create_from_throwable(exception, None, PhpArray::new())
}

#[test]
fn testFlattenHttpException() {
    for (exception, _expected_class) in flatten_data_provider() {
        let mut flattened = flatten(&exception);
        let flattened2 = flatten(&exception);

        flattened.set_previous(Some(Arc::new(flattened2)));

        assert_eq!(
            exception.message(),
            *flattened.get_message(),
            "The message is copied from the original exception."
        );
        assert_eq!(
            exception.code(),
            *flattened.get_code(),
            "The code is copied from the original exception."
        );
        assert_eq!(
            exception.class(),
            flattened.get_class(),
            "The class is set to the class of the original exception"
        );
    }
}

#[test]
fn testThrowable() {
    let error = Thrown::new("DivisionByZeroError", "Ouch", 42);
    let flattened = flatten(&error);

    assert_eq!(
        PhpString::from("Ouch"),
        *flattened.get_message(),
        "The message is copied from the original error."
    );
    assert_eq!(
        Value::Int(42),
        *flattened.get_code(),
        "The code is copied from the original error."
    );
    assert_eq!(
        "DivisionByZeroError",
        flattened.get_class(),
        "The class is set to the class of the original error"
    );
}

#[test]
fn testPrevious() {
    for (exception, _expected_class) in flatten_data_provider() {
        let mut flattened = flatten(&exception);
        let flattened2 = Arc::new(flatten(&exception));

        flattened.set_previous(Some(Arc::clone(&flattened2)));

        assert!(
            flattened
                .get_previous()
                .is_some_and(|previous| Arc::ptr_eq(previous, &flattened2))
        );

        let all_previous = flattened.get_all_previous();
        assert_eq!(1, all_previous.len());
        assert!(Arc::ptr_eq(&all_previous[0], &flattened2));
    }
}

#[test]
fn testPreviousError() {
    let mut exception = Thrown::new("Exception", "test", 123);
    exception.previous = Some(Box::new(Thrown::new("ParseError", "Oh noes!", 42)));

    let flattened = flatten(&exception);
    let Some(flattened) = flattened.get_previous() else {
        panic!("no previous exception");
    };

    assert_eq!(
        PhpString::from("Oh noes!"),
        *flattened.get_message(),
        "The message is copied from the original exception."
    );
    assert_eq!(
        Value::Int(42),
        *flattened.get_code(),
        "The code is copied from the original exception."
    );
    assert_eq!(
        "ParseError",
        flattened.get_class(),
        "The class is set to the class of the original exception"
    );
}

#[test]
fn testLine() {
    for (exception, _expected_class) in flatten_data_provider() {
        let flattened = flatten(&exception);
        assert_eq!(exception.line(), flattened.get_line());
    }
}

#[test]
fn testFile() {
    for (exception, _expected_class) in flatten_data_provider() {
        let flattened = flatten(&exception);
        assert_eq!(exception.file(), *flattened.get_file());
    }
}

#[test]
fn testCode() {
    for exception in string_and_int_data_provider() {
        let flattened = flatten(&exception);
        assert_eq!(exception.code(), *flattened.get_code());
    }
}

#[test]
fn testToArray() {
    for (exception, expected_class) in flatten_data_provider() {
        let mut flattened = flatten(&exception);
        flattened.set_trace(&[], Some(PhpString::from("foo.php")), Some(123));

        let string = |s: &str| Value::String(PhpString::from(s));
        let mut frame = PhpArray::new();
        for key in ["namespace", "short_class", "class", "type", "function"] {
            frame.insert(key, string(""));
        }
        frame.insert("file", string("foo.php"));
        frame.insert("line", Value::Int(123));
        frame.insert("args", Value::Array(PhpArray::new()));
        let mut entry = PhpArray::new();
        entry.insert("message", string("test"));
        entry.insert("class", string(expected_class));
        entry.insert("trace", Value::Array(PhpArray::list([Value::Array(frame)])));
        entry.insert("data", Value::Null);

        assert_eq!(PhpArray::list([Value::Array(entry)]), flattened.to_array());
    }
}

/// `flattenArgs()` through `setTrace()`: each argument as `[type, value]`.
#[test]
fn flatten_args_types() {
    let string = |s: &str| Value::String(PhpString::from(s));
    let mut args = PhpArray::new();
    args.insert(0, string("foo123"));
    args.insert(1, Value::Int(1));
    args.insert(2, Value::Null);
    args.insert(3, Value::Float(1.5));
    args.insert(4, Value::Bool(true));
    args.insert(5, Value::Array(PhpArray::list([Value::Int(7)])));
    let mut frame = PhpArray::new();
    frame.insert("class", string("App\\Controller\\Home"));
    frame.insert("type", string("->"));
    frame.insert("function", string("index"));
    frame.insert("args", Value::Array(args));

    let mut flattened = flatten(&Thrown::new("Exception", "test", 0));
    flattened.set_trace(&[frame], None, None);

    let trace = flattened.get_trace();
    assert_eq!(2, trace.len());
    assert_eq!(Some(&Value::Null), trace[0].get(&Key::from("file")));
    assert_eq!(
        Some(&string("App\\Controller")),
        trace[1].get(&Key::from("namespace"))
    );
    assert_eq!(
        Some(&string("Home")),
        trace[1].get(&Key::from("short_class"))
    );
    assert_eq!(Some(&Value::Null), trace[1].get(&Key::from("line")));
    let pair = |kind: &str, value: Value| Value::Array(PhpArray::list([string(kind), value]));
    let mut nested = PhpArray::new();
    nested.insert(0, pair("integer", Value::Int(7)));
    let expected = PhpArray::list([
        pair("string", string("foo123")),
        pair("integer", Value::Int(1)),
        pair("null", Value::Null),
        pair("float", Value::Float(1.5)),
        pair("boolean", Value::Bool(true)),
        pair("array", Value::Array(nested)),
    ]);
    assert_eq!(
        Some(&Value::Array(expected)),
        trace[1].get(&Key::from("args"))
    );
}

#[test]
fn testFlattenArgsOverLimit() {
    let big = Value::Array(PhpArray::list((1..=10_005).map(Value::Int)));
    let frame = |args: PhpArray| {
        let mut frame = PhpArray::new();
        frame.insert("args", Value::Array(args));
        frame
    };

    let mut flattened = flatten(&Thrown::new("Exception", "test", 0));
    flattened.set_trace(
        &[
            frame(PhpArray::list([big.clone()])),
            frame(PhpArray::list([big, Value::from("second")])),
        ],
        Some(PhpString::from(file!())),
        Some(i64::from(line!())),
    );

    let skipped = Value::Array(PhpArray::list([Value::Array(PhpArray::list([
        Value::from("array"),
        Value::from("*SKIPPED over 10000 entries*"),
    ]))]));
    let trace = flattened.get_trace();
    assert_eq!(Some(&skipped), trace[1].get(&Key::from("args")));
    assert_eq!(Some(&skipped), trace[2].get(&Key::from("args")));
}

#[test]
fn testAnonymousClass() {
    const HTTP: &str = "Symfony\\Component\\HttpKernel\\Exception\\NotFoundHttpException";
    let class = |parent: &str, line: u32| {
        let name = format!("{parent}@anonymous\0/app/tests/FlattenExceptionTest.php:{line}$0");
        engine::declare_class(ClassEntry::class(&name).extends(parent));
        name
    };
    let runtime = class("RuntimeException", 235);
    let http = class(HTTP, 240);

    let mut flattened = flatten(&thrown(&runtime, "", 0));
    assert_eq!("RuntimeException@anonymous", flattened.get_class());

    flattened.set_class(http);
    assert_eq!(format!("{HTTP}@anonymous"), flattened.get_class());

    let message = format!("Class \"{}\" blah.", class("RuntimeException", 245));
    let flattened = flatten(&thrown("Exception", &message, 0));
    assert_eq!(
        "Class \"RuntimeException@anonymous\" blah.",
        flattened.get_message().to_string_lossy()
    );
}
