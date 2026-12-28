//! Console's `ErrorListener` as a container builds it: the listener
//! object an event dispatcher calls ([`ErrorListenerObject`]) and the
//! class's constructor (`new ErrorListener($logger)`), whose logger is
//! the container's `logger` service when it is a PSR-3 logger object.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_console::event::console_error_event::ConsoleErrorEvent;
use symfony_console::event::console_terminate_event::ConsoleTerminateEvent;
use symfony_console::event_listener::ErrorListener;
use symfony_console::event_listener::error_listener::CLASS;
use symfony_dependency_injection::class_metadata::MethodMetadata;
use symfony_dependency_injection::logger_object::{LOGGER_INTERFACE, logger_of};
use symfony_dependency_injection::{Error, ErrorKind, Result};
use symfony_event_dispatcher::dependency_injection::CallableObject;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};

/// The listener object of an `ErrorListener`.
#[derive(Debug, Clone, Default)]
pub struct ErrorListenerObject(pub ErrorListener);

fn type_error(method: &str, class: &str) -> symfony_event_dispatcher::Throwable {
    Box::new(Thrown::new(
        "TypeError",
        format!("{CLASS}::{method}(): Argument #1 ($event) must be of type {class}"),
        0,
    ))
}

impl Callable for ErrorListenerObject {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> std::result::Result<(), symfony_event_dispatcher::Throwable> {
        match method {
            "onConsoleError" => {
                let Some(event) = event.downcast_mut::<ConsoleErrorEvent>() else {
                    return Err(type_error(method, ConsoleErrorEvent::CLASS));
                };
                self.0.on_console_error(event);
                Ok(())
            }
            "onConsoleTerminate" => {
                let Some(event) = event.downcast_mut::<ConsoleTerminateEvent>() else {
                    return Err(type_error(method, ConsoleTerminateEvent::CLASS));
                };
                self.0.on_console_terminate(event);
                Ok(())
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for ErrorListenerObject {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        ErrorListener::get_subscribed_events()
            .into_iter()
            .map(|(event, method, priority)| (event, Subscription::Prioritized(method, priority)))
            .collect()
    }
}

/// `public static function getSubscribedEvents(): array` as method
/// metadata, for `RegisterListenersPass`: `[event => [method, priority]]`.
pub fn get_subscribed_events_method() -> MethodMetadata {
    let events = ErrorListener::get_subscribed_events()
        .into_iter()
        .map(|(event, method, priority)| {
            (
                Key::from(event),
                Value::Array(PhpArray::list([Value::from(method), Value::Int(priority)])),
            )
        })
        .collect::<PhpArray>();
    MethodMetadata::public("getSubscribedEvents")
        .with_static(true)
        .with_return_type("array")
        .with_returns(Value::Array(events))
}

/// `new ErrorListener($logger)`, from a container's arguments.
///
/// # Errors
///
/// A `TypeError` when the logger is not a PSR-3 logger or `null`.
pub fn construct(arguments: &php2rs_compatibility_tools::value::PhpArray) -> Result<Value> {
    let logger = arguments
        .get(&Key::Int(0))
        .or_else(|| arguments.get(&Key::from("logger")))
        .cloned()
        .unwrap_or(Value::Null);
    let logger = match &logger {
        Value::Null => None,
        value => match logger_of(value) {
            Some(logger) => Some(logger),
            None => {
                return Err(Error::new(
                    ErrorKind::Other("TypeError".to_owned()),
                    format!(
                        "{CLASS}::__construct(): Argument #1 ($logger) must be of type ?{LOGGER_INTERFACE}, {} given",
                        value.value_name()
                    ),
                ));
            }
        },
    };
    let listener = ErrorListenerObject(ErrorListener::new(logger));
    Ok(CallableObject::subscriber(Arc::new(listener)).into_value())
}
