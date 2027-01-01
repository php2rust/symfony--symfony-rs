//! Port of Symfony\Component\Messenger\Stamp\ErrorDetailsStamp.php: the
//! class, code and message of the exception a message failed with, and
//! its `FlattenException` without traces.
//!
//! The `FlattenException` travels as error-handler's
//! [`FlattenException`], written and read with PHP's private properties
//! ([`FlattenExceptionObject`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Stamp/ErrorDetailsStamp.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::json::{self, JSON_INVALID_UTF8_SUBSTITUTE};
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, PhpString, Thrown, Value};
use symfony_error_handler::FlattenException;

use super::{StampInterface, private_properties, stamp_instance_of};
use crate::exception::{HandlerFailedException, Throwable};
use crate::transport::serialization::classes::{declared, type_error, uninitialized};

const RECOVERABLE_EXCEPTION_INTERFACE: &str =
    "Symfony\\Component\\Messenger\\Exception\\RecoverableExceptionInterface";

/// `ErrorDetailsStamp`.
#[derive(Debug, Clone, PartialEq)]
pub struct ErrorDetailsStamp {
    exception_class: String,
    /// `int|string`.
    exception_code: Value,
    exception_message: PhpString,
    flatten_exception: Option<Arc<FlattenException>>,
}

impl ErrorDetailsStamp {
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\Stamp\\ErrorDetailsStamp";

    /// `new ErrorDetailsStamp($exceptionClass, $exceptionCode,
    /// $exceptionMessage, $flattenException)`; the code is an int or a
    /// string.
    pub fn new(
        exception_class: impl Into<String>,
        exception_code: Value,
        exception_message: impl Into<PhpString>,
        flatten_exception: Option<FlattenException>,
    ) -> Self {
        Self {
            exception_class: exception_class.into(),
            exception_code,
            exception_message: exception_message.into(),
            flatten_exception: flatten_exception.map(Arc::new),
        }
    }

    /// `ErrorDetailsStamp::create($throwable)`.
    pub fn create(throwable: &Throwable) -> Self {
        let mut throwable = Arc::clone(throwable);
        if throwable.is_a(HandlerFailedException::CLASS)
            && let Some(previous) = throwable.previous()
        {
            throwable = previous;
        }

        let flatten_exception = (!throwable.is_a(RECOVERABLE_EXCEPTION_INTERFACE)).then(|| {
            let flatten = FlattenException::create_from_throwable(
                throwable.as_flatten_throwable(),
                None,
                PhpArray::new(),
            );
            portable(flatten)
        });

        Self::new(
            throwable.class(),
            throwable.code(),
            replace_invalid_utf8(throwable.message()),
            flatten_exception,
        )
    }

    /// `getExceptionClass()`.
    pub fn get_exception_class(&self) -> &str {
        &self.exception_class
    }

    /// `getExceptionCode()`: an int or a string.
    pub const fn get_exception_code(&self) -> &Value {
        &self.exception_code
    }

    /// `getExceptionMessage()`.
    pub const fn get_exception_message(&self) -> &PhpString {
        &self.exception_message
    }

    /// `getFlattenException()`.
    pub fn get_flatten_exception(&self) -> Option<&FlattenException> {
        self.flatten_exception.as_deref()
    }

    /// `getFlattenException()`, the shared exception.
    pub fn get_flatten_exception_arc(&self) -> Option<Arc<FlattenException>> {
        self.flatten_exception.clone()
    }

    /// `equals($that)`.
    pub fn equals(&self, that: Option<&Self>) -> bool {
        let Some(that) = that else {
            return false;
        };

        // compare codes as strings: XML does not preserve their type
        if let (Some(this), Some(that)) = (&self.flatten_exception, &that.flatten_exception) {
            return this.get_class() == that.get_class()
                && code_string(this.get_code()) == code_string(that.get_code())
                && this.get_file() == that.get_file()
                && this.get_line() == that.get_line();
        }

        self.exception_class == that.exception_class
            && code_string(&self.exception_code) == code_string(&that.exception_code)
            && self.exception_message == that.exception_message
    }

    /// The stamp `unserialize()` rebuilds: `string $exceptionClass`,
    /// `int|string $exceptionCode`, `string $exceptionMessage`,
    /// `?FlattenException $flattenException`.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError`, or an `Error` when the data did not set one.
    pub fn from_properties(properties: &PhpArray) -> Result<Self, Thrown> {
        let (mut class, mut code, mut message, mut flatten) = (None, None, None, None);
        for (name, value) in declared(properties, Self::CLASS) {
            match (name.as_str(), value) {
                ("exceptionClass", Value::String(s)) => {
                    class = Some(s.to_string_lossy().into_owned());
                }
                ("exceptionCode", value @ (Value::Int(_) | Value::String(_))) => {
                    code = Some(value);
                }
                ("exceptionMessage", Value::String(s)) => message = Some(s),
                ("flattenException", Value::Null) => flatten = None,
                ("flattenException", Value::Object(object))
                    if object.downcast_ref::<FlattenExceptionObject>().is_some() =>
                {
                    flatten = object
                        .downcast_ref::<FlattenExceptionObject>()
                        .map(|o| Arc::clone(&o.0));
                }
                (name @ ("exceptionClass" | "exceptionMessage"), value) => {
                    return Err(type_error(Self::CLASS, name, "string", &value));
                }
                ("exceptionCode", value) => {
                    return Err(type_error(
                        Self::CLASS,
                        "exceptionCode",
                        "string|int",
                        &value,
                    ));
                }
                ("flattenException", value) => {
                    return Err(type_error(
                        Self::CLASS,
                        "flattenException",
                        "?Symfony\\Component\\ErrorHandler\\Exception\\FlattenException",
                        &value,
                    ));
                }
                _ => {}
            }
        }
        Ok(Self {
            exception_class: class.ok_or_else(|| uninitialized(Self::CLASS, "exceptionClass"))?,
            exception_code: code.ok_or_else(|| uninitialized(Self::CLASS, "exceptionCode"))?,
            exception_message: message
                .ok_or_else(|| uninitialized(Self::CLASS, "exceptionMessage"))?,
            // a promoted nullable property without a default stays
            // uninitialized; PHP only throws when it is read
            flatten_exception: flatten,
        })
    }
}

/// `replaceInvalidUtf8($message)`: exception messages can hold any bytes,
/// but not all formats can encode them.
fn replace_invalid_utf8(message: PhpString) -> PhpString {
    if std::str::from_utf8(message.as_bytes()).is_ok() {
        return message;
    }
    let flags = JSON_INVALID_UTF8_SUBSTITUTE;
    json::encode(&Value::String(message.clone()), flags, 512)
        .ok()
        .and_then(|encoded| json::decode_assoc(encoded.json?.as_bytes(), 512, false).ok())
        .and_then(|decoded| decoded.to_php_string())
        .unwrap_or(message)
}

/// `$flattenException->setTrace([], $file, $line)` and
/// `setMessage(self::replaceInvalidUtf8(...))` on the exception and each
/// previous one.
fn portable(mut flatten: FlattenException) -> FlattenException {
    let file = flatten.get_file().clone();
    let line = flatten.get_line();
    flatten.set_trace(&[], Some(file), Some(line));
    let message = replace_invalid_utf8(flatten.get_message().clone());
    flatten.set_message(message);
    if let Some(previous) = flatten.get_previous().cloned() {
        flatten.set_previous(Some(Arc::new(portable((*previous).clone()))));
    }
    flatten
}

/// `(string) $code` of an int or a string.
fn code_string(code: &Value) -> Vec<u8> {
    match code {
        Value::String(s) => s.as_bytes().to_vec(),
        Value::Int(i) => i.to_string().into_bytes(),
        other => php2rs_compatibility_tools::value::ops::to_string(other)
            .map_or_else(|_| Vec::new(), |s| s.as_bytes().to_vec()),
    }
}

impl PhpObject for ErrorDetailsStamp {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn methods(&self) -> Vec<String> {
        crate::stamp::getter_names(self)
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        crate::stamp::call_getter(self, name)
    }

    fn properties(&self) -> PhpArray {
        private_properties(
            Self::CLASS,
            vec![
                ("exceptionClass", Value::from(self.exception_class.as_str())),
                ("exceptionCode", self.exception_code.clone()),
                (
                    "exceptionMessage",
                    Value::String(self.exception_message.clone()),
                ),
                (
                    "flattenException",
                    self.flatten_exception
                        .as_ref()
                        .map_or(Value::Null, FlattenExceptionObject::value),
                ),
            ],
        )
    }

    fn instance_of(&self, class: &str) -> bool {
        stamp_instance_of(class, false)
    }
}

impl StampInterface for ErrorDetailsStamp {}

/// A [`FlattenException`] as `serialize()` writes it and `unserialize()`
/// reads it: its private properties.
#[derive(Debug, Clone)]
pub struct FlattenExceptionObject(pub Arc<FlattenException>);

impl FlattenExceptionObject {
    /// The exception as a PHP value.
    pub fn value(exception: &Arc<FlattenException>) -> Value {
        Value::Object(Arc::new(Self(Arc::clone(exception))) as Object)
    }

    /// The object `unserialize()` rebuilds from the properties it read.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError`, or an `Error` when the data did not set one.
    pub fn from_properties(properties: &PhpArray) -> Result<Self, Thrown> {
        let previous_of = |value: &Value| {
            value
                .as_object()?
                .downcast_ref::<Self>()
                .map(|o| Arc::clone(&o.0))
        };
        FlattenException::from_serialized_properties(
            &declared(properties, FlattenException::CLASS),
            &previous_of,
        )
        .map(|exception| Self(Arc::new(exception)))
    }
}

impl PhpObject for FlattenExceptionObject {
    fn class(&self) -> &str {
        FlattenException::CLASS
    }

    fn properties(&self) -> PhpArray {
        self.0.serialized_properties(&Self::value)
    }
}
