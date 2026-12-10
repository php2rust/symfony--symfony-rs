//! An event dispatcher as a PHP value: what a container holds for the
//! `event_dispatcher` service, and [`dispatcher_of`], which gives the
//! dispatcher back (`$container->get('event_dispatcher')` passed to code
//! that takes an `EventDispatcherInterface`).
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php_value::value::PhpObject;
use php_value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;

use super::{
    CONTRACTS_EVENT_DISPATCHER_INTERFACE, EVENT_DISPATCHER, EVENT_DISPATCHER_INTERFACE,
    PSR_EVENT_DISPATCHER_INTERFACE,
};

/// A dispatcher as a PHP object: an instance of `class` and of the
/// dispatcher interfaces.
#[derive(Clone)]
pub struct EventDispatcherObject {
    class: String,
    dispatcher: Arc<dyn EventDispatcherInterface>,
}

impl EventDispatcherObject {
    /// `dispatcher` as an `EventDispatcher` object.
    pub fn new(dispatcher: Arc<dyn EventDispatcherInterface>) -> Self {
        Self::with_class(EVENT_DISPATCHER, dispatcher)
    }

    /// `dispatcher` as an object of `class`, which implements
    /// `EventDispatcherInterface` (a mock's class, for example).
    pub fn with_class(class: &str, dispatcher: Arc<dyn EventDispatcherInterface>) -> Self {
        Self {
            class: class.to_owned(),
            dispatcher,
        }
    }

    /// The object as a PHP value.
    pub fn into_value(self) -> Value {
        Value::new_object(self)
    }

    /// The dispatcher.
    pub fn dispatcher(&self) -> &Arc<dyn EventDispatcherInterface> {
        &self.dispatcher
    }
}

impl fmt::Debug for EventDispatcherObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("EventDispatcherObject")
            .field(&self.class)
            .finish()
    }
}

impl PhpObject for EventDispatcherObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            self.class.as_str(),
            EVENT_DISPATCHER_INTERFACE,
            CONTRACTS_EVENT_DISPATCHER_INTERFACE,
            PSR_EVENT_DISPATCHER_INTERFACE,
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class))
    }
}

/// The dispatcher a PHP value holds, if it is one.
pub fn dispatcher_of(value: &Value) -> Option<Arc<dyn EventDispatcherInterface>> {
    let object = value.as_object()?.downcast_ref::<EventDispatcherObject>()?;
    Some(Arc::clone(&object.dispatcher))
}
