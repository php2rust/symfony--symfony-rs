//! The form events as PHP objects, and the listeners and subscribers of an
//! application that get them.
//!
//! Upstream: none

use std::sync::{Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Thrown, Value};
use symfony_event_dispatcher::{Listener, Throwable};

use super::{Arguments, Called, call_own, is_one_of};
use crate::callable::Callable;
use crate::exception::Error;
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_config_interface::FormConfigBuilderInterface;
use crate::form_event::{FormEvent, Kind};
use crate::form_interface::{FormRef, form_object};

const SUBSCRIBER: &str = "Symfony\\Component\\EventDispatcher\\EventSubscriberInterface";
/// What each form event is an instance of.
const PARENTS: [&str; 3] = [
    "Symfony\\Component\\Form\\FormEvent",
    "Symfony\\Contracts\\EventDispatcher\\Event",
    "Psr\\EventDispatcher\\StoppableEventInterface",
];

/// What a listener can change of an event.
#[derive(Debug)]
struct State {
    data: Value,
    is_stopped: bool,
}

/// A form event as a PHP object.
struct EventObject {
    kind: Kind,
    form: FormRef,
    state: Mutex<State>,
}

impl std::fmt::Debug for EventObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FormEvent")
            .field("kind", &self.kind)
            .field("form", &self.form.get_name())
            .finish_non_exhaustive()
    }
}

impl EventObject {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `setData($data)`, which some of the events refuse.
    fn set_data(&self, data: Value) -> Result<Value, Thrown> {
        let mut event = FormEvent::new(self.kind, FormRef::clone(&self.form), Value::Null);
        event
            .set_data(data.clone())
            .map_err(|error| error.to_thrown())?;
        self.state().data = data;
        Ok(Value::Null)
    }
}

impl PhpObject for EventObject {
    fn class(&self) -> &str {
        self.kind.class()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(class, &PARENTS)
    }

    fn methods(&self) -> Vec<String> {
        [
            "getForm",
            "getData",
            "setData",
            "stopPropagation",
            "isPropagationStopped",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Called {
        Some(match name.to_ascii_lowercase().as_str() {
            "getform" => Ok(form_object(&self.form)),
            "getdata" => Ok(self.state().data.clone()),
            "setdata" => self.set_data(Arguments(arguments).get(0)),
            "stoppropagation" => {
                self.state().is_stopped = true;
                Ok(Value::Null)
            }
            "ispropagationstopped" => Ok(self.state().is_stopped.into()),
            _ => return None,
        })
    }
}

/// The listener `$callable`, which gets the event and its name as PHP
/// values. PHP's third argument, the dispatcher, is not given.
pub(crate) fn listener(callable: Callable) -> Listener {
    Listener::closure(move |event, name, _| {
        let Some(event) = event.downcast_mut::<FormEvent>() else {
            return Ok(());
        };
        let object = std::sync::Arc::new(EventObject {
            kind: event.kind(),
            form: FormRef::clone(event.get_form()),
            state: Mutex::new(State {
                data: event.get_data().clone(),
                is_stopped: false,
            }),
        });
        let value = Value::Object(Object::clone(&(object.clone() as Object)));
        let called = callable.call(&[value, Value::from(name)]);
        let state = object.state();
        // The events that refuse other data did not get any.
        let _ = event.set_data(state.data.clone());
        if state.is_stopped {
            event.stop_propagation();
        }
        drop(state);
        called
            .map(drop)
            .map_err(|error| Box::new(error) as Throwable)
    })
}

/// `addEventSubscriber($subscriber)` of an object of an application's own
/// class; `false` for a value that is no subscriber.
pub(crate) fn subscribe(
    builder: &dyn FormBuilderInterface,
    subscriber: &Value,
) -> Result<bool, Error> {
    let Some(object) = subscriber
        .as_object()
        .filter(|object| object.instance_of(SUBSCRIBER))
    else {
        return Ok(false);
    };
    let events = call_own(object, "getSubscribedEvents", &[])?.unwrap_or_default();
    for (event, parameters) in events.as_array().into_iter().flatten() {
        let event = String::from_utf8_lossy(&event.bytes()).into_owned();
        for (method, priority) in subscribed(parameters) {
            let callable = PhpArray::list([subscriber.clone(), method]);
            let callable = Callable::from_value(&callable.into()).ok_or_else(|| {
                let message = format!("{}: the method of \"{event}\" is missing", object.class());
                Error::from(Thrown::new("Error", message, 0))
            })?;
            FormConfigBuilderInterface::add_event_listener(
                builder,
                &event,
                listener(callable),
                priority,
            )?;
        }
    }
    Ok(true)
}

/// The methods and priorities of one event: `'method'`, `['method', 5]` or
/// `[['method', 5], ['other']]`.
fn subscribed(parameters: &Value) -> Vec<(Value, i64)> {
    let Value::Array(array) = parameters else {
        return vec![(parameters.clone(), 0)];
    };
    let one = |pair: &PhpArray| {
        let pair: Vec<Value> = pair.values().cloned().collect();
        let arguments = Arguments(&pair);
        (arguments.get(0), arguments.integer(1).unwrap_or_default())
    };
    match array.get(&Key::Int(0)) {
        Some(Value::String(_)) => vec![one(array)],
        _ => array
            .values()
            .filter_map(Value::as_array)
            .map(one)
            .collect(),
    }
}
