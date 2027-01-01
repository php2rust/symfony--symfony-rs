//! Events and listeners that are PHP values: an event that an application
//! makes as a PHP object ([`ValueEvent`]), and a listener service that is a
//! PHP object with methods ([`listener`]).
//!
//! A listener of this kind gets the event as a PHP value. For an event that
//! is a Rust object, the crate of the event registers an
//! [`EventConverter`], which makes the value and takes over what the
//! listener changed. PHP's third argument of a listener, the dispatcher, is
//! not given.
//!
//! Upstream: none

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::value::{Object as PhpHandle, Thrown};
use symfony_dependency_injection::exception::to_thrown;
use symfony_dependency_injection::service_object;

use super::event_dispatcher_object::intern;
use crate::interface::EventDispatcherInterface;
use crate::listener::{Callable, Object};
use crate::{EventObject, Throwable};

const STOPPABLE_EVENT_INTERFACE: &str = "Psr\\EventDispatcher\\StoppableEventInterface";

/// An event that is a PHP object.
#[derive(Debug, Clone)]
pub struct ValueEvent {
    object: PhpHandle,
    class: &'static str,
}

impl ValueEvent {
    /// The event `object`.
    pub fn new(object: PhpHandle) -> Self {
        let class = intern(object.class());
        Self { object, class }
    }

    /// The object as a PHP value.
    pub fn value(&self) -> Value {
        Value::Object(Arc::clone(&self.object))
    }
}

impl EventObject for ValueEvent {
    fn class(&self) -> &'static str {
        self.class
    }

    /// `$event instanceof StoppableEventInterface &&
    /// $event->isPropagationStopped()`.
    fn is_propagation_stopped(&self) -> bool {
        self.object.instance_of(STOPPABLE_EVENT_INTERFACE)
            && self
                .object
                .call_method("isPropagationStopped", &[])
                .is_some_and(|stopped| stopped.is_ok_and(|stopped| stopped.is_truthy()))
    }
}

/// What calls the listener with the value of an event.
pub type CallWithValue<'a> = dyn FnMut(&Value) -> Result<(), Throwable> + 'a;

/// Calls the listener with the value of a Rust event and puts the changes of
/// the value into the event; `None` for an event of another class.
pub type EventConverter =
    fn(&mut dyn EventObject, &mut CallWithValue<'_>) -> Option<Result<(), Throwable>>;

static EVENT_CONVERTERS: Mutex<Vec<EventConverter>> = Mutex::new(Vec::new());

/// Registers `converter`, which gives a listener that is a PHP object the
/// value of a Rust event; a converter registered again is kept once.
pub fn register_event_converter(converter: EventConverter) {
    let mut converters = EVENT_CONVERTERS
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if !converters
        .iter()
        .any(|known| std::ptr::fn_addr_eq(*known, converter))
    {
        converters.push(converter);
    }
}

/// The listener object of the service `object`, whose methods get the event
/// as a PHP value and the name of the event.
pub(super) fn listener(object: &PhpHandle) -> Object {
    Arc::new(ValueListener {
        class: intern(object.class()),
        object: Arc::clone(object),
    })
}

struct ValueListener {
    object: PhpHandle,
    class: &'static str,
}

impl ValueListener {
    fn call_with(&self, method: &str, event: &Value, event_name: &str) -> Result<(), Throwable> {
        let arguments = [event.clone(), Value::from(event_name)];
        let object = Value::Object(Arc::clone(&self.object));
        service_object::call_method(&object, method, &arguments)
            .map(drop)
            .map_err(|error| Box::new(to_thrown(error)) as Throwable)
    }
}

impl Callable for ValueListener {
    fn class(&self) -> &'static str {
        self.class
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        if let Some(event) = event.downcast_ref::<ValueEvent>() {
            return self.call_with(method, &event.value(), event_name);
        }
        let converters = EVENT_CONVERTERS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        for converter in converters {
            let mut call = |value: &Value| self.call_with(method, value, event_name);
            if let Some(called) = converter(event, &mut call) {
                return called;
            }
        }
        Err(Box::new(Thrown::new(
            "Error",
            format!(
                "{}::{method}() cannot listen to the event \"{event_name}\": the class {} has no PHP value",
                self.class,
                event.class()
            ),
            0,
        )))
    }
}
