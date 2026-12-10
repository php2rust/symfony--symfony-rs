//! A kernel throwable as a PHP object and as symfony-error-handler reads
//! one:
//! - [`ThrowableObject`]: the value of the `exception` request attribute
//!   that `ErrorListener` sets for the error controller, with the
//!   throwable's getters; [`throwable_of`] gives the throwable back;
//! - [`ErrorView`]: an [`symfony_error_handler::Throwable`] over any
//!   kernel throwable (`FlattenException::createFromThrowable()`).
//!
//! A Rust error has no PHP file or line (PLAN.md decision 23):
//! [`PhpException`] and [`UserException`] have them only when given, a
//! [`Thrown`] in its `file` and `line` properties.
//!
//! Upstream: none

use std::error::Error;
use std::sync::Arc;

use php_value::{PhpArray, PhpObject, PhpString, Thrown, Value};

use crate::exception::{
    HttpException, PhpException, REQUEST_EXCEPTION_INTERFACE, Throwable, ancestry, class_of,
    instance_of, message_of,
};
use crate::user_exception::UserException;

/// A throwable as a PHP object.
#[derive(Debug, Clone)]
pub struct ThrowableObject(pub Throwable);

impl ThrowableObject {
    /// The throwable as a PHP value.
    pub fn value(throwable: Throwable) -> Value {
        Value::new_object(Self(throwable))
    }
}

/// The throwable a [`ThrowableObject`] value holds.
pub fn throwable_of(value: &Value) -> Option<Throwable> {
    let Value::Object(object) = value else {
        return None;
    };
    object
        .downcast_ref::<ThrowableObject>()
        .map(|o| Arc::clone(&o.0))
}

const METHODS: [&str; 7] = [
    "getMessage",
    "getCode",
    "getFile",
    "getLine",
    "getPrevious",
    "getStatusCode",
    "getHeaders",
];

impl PhpObject for ThrowableObject {
    fn class(&self) -> &str {
        if let Some(thrown) = self.0.downcast_ref::<Thrown>() {
            return &thrown.class;
        }
        class_of(&*self.0)
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        ancestry(&*self.0)
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        let http = self.0.downcast_ref::<HttpException>().is_some();
        METHODS
            .iter()
            .filter(|m| http || !m.starts_with("getStatus") && **m != "getHeaders")
            .map(|m| (*m).to_owned())
            .collect()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let view = ErrorView(&*self.0);
        let method = METHODS.iter().find(|m| m.eq_ignore_ascii_case(name))?;
        let http = self.0.downcast_ref::<HttpException>();
        Some(Ok(match *method {
            "getMessage" => Value::String(symfony_error_handler::Throwable::message(&view)),
            "getCode" => symfony_error_handler::Throwable::code(&view),
            "getFile" => Value::String(symfony_error_handler::Throwable::file(&view)),
            "getLine" => Value::Int(symfony_error_handler::Throwable::line(&view)),
            "getPrevious" => previous_of(&*self.0).map_or(Value::Null, Self::value),
            "getStatusCode" => Value::Int(http?.get_status_code()),
            _ => Value::Array(http?.get_headers().clone()),
        }))
    }
}

/// `getPrevious()` of a throwable this crate knows.
pub fn previous_of(e: &(dyn Error + 'static)) -> Option<Throwable> {
    if let Some(e) = e.downcast_ref::<PhpException>() {
        return e.get_previous().cloned();
    }
    if let Some(e) = e.downcast_ref::<HttpException>() {
        return e.get_previous().cloned();
    }
    if let Some(e) = e.downcast_ref::<UserException>() {
        return e.get_previous().cloned();
    }
    None
}

/// `$e instanceof \Error`.
pub fn is_error(e: &(dyn Error + 'static)) -> bool {
    if let Some(thrown) = e.downcast_ref::<Thrown>() {
        return thrown.class.ends_with("Error");
    }
    instance_of(e, "Error")
}

/// `$e` with `$throwable` as the previous of the last throwable in its
/// chain (what `ErrorListener` sets by reflection). The chain is rebuilt,
/// as an `Arc`'s throwable cannot be changed; `None` when a throwable in
/// it is not one this crate can rebuild.
pub fn with_innermost_previous(
    e: &(dyn Error + 'static),
    throwable: &Throwable,
) -> Option<Throwable> {
    let rebuilt = |previous: Option<&Throwable>| match previous {
        None => Some(Arc::clone(throwable)),
        Some(previous) => with_innermost_previous(&**previous, throwable),
    };
    if let Some(e) = e.downcast_ref::<PhpException>() {
        let mut e = e.clone();
        let previous = rebuilt(e.get_previous())?;
        e = e.with_previous(previous);
        return Some(Arc::new(e));
    }
    if let Some(e) = e.downcast_ref::<UserException>() {
        let mut e = e.clone();
        e.previous = Some(rebuilt(e.previous.as_ref())?);
        return Some(Arc::new(e));
    }
    if let Some(e) = e.downcast_ref::<HttpException>() {
        let mut e = e.clone();
        let previous = rebuilt(e.get_previous())?;
        e.set_previous(Some(previous));
        return Some(Arc::new(e));
    }
    None
}

/// A kernel throwable as symfony-error-handler reads it.
#[derive(Clone, Copy)]
pub struct ErrorView<'a>(pub &'a (dyn Error + 'static));

impl symfony_error_handler::Throwable for ErrorView<'_> {
    fn class(&self) -> String {
        if let Some(thrown) = self.0.downcast_ref::<Thrown>() {
            return thrown.class.clone();
        }
        class_of(self.0).to_owned()
    }

    fn message(&self) -> PhpString {
        if let Some(thrown) = self.0.downcast_ref::<Thrown>() {
            return thrown.message.clone();
        }
        message_of(self.0)
    }

    fn code(&self) -> Value {
        if let Some(thrown) = self.0.downcast_ref::<Thrown>() {
            return symfony_error_handler::Throwable::code(thrown);
        }
        if let Some(e) = self.0.downcast_ref::<PhpException>() {
            return Value::Int(e.get_code());
        }
        if let Some(e) = self.0.downcast_ref::<HttpException>() {
            return Value::Int(e.get_code());
        }
        if let Some(e) = self.0.downcast_ref::<UserException>() {
            return Value::Int(e.get_code());
        }
        Value::Int(0)
    }

    fn file(&self) -> PhpString {
        if let Some(thrown) = self.0.downcast_ref::<Thrown>() {
            return symfony_error_handler::Throwable::file(thrown);
        }
        if let Some(e) = self.0.downcast_ref::<PhpException>() {
            return e.get_file().clone();
        }
        if let Some(e) = self.0.downcast_ref::<UserException>() {
            return e.file.clone();
        }
        PhpString::default()
    }

    fn line(&self) -> i64 {
        if let Some(thrown) = self.0.downcast_ref::<Thrown>() {
            return symfony_error_handler::Throwable::line(thrown);
        }
        if let Some(e) = self.0.downcast_ref::<PhpException>() {
            return e.get_line();
        }
        if let Some(e) = self.0.downcast_ref::<UserException>() {
            return e.line;
        }
        0
    }

    fn previous(&self) -> Option<Box<dyn symfony_error_handler::Throwable + '_>> {
        if let Some(thrown) = self.0.downcast_ref::<Thrown>() {
            return symfony_error_handler::Throwable::previous(thrown);
        }
        self.0
            .source()
            .map(|p| Box::new(ErrorView(p)) as Box<dyn symfony_error_handler::Throwable + '_>)
    }

    fn http_status(&self) -> Option<(i64, PhpArray)> {
        self.0
            .downcast_ref::<HttpException>()
            .map(|e| (e.get_status_code(), e.get_headers().clone()))
    }

    fn is_request_exception(&self) -> bool {
        instance_of(self.0, REQUEST_EXCEPTION_INTERFACE)
    }
}
