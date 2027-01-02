//! A middleware that an application wrote as a PHP class: the bus calls its
//! `handle()` by name, with an envelope and a stack whose `next()` and
//! `handle()` PHP code can call.
//!
//! An exception of a later middleware that the own one lets through (or the
//! previous one of it) stays the one that was thrown, so that the code around
//! the bus still sees its class and its data.
//!
//! Upstream: none

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};

use super::{MIDDLEWARE_INTERFACE, MiddlewareObject, middleware_or_error};
use crate::Envelope;
use crate::exception::{Result, Throwable, to_thrown};
use crate::middleware::{Middleware, MiddlewareInterface, StackInterface};

const STACK_INTERFACE: &str = "Symfony\\Component\\Messenger\\Middleware\\StackInterface";
const STACK_MIDDLEWARE: &str = "Symfony\\Component\\Messenger\\Middleware\\StackMiddleware";

/// The exceptions that later middleware threw into PHP code.
type Errors = Arc<Mutex<Vec<Throwable>>>;

/// `$throwable` as PHP code sees it; `errors` keeps the original.
fn throw(error: Throwable, errors: &Errors) -> Thrown {
    let thrown = to_thrown(&error);
    errors
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(error);
    thrown
}

/// The original of an exception that came back from PHP code.
fn original(thrown: Thrown, errors: &Errors) -> Throwable {
    let errors = errors.lock().unwrap_or_else(PoisonError::into_inner);
    for error in errors.iter().rev() {
        let mut current = Some(Arc::clone(error));
        while let Some(error) = current {
            if to_thrown(&error) == thrown {
                return error;
            }
            current = error.previous();
        }
    }
    Arc::new(thrown)
}

/// A middleware of an application.
pub(super) struct OwnMiddleware(pub(super) Object);

impl MiddlewareInterface for OwnMiddleware {
    fn debug_type(&self) -> String {
        self.0.class().to_owned()
    }

    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        let errors = Errors::default();
        let stack = StackObject {
            stack: stack.fork(),
            errors: Arc::clone(&errors),
        };
        let arguments = [
            Value::Object(envelope.into_object()),
            Value::new_object(stack),
        ];
        let class = self.0.class();
        let result = self
            .0
            .call_method("handle", &arguments)
            .unwrap_or_else(|| {
                let message = format!("Call to undefined method {class}::handle()");
                Err(Thrown::new("Error", message, 0))
            })
            .map_err(|thrown| original(thrown, &errors))?;
        envelope_of(&result).ok_or_else(|| {
            let message = format!(
                "{class}::handle(): Return value must be of type {}, {} returned",
                Envelope::CLASS,
                result.debug_type()
            );
            Arc::new(Thrown::new("TypeError", message, 0)) as Throwable
        })
    }
}

fn envelope_of(value: &Value) -> Option<Envelope> {
    value.as_object()?.downcast_ref::<Envelope>().cloned()
}

/// The stack that PHP code gets.
struct StackObject {
    stack: Box<dyn StackInterface>,
    errors: Errors,
}

impl fmt::Debug for StackObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(STACK_MIDDLEWARE)
    }
}

impl PhpObject for StackObject {
    fn class(&self) -> &str {
        STACK_MIDDLEWARE
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [STACK_MIDDLEWARE, STACK_INTERFACE, MIDDLEWARE_INTERFACE]
            .iter()
            .any(|name| name.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }

    fn methods(&self) -> Vec<String> {
        vec!["next".to_owned(), "handle".to_owned()]
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("next") {
            let middleware = self.stack.next();
            return Some(Ok(Value::new_object(NextObject {
                class: middleware.debug_type(),
                middleware,
                errors: Arc::clone(&self.errors),
            })));
        }
        name.eq_ignore_ascii_case("handle")
            .then(|| Ok(arguments.first().cloned().unwrap_or_default()))
    }
}

/// The middleware that `next()` gives to PHP code.
struct NextObject {
    class: String,
    middleware: Middleware,
    errors: Errors,
}

impl fmt::Debug for NextObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.class)
    }
}

impl PhpObject for NextObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(&self.class) || class.eq_ignore_ascii_case(MIDDLEWARE_INTERFACE)
    }

    fn methods(&self) -> Vec<String> {
        vec!["handle".to_owned()]
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("handle")
            .then(|| call_handle(&self.class, &self.middleware, arguments, &self.errors))
    }
}

impl MiddlewareObject {
    /// `handle($envelope, $stack)`, for an application's middleware that
    /// decorates this one.
    pub(super) fn handle(&self, arguments: &[Value]) -> std::result::Result<Value, Thrown> {
        let errors = arguments
            .get(1)
            .and_then(Value::as_object)
            .and_then(|stack| stack.downcast_ref::<StackObject>())
            .map_or_else(Errors::default, |stack| Arc::clone(&stack.errors));
        call_handle(self.class, &self.middleware(), arguments, &errors)
    }
}

/// `$middleware->handle($envelope, $stack)` from PHP code.
fn call_handle(
    class: &str,
    middleware: &Middleware,
    arguments: &[Value],
    errors: &Errors,
) -> std::result::Result<Value, Thrown> {
    let type_error = |position: usize, name: &str, expected: &str| {
        let given = arguments.get(position - 1).cloned().unwrap_or_default();
        Thrown::new(
            "TypeError",
            format!(
                "{class}::handle(): Argument #{position} (${name}) must be of type {expected}, {} given",
                given.debug_type()
            ),
            0,
        )
    };
    let envelope = arguments.first().and_then(envelope_of);
    let envelope = envelope.ok_or_else(|| type_error(1, "envelope", Envelope::CLASS))?;
    let stack = arguments.get(1).and_then(Value::as_object);
    let stack = stack.ok_or_else(|| type_error(2, "stack", STACK_INTERFACE))?;
    let result = match stack.downcast_ref::<StackObject>() {
        Some(stack) => middleware.handle(envelope, &*stack.stack),
        None if stack.instance_of(STACK_INTERFACE) => {
            middleware.handle(envelope, &OwnStack(Arc::clone(stack)))
        }
        None => return Err(type_error(2, "stack", STACK_INTERFACE)),
    };
    result
        .map(|envelope| Value::Object(envelope.into_object()))
        .map_err(|error| throw(error, errors))
}

/// A stack that an application wrote as a PHP class.
struct OwnStack(Object);

impl StackInterface for OwnStack {
    fn next(&self) -> Middleware {
        match self.0.call_method("next", &[]) {
            Some(Ok(next)) => middleware_or_error(&next),
            Some(Err(thrown)) => Arc::new(Failed(thrown)),
            None => middleware_or_error(&Value::Object(Arc::clone(&self.0))),
        }
    }

    fn fork(&self) -> Box<dyn StackInterface> {
        Box::new(Self(Arc::clone(&self.0)))
    }
}

/// The exception of the `next()` of an [`OwnStack`].
struct Failed(Thrown);

impl MiddlewareInterface for Failed {
    fn handle(&self, _envelope: Envelope, _stack: &dyn StackInterface) -> Result<Envelope> {
        Err(Arc::new(self.0.clone()))
    }
}
