//! [`Throwable`]: what `FlattenException::createFromThrowable()` reads of
//! an exception (`\Throwable`'s getters, and `instanceof`
//! `HttpExceptionInterface` or `RequestExceptionInterface`, whose crates
//! depend on this one). [`php_value::Thrown`] is one: its file and line
//! are its `file` and `line` properties, and its code its `code`, or the
//! `code` property when that is a string (`PDOException`).
//!
//! Upstream: none

use php_value::{Key, PhpArray, PhpString, Thrown, Value};

/// A PHP `\Throwable`, as `FlattenException` reads it.
pub trait Throwable {
    /// `get_debug_type($exception)`.
    fn class(&self) -> String;

    /// `getMessage()`.
    fn message(&self) -> PhpString;

    /// `getCode()`: an int, or a string (`PDOException`).
    fn code(&self) -> Value {
        Value::Int(0)
    }

    /// `getFile()`: `""` for an error without one.
    fn file(&self) -> PhpString {
        PhpString::default()
    }

    /// `getLine()`.
    fn line(&self) -> i64 {
        0
    }

    /// `getTrace()`: the frames, each an array with `file`, `line`,
    /// `function`, `class`, `type` and `args`; none for a Rust error.
    fn trace(&self) -> Vec<PhpArray> {
        Vec::new()
    }

    /// `getTraceAsString()`: PHP's text for a throw outside any function.
    fn trace_as_string(&self) -> PhpString {
        PhpString::from("#0 {main}")
    }

    /// `getPrevious()`.
    fn previous(&self) -> Option<&dyn Throwable> {
        None
    }

    /// `instanceof HttpExceptionInterface`: its `getStatusCode()` and
    /// `getHeaders()`.
    fn http_status(&self) -> Option<(i64, PhpArray)> {
        None
    }

    /// `instanceof RequestExceptionInterface` (http-foundation's).
    fn is_request_exception(&self) -> bool {
        false
    }
}

impl Throwable for Thrown {
    fn class(&self) -> String {
        self.class.clone()
    }

    fn message(&self) -> PhpString {
        self.message.clone()
    }

    fn code(&self) -> Value {
        match self.properties.get(&Key::from("code")) {
            Some(code @ Value::String(_)) => code.clone(),
            _ => Value::Int(self.code),
        }
    }

    fn file(&self) -> PhpString {
        match self.properties.get(&Key::from("file")) {
            Some(Value::String(file)) => file.clone(),
            _ => PhpString::default(),
        }
    }

    fn line(&self) -> i64 {
        match self.properties.get(&Key::from("line")) {
            Some(Value::Int(line)) => *line,
            _ => 0,
        }
    }

    fn previous(&self) -> Option<&dyn Throwable> {
        self.previous.as_deref().map(|p| p as &dyn Throwable)
    }
}
