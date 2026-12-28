//! `ControllerArgumentsEvent` as the argument of a container's closure
//! (`closure([service('argument_resolver.request_payload'),
//! 'onKernelControllerArguments'])`): the event, and what the listener
//! throws, which a [`Thrown`] alone cannot carry (the status of an
//! `HttpException`).
//!
//! Upstream: none

use std::fmt;
use std::sync::{Mutex, PoisonError};

use php2rs_compatibility_tools::value::value::PhpObject;
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use symfony_dependency_injection::closure::Closure;

use crate::event::ControllerArgumentsEvent;
use crate::exception::{Throwable, to_thrown};

/// The event as a PHP value.
struct EventObject {
    event: ControllerArgumentsEvent,
    failure: Mutex<Option<Throwable>>,
}

impl fmt::Debug for EventObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ControllerArgumentsEvent")
    }
}

impl PhpObject for EventObject {
    fn class(&self) -> &str {
        ControllerArgumentsEvent::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// `$closure($event)`.
///
/// # Errors
///
/// What the closure, or the listener it calls, throws.
pub fn call(closure: &Closure, event: &ControllerArgumentsEvent) -> Result<(), Throwable> {
    let object = Value::new_object(EventObject {
        event: event.clone(),
        failure: Mutex::new(None),
    });
    closure
        .invoke(std::slice::from_ref(&object))
        .map(|_| ())
        .map_err(|error| {
            object
                .as_object()
                .and_then(|object| object.downcast_ref::<EventObject>())
                .and_then(|event| {
                    event
                        .failure
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .take()
                })
                .unwrap_or_else(|| std::sync::Arc::new(error))
        })
}

/// The method `$method($event)` of a listener's object: `listen` with the
/// event that `arguments` holds.
///
/// # Errors
///
/// What `listen` throws; a `TypeError` for another argument.
pub fn listen(
    method: &str,
    arguments: &[Value],
    listen: impl FnOnce(&ControllerArgumentsEvent) -> Result<(), Throwable>,
) -> Result<Value, Thrown> {
    let given = arguments.first().unwrap_or(&Value::Null);
    let object = given
        .as_object()
        .and_then(|object| object.downcast_ref::<EventObject>())
        .ok_or_else(|| {
            Thrown::new(
                "TypeError",
                format!(
                    "{method}(): Argument #1 ($event) must be of type {}, {} given",
                    ControllerArgumentsEvent::CLASS,
                    given.debug_type()
                ),
                0,
            )
        })?;
    listen(&object.event)
        .map(|()| Value::Null)
        .map_err(|error| {
            let thrown = to_thrown(&*error);
            *object
                .failure
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(error);
            thrown
        })
}
