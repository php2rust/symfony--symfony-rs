//! [`Throwable`]: what `FlattenException::createFromThrowable()` reads of
//! an exception (`\Throwable`'s getters, and `instanceof`
//! `HttpExceptionInterface` or `RequestExceptionInterface`, whose crates
//! depend on this one). [`php2rs_compatibility_tools::value::Thrown`] is one: its file and line
//! are its `file` and `line` properties, and its code its `code`, or the
//! `code` property when that is a string (`PDOException`). One with
//! `HttpException`'s `statusCode` and `headers` properties is an
//! `HttpExceptionInterface`.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};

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
    fn previous(&self) -> Option<Box<dyn Throwable + '_>> {
        None
    }

    /// `$exception` as a PHP object, for an application's own error renderer:
    /// `None` when none of its crate gives one.
    fn object(&self) -> Option<Value> {
        None
    }

    /// `getPrevious()` as a PHP object, for code that reads the exception
    /// through `PhpObject` (the serializer's `exception` context): `None`
    /// when it has none, or none of its crate gives one.
    fn previous_object(&self) -> Option<Value> {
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

    /// The properties that the exception's class adds to those of
    /// `\Exception` or `\Error`, named as in PHP or as `(array)` writes
    /// them (`"\0*\0name"`). The error page shows them.
    fn own_properties(&self) -> PhpArray {
        PhpArray::new()
    }

    /// `(new \ReflectionClass($exception))->getFileName()`: `""` when it
    /// is not known. The error page opens the properties of an exception
    /// that the application declares.
    fn class_file(&self) -> PhpString {
        PhpString::default()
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

    fn object(&self) -> Option<Value> {
        self.object.clone().map(Value::Object)
    }

    fn http_status(&self) -> Option<(i64, PhpArray)> {
        match (self.property("statusCode"), self.property("headers")) {
            (Some(Value::Int(status_code)), Some(Value::Array(headers))) => {
                Some((*status_code, headers.clone()))
            }
            _ => None,
        }
    }

    fn own_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        for (name, value) in self.properties.iter() {
            let bytes = name.bytes();
            if !matches!(
                &bytes[..],
                b"message" | b"code" | b"file" | b"line" | b"trace" | b"previous"
            ) {
                properties.insert(name.clone(), value.clone());
            }
        }
        properties
    }

    fn previous(&self) -> Option<Box<dyn Throwable + '_>> {
        self.previous
            .as_deref()
            .map(|p| Box::new(p) as Box<dyn Throwable + '_>)
    }
}

impl<T: Throwable + ?Sized> Throwable for &T {
    fn class(&self) -> String {
        (**self).class()
    }

    fn message(&self) -> PhpString {
        (**self).message()
    }

    fn code(&self) -> Value {
        (**self).code()
    }

    fn file(&self) -> PhpString {
        (**self).file()
    }

    fn line(&self) -> i64 {
        (**self).line()
    }

    fn trace(&self) -> Vec<PhpArray> {
        (**self).trace()
    }

    fn trace_as_string(&self) -> PhpString {
        (**self).trace_as_string()
    }

    fn previous(&self) -> Option<Box<dyn Throwable + '_>> {
        (**self).previous()
    }

    fn object(&self) -> Option<Value> {
        (**self).object()
    }

    fn previous_object(&self) -> Option<Value> {
        (**self).previous_object()
    }

    fn http_status(&self) -> Option<(i64, PhpArray)> {
        (**self).http_status()
    }

    fn is_request_exception(&self) -> bool {
        (**self).is_request_exception()
    }

    fn own_properties(&self) -> PhpArray {
        (**self).own_properties()
    }

    fn class_file(&self) -> PhpString {
        (**self).class_file()
    }
}
