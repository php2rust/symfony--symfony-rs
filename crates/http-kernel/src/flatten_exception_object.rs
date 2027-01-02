//! `FlattenException` as PHP-style code makes and changes it
//! (`FlattenException::createFromThrowable($exception)->setAsString(...)`),
//! and an application's own `ErrorRendererInterface` as a renderer of the
//! port.
//!
//! Not there: `create()` and `createWithDataRepresentation()`, and the
//! methods with a `Data` object.
//!
//! Upstream: none

use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};
use symfony_error_handler::error_renderer::ErrorRendererInterface;
use symfony_error_handler::{Error, FlattenException, Throwable};

use crate::throwable_object::{ErrorView, ThrowableObject, throwable_of};

/// The methods that change the object and give it back.
const SETTERS: [&str; 11] = [
    "setStatusCode",
    "setHeaders",
    "setClass",
    "setFile",
    "setLine",
    "setStatusText",
    "setMessage",
    "setCode",
    "setPrevious",
    "setTraceFromThrowable",
    "setAsString",
];

/// A `FlattenException` whose setters change it, as in PHP.
#[derive(Debug)]
pub struct FlattenExceptionObject {
    exception: Mutex<FlattenException>,
    /// `$this`, which the setters give back.
    this: Weak<Self>,
}

impl FlattenExceptionObject {
    /// The exception as a PHP value.
    pub fn value(exception: FlattenException) -> Value {
        Value::Object(Arc::new_cyclic(|this| Self {
            exception: Mutex::new(exception),
            this: Weak::clone(this),
        }))
    }

    /// The exception that `value` holds, when it is one.
    pub fn of(value: &Value) -> Option<FlattenException> {
        let object = value.as_object()?;
        if let Some(known) = object.downcast_ref::<Self>() {
            return Some(known.exception().clone());
        }
        object.downcast_ref::<FlattenException>().cloned()
    }

    /// `FlattenException::createFromThrowable($exception, $statusCode,
    /// $headers)`, with the arguments of PHP-style code.
    ///
    /// # Errors
    ///
    /// A `TypeError` when the first argument is not an exception.
    pub fn create_from_throwable(arguments: &[Value]) -> Result<Value, Thrown> {
        let given = arguments.first().unwrap_or(&Value::Null);
        let Some(throwable) = throwable_of(given) else {
            return Err(not_throwable("createFromThrowable", "exception", given));
        };
        let status_code = arguments.get(1).and_then(int);
        let headers = arguments.get(2).and_then(Value::as_array).cloned();
        Ok(Self::value(FlattenException::create_from_throwable(
            &ErrorView(&*throwable),
            status_code,
            headers.unwrap_or_default(),
        )))
    }

    fn exception(&self) -> MutexGuard<'_, FlattenException> {
        self.exception
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn set(&self, name: &str, given: &Value) -> Result<(), Thrown> {
        let text = || given.to_php_string().unwrap_or_default();
        let class = || text().to_string_lossy().into_owned();
        let mut exception = self.exception();
        match name {
            "setStatusCode" => exception.set_status_code(int(given).unwrap_or_default()),
            "setHeaders" => exception.set_headers(given.as_array().cloned().unwrap_or_default()),
            "setClass" => exception.set_class(class()),
            "setFile" => exception.set_file(text()),
            "setLine" => exception.set_line(int(given).unwrap_or_default()),
            "setStatusText" => exception.set_status_text(text()),
            "setMessage" => exception.set_message(text()),
            "setCode" => exception.set_code(given.clone()),
            "setPrevious" => exception.set_previous(Self::of(given).map(Arc::new)),
            "setTraceFromThrowable" => {
                let Some(throwable) = throwable_of(given) else {
                    return Err(not_throwable(name, "throwable", given));
                };
                exception.set_trace_from_throwable(&ErrorView(&*throwable))
            }
            _ => exception.set_as_string(given.to_php_string().filter(|_| !given.is_null())),
        };
        Ok(())
    }
}

const fn int(value: &Value) -> Option<i64> {
    match value {
        Value::Int(int) => Some(*int),
        _ => None,
    }
}

fn not_throwable(method: &str, parameter: &str, given: &Value) -> Thrown {
    Thrown::new(
        "TypeError",
        format!(
            "{}::{method}(): Argument #1 (${parameter}) must be of type Throwable, {} given",
            FlattenException::CLASS,
            given.debug_type()
        ),
        0,
    )
}

impl PhpObject for FlattenExceptionObject {
    fn class(&self) -> &str {
        FlattenException::CLASS
    }

    fn properties(&self) -> PhpArray {
        self.exception().properties()
    }

    fn instance_of(&self, class: &str) -> bool {
        self.exception().instance_of(class)
    }

    fn methods(&self) -> Vec<String> {
        let mut methods = self.exception().methods();
        methods.extend(SETTERS.map(str::to_owned));
        methods.push("toArray".to_owned());
        methods
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("toArray") {
            return Some(Ok(self.exception().to_array().into()));
        }
        let Some(setter) = SETTERS.iter().find(|own| own.eq_ignore_ascii_case(name)) else {
            return self.exception().call_method(name, arguments);
        };
        let given = arguments.first().unwrap_or(&Value::Null);
        Some(self.set(setter, given).map(|()| {
            let this = self.this.upgrade();
            this.map_or(Value::Null, |this| Value::Object(this as Object))
        }))
    }
}

/// A PHP object that is an `ErrorRendererInterface`: an application's own
/// error pages.
#[derive(Debug)]
pub(crate) struct PhpErrorRenderer(pub Object);

impl ErrorRendererInterface for PhpErrorRenderer {
    fn render(&self, exception: &dyn Throwable) -> Result<FlattenException, Error> {
        let exception = exception
            .object()
            .unwrap_or_else(|| ThrowableObject::value(Arc::new(thrown(exception))));
        let class = self.0.class();
        let rendered = self
            .0
            .call_method("render", &[exception])
            .unwrap_or_else(|| {
                let message = format!("Call to undefined method {class}::render()");
                Err(Thrown::new("Error", message, 0))
            })?;
        FlattenExceptionObject::of(&rendered).ok_or_else(|| {
            let message = format!(
                "{class}::render(): Return value must be of type {}, {} returned",
                FlattenException::CLASS,
                rendered.debug_type()
            );
            Box::new(Thrown::new("TypeError", message, 0)) as Error
        })
    }
}

/// An exception that is no PHP object, as one.
fn thrown(exception: &dyn Throwable) -> Thrown {
    let code = int(&exception.code()).unwrap_or_default();
    let mut thrown = Thrown::new(exception.class(), exception.message(), code);
    let previous = exception.previous();
    thrown.previous = previous.map(|previous| Box::new(self::thrown(&*previous)));
    thrown
}
