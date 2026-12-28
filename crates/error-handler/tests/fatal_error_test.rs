//! Port of Symfony\Component\ErrorHandler\Tests\Error\FatalErrorTest.php.
//!
//! The trace of upstream's `new \Exception()` in a static closure is
//! written out: a frame of the closure, called by the test method.
//!
//! Upstream: symfony/error-handler Tests/Error/FatalErrorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_error_handler::engine::{self, E_ALL, E_ERROR, ErrorCallable};
use php2rs_rustfony_error_handler::error::{self, FATAL_ERROR};

/// `['type' => E_ERROR, 'message' => 'Whoops!', 'file' => ..., 'line' => 10]`.
fn error_array() -> PhpArray {
    let mut error = PhpArray::new();
    error.insert("type", Value::Int(E_ERROR));
    error.insert("message", Value::from("Whoops!"));
    error.insert("file", Value::from("/path/to/file.php"));
    error.insert("line", Value::Int(10));
    error
}

/// A trace frame: `file`, `line`, `function` and, if given, `args`.
fn frame(file: &str, line: i64, function: &str, args: Option<&[&str]>) -> Value {
    let mut frame = PhpArray::new();
    frame.insert("file", Value::from(file));
    frame.insert("line", Value::Int(line));
    frame.insert("function", Value::from(function));
    if let Some(args) = args {
        let mut list = PhpArray::new();
        for &arg in args {
            list.push(Value::from(arg)).unwrap();
        }
        frame.insert("args", Value::Array(list));
    }
    Value::Array(frame)
}

/// The trace of `(static fn () => new \Exception('Whoops!'))()`, each
/// frame given `'args' => ['foo']`.
fn original_exception_trace() -> PhpArray {
    let mut trace = PhpArray::new();
    trace
        .push(frame(file!(), 22, "{closure}", Some(&["foo"])))
        .unwrap();
    trace
        .push(frame(
            "/vendor/phpunit/phpunit/src/Framework/TestCase.php",
            1_337,
            "testGetTraceWithoutTraceArgs",
            Some(&["foo"]),
        ))
        .unwrap();
    trace
}

#[test]
fn testGetTraceWithoutTraceArgs() {
    let original_exception_trace = original_exception_trace();
    let fatal_exception = error::fatal_error(
        FATAL_ERROR,
        b"Whoops!",
        10,
        error_array(),
        false,
        Some(original_exception_trace.clone()),
    );

    let mut expected_trace = PhpArray::new();
    for (_, frame) in original_exception_trace.iter() {
        let Value::Array(frame) = frame else {
            panic!("a frame is an array");
        };
        assert!(frame.contains_key(&"args".into()));
        let mut frame = frame.clone();
        frame.remove(&"args".into());
        expected_trace.push(Value::Array(frame)).unwrap();
    }

    assert!(!expected_trace.is_empty());
    assert_eq!(expected_trace, error::trace(&fatal_exception));
}

#[test]
fn testGetTraceAsStringDoesNotTriggerWarning() {
    let fatal_exception = error::fatal_error(
        FATAL_ERROR,
        b"Whoops!",
        10,
        error_array(),
        false,
        Some(original_exception_trace()),
    );
    engine::set_error_handler(
        Some(ErrorCallable::closure(Arc::new(
            |_, message: &[u8], _, _| {
                panic!(
                    "Error handler should not be called. Received error: {}",
                    String::from_utf8_lossy(message)
                )
            },
        ))),
        E_ALL,
    );

    let text = error::trace_as_string(&fatal_exception);
    engine::restore_error_handler();

    assert!(text.ends_with(b"{main}"));
}

#[test]
fn testGetErrorDoesNotKeepTheTrace() {
    let mut trace = PhpArray::new();
    trace
        .push(frame("/path/to/caller.php", 20, "foo", Some(&["secret"])))
        .unwrap();
    let mut error = error_array();
    error.insert("trace", Value::Array(trace.clone()));

    let fatal_error =
        error::fatal_error(FATAL_ERROR, b"Whoops!", 0, error, true, Some(trace.clone()));

    assert_eq!(trace, error::trace(&fatal_error));
    assert_eq!(error_array(), error::get_error(&fatal_error));
}
