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

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value};

use crate::exception::{
    HttpException, PhpException, REQUEST_EXCEPTION_INTERFACE, Throwable, ancestry, class_of,
    converted, instance_of, message_of,
};
use crate::thrown::http_status;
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

/// The throwable a value holds: that of a [`ThrowableObject`], or a
/// [`Thrown`] with the exception object of PHP-style code.
pub fn throwable_of(value: &Value) -> Option<Throwable> {
    let Value::Object(object) = value else {
        return None;
    };
    if let Some(known) = object.downcast_ref::<ThrowableObject>() {
        return Some(Arc::clone(&known.0));
    }
    let is_throwable = object.instance_of("Throwable");
    is_throwable.then(|| Arc::new(Thrown::from_object(Arc::clone(object))) as Throwable)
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
        if let Some(e) = self.0.downcast_ref::<symfony_rate_limiter::Error>() {
            return e.class();
        }
        if let Some(e) = self.0.downcast_ref::<symfony_rate_limiter::LockError>() {
            return &e.class;
        }
        class_of(&*self.0)
    }

    /// The properties of PHP's `Exception` or `Error`; the file and the
    /// line only when they are known.
    fn properties(&self) -> PhpArray {
        let view = ErrorView(&*self.0);
        let mut properties = PhpArray::new();
        properties.insert(
            "\0*\0message",
            Value::String(symfony_error_handler::Throwable::message(&view)),
        );
        properties.insert("\0*\0code", symfony_error_handler::Throwable::code(&view));
        let file = symfony_error_handler::Throwable::file(&view);
        if !file.is_empty() {
            let line = symfony_error_handler::Throwable::line(&view);
            properties.insert("\0*\0file", Value::String(file));
            properties.insert("\0*\0line", Value::Int(line));
        }
        let previous = if self.instance_of("Error") {
            "\0Error\0previous"
        } else {
            "\0Exception\0previous"
        };
        properties.insert(
            previous,
            previous_of(&*self.0).map_or(Value::Null, |p| throwable_value(&p)),
        );
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        ancestry(&*self.0)
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
            || instance_of(&*self.0, class)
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
            "getPrevious" => previous_of(&*self.0).map_or(Value::Null, |p| throwable_value(&p)),
            "getStatusCode" => Value::Int(http?.get_status_code()),
            _ => Value::Array(http?.get_headers().clone()),
        }))
    }
}

/// A conversion of another crate's throwable to its PHP object (the
/// validator's `ValidationFailedException`, whose `getViolations()` this
/// crate does not know): `None` for a throwable of another type.
pub type ObjectConversion = fn(&Throwable) -> Option<Value>;

/// The conversions [`register_object_conversion`] registered.
static OBJECT_CONVERSIONS: std::sync::RwLock<Vec<ObjectConversion>> =
    std::sync::RwLock::new(Vec::new());

/// Registers the conversion of a crate's throwables to PHP objects (once).
pub fn register_object_conversion(conversion: ObjectConversion) {
    let mut conversions = OBJECT_CONVERSIONS
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if !conversions
        .iter()
        .any(|known| std::ptr::fn_addr_eq(*known, conversion))
    {
        conversions.push(conversion);
    }
}

/// A throwable as a PHP object: the object that PHP-style code threw, the
/// object a registered conversion gives, else a [`ThrowableObject`].
pub fn throwable_value(throwable: &Throwable) -> Value {
    let thrown = throwable.downcast_ref::<Thrown>();
    if let Some(object) = thrown.and_then(|thrown| thrown.object.as_ref()) {
        return Value::Object(Arc::clone(object));
    }
    let conversions = OBJECT_CONVERSIONS
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    conversions
        .iter()
        .find_map(|conversion| conversion(throwable))
        .unwrap_or_else(|| ThrowableObject::value(Arc::clone(throwable)))
}

/// `getPrevious()` of a throwable this crate knows.
pub fn previous_of(e: &(dyn Error + 'static)) -> Option<Throwable> {
    if let Some(thrown) = e.downcast_ref::<Thrown>() {
        return crate::thrown::previous(thrown);
    }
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
    instance_of(e, "Error")
}

/// `$e` with `$throwable` as the previous of the last throwable in its
/// chain (what `ErrorListener` sets by reflection). The chain is rebuilt,
/// as an `Arc`'s throwable cannot be changed. A throwable of a type this
/// crate does not rebuild becomes its `Thrown` copy (and so does
/// `$throwable` then). `None` is not returned in practice.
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
    // Any other throwable (one a container or another crate threw), as
    // the PHP throwable it is: a copy, with a copy of `$throwable`.
    let mut thrown = crate::exception::to_thrown(e);
    let mut innermost = &mut thrown;
    while innermost.previous.is_some() {
        innermost = innermost.previous.as_deref_mut()?;
    }
    innermost.previous = Some(Box::new(crate::exception::to_thrown(&**throwable)));
    Some(Arc::new(thrown))
}

/// A kernel throwable as symfony-error-handler reads it.
#[derive(Clone, Copy)]
pub struct ErrorView<'a>(pub &'a (dyn Error + 'static));

impl symfony_error_handler::Throwable for ErrorView<'_> {
    fn class(&self) -> String {
        if let Some(thrown) = self.0.downcast_ref::<Thrown>() {
            return thrown.class.clone();
        }
        if let Some(thrown) = converted(self.0) {
            return thrown.class;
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

    /// The object of a copy, as the view only borrows the throwable.
    fn object(&self) -> Option<Value> {
        fn copy<T: Error + Clone + Send + Sync + 'static>(
            error: &(dyn Error + 'static),
        ) -> Option<Throwable> {
            let error = error.downcast_ref::<T>()?;
            Some(Arc::new(error.clone()))
        }
        let copy = copy::<Thrown>(self.0)
            .or_else(|| copy::<HttpException>(self.0))
            .or_else(|| copy::<PhpException>(self.0))
            .or_else(|| copy::<UserException>(self.0))
            .unwrap_or_else(|| Arc::new(crate::exception::to_thrown(self.0)));
        Some(throwable_value(&copy))
    }

    fn previous_object(&self) -> Option<Value> {
        previous_of(self.0).map(|previous| throwable_value(&previous))
    }

    fn http_status(&self) -> Option<(i64, PhpArray)> {
        http_status(self.0)
    }

    fn is_request_exception(&self) -> bool {
        instance_of(self.0, REQUEST_EXCEPTION_INTERFACE)
    }
}
