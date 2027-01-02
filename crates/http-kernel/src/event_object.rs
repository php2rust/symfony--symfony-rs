//! The kernel events as PHP values, for a listener that is a PHP object
//! (a listener service of an application) or a closure of the container:
//! `$event->getRequest()`, `$event->setResponse($response)`. What the
//! listener changes, changes the event of the kernel.
//!
//! Not there: `setController()` and `evaluate()` of the controller events,
//! and the properties with the metadata of the controller.
//!
//! Upstream: none

use std::fmt;
use std::sync::{Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use symfony_dependency_injection::closure::Closure;
use symfony_event_dispatcher::dependency_injection::{CallWithValue, ListenWithEvent};
use symfony_event_dispatcher::{EventObject, Throwable as ListenerError};
use symfony_http_foundation::request_object::RequestObject;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response;
use symfony_http_foundation::response_object::ResponseObject;

use crate::controller::{Controller, ResponseHandle};
use crate::event::{
    ControllerArgumentsEvent, ControllerEvent, ExceptionEvent, FinishRequestEvent, KernelEvent,
    RequestEvent, ResponseEvent, TerminateEvent, ViewEvent,
};
use crate::exception::{Throwable, to_thrown};
use crate::http_kernel::KernelRef;
use crate::kernel::HttpKernelObject;
use crate::services::HTTP_KERNEL;
use crate::throwable_object::{throwable_of, throwable_value};

/// The methods that every event has.
const METHODS: [&str; 6] = [
    "getKernel",
    "getRequest",
    "getRequestType",
    "isMainRequest",
    "isPropagationStopped",
    "stopPropagation",
];

/// One of the events. The controller events are handles of PHP's object.
#[derive(Clone)]
enum State {
    Request(RequestEvent),
    Controller(ControllerEvent),
    Arguments(ControllerArgumentsEvent),
    View(Box<ViewEvent>),
    Response(ResponseEvent),
    Finish(FinishRequestEvent),
    Terminate(TerminateEvent),
    Exception(Box<ExceptionEvent>),
}

/// The same expression for each of the events.
macro_rules! each {
    ($state:expr, $event:ident => $call:expr) => {
        match $state {
            State::Request($event) => $call,
            State::Controller($event) => $call,
            State::Arguments($event) => $call,
            State::View($event) => $call,
            State::Response($event) => $call,
            State::Finish($event) => $call,
            State::Terminate($event) => $call,
            State::Exception($event) => $call,
        }
    };
}

impl State {
    fn of(event: &dyn EventObject) -> Option<Self> {
        if let Some(event) = event.downcast_ref::<RequestEvent>() {
            return Some(Self::Request(event.clone()));
        }
        if let Some(event) = event.downcast_ref::<ControllerEvent>() {
            return Some(Self::Controller(event.clone()));
        }
        if let Some(event) = event.downcast_ref::<ControllerArgumentsEvent>() {
            return Some(Self::Arguments(event.clone()));
        }
        if let Some(event) = event.downcast_ref::<ViewEvent>() {
            return Some(Self::View(Box::new(event.clone())));
        }
        if let Some(event) = event.downcast_ref::<ResponseEvent>() {
            return Some(Self::Response(event.clone()));
        }
        if let Some(event) = event.downcast_ref::<FinishRequestEvent>() {
            return Some(Self::Finish(event.clone()));
        }
        if let Some(event) = event.downcast_ref::<TerminateEvent>() {
            return Some(Self::Terminate(event.clone()));
        }
        let event = event.downcast_ref::<ExceptionEvent>()?;
        Some(Self::Exception(Box::new(event.clone())))
    }

    /// Puts the event, as the listener left it, in the place of `event`.
    fn store(self, event: &mut dyn EventObject) {
        fn put<T: EventObject>(event: &mut dyn EventObject, changed: T) {
            if let Some(event) = event.downcast_mut::<T>() {
                *event = changed;
            }
        }
        match self {
            Self::Request(changed) => put(event, changed),
            Self::Controller(changed) => put(event, changed),
            Self::Arguments(changed) => put(event, changed),
            Self::View(changed) => put(event, *changed),
            Self::Response(changed) => put(event, changed),
            Self::Finish(changed) => put(event, changed),
            Self::Terminate(changed) => put(event, changed),
            Self::Exception(changed) => put(event, *changed),
        }
    }

    /// The methods of the class itself.
    const fn methods(&self) -> &'static [&'static str] {
        match self {
            Self::Request(_) => &["getResponse", "setResponse", "hasResponse"],
            Self::Controller(_) => &["getController", "getAttributes"],
            Self::Arguments(_) => &[
                "getController",
                "getAttributes",
                "getArguments",
                "setArguments",
                "getNamedArguments",
            ],
            Self::View(_) => &[
                "getResponse",
                "setResponse",
                "hasResponse",
                "getControllerResult",
                "setControllerResult",
            ],
            Self::Response(_) => &["getResponse", "setResponse"],
            Self::Finish(_) => &[],
            Self::Terminate(_) => &["getResponse"],
            Self::Exception(_) => &[
                "getResponse",
                "setResponse",
                "hasResponse",
                "getThrowable",
                "setThrowable",
                "allowCustomResponseCode",
                "isAllowingCustomResponseCode",
                "isKernelTerminating",
            ],
        }
    }

    fn response(&self) -> Option<&ResponseHandle> {
        match self {
            Self::Request(event) => event.get_response(),
            Self::View(event) => event.get_response(),
            Self::Response(event) => Some(event.get_response()),
            Self::Terminate(event) => Some(event.get_response()),
            Self::Exception(event) => event.get_response(),
            Self::Controller(_) | Self::Arguments(_) | Self::Finish(_) => None,
        }
    }

    fn set_response(&mut self, response: ResponseHandle) {
        match self {
            Self::Request(event) => event.set_response(response),
            Self::View(event) => event.set_response(response),
            Self::Response(event) => event.set_response(response),
            Self::Exception(event) => event.set_response(response),
            _ => {}
        }
    }

    fn class(&self) -> &'static str {
        each!(self, event => event.class())
    }

    #[expect(
        clippy::redundant_clone,
        reason = "only the controller events give a handle that is not borrowed"
    )]
    fn request(&self) -> RequestHandle {
        each!(self, event => event.get_request().clone())
    }

    fn kernel(&self) -> KernelRef {
        each!(self, event => event.get_kernel().clone())
    }

    /// The methods that every event has.
    fn common(&mut self, name: &str) -> Option<Value> {
        Some(match name {
            "getKernel" => HttpKernelObject::new(HTTP_KERNEL, self.kernel()).into_value(),
            "getRequest" => RequestObject::value(self.request()),
            "getRequestType" => {
                each!(&*self, event => event.get_request_type()).map_or(Value::Null, Value::Int)
            }
            "isMainRequest" => each!(&*self, event => event.is_main_request()).into(),
            "isPropagationStopped" => each!(&*self, event => event.is_propagation_stopped()).into(),
            "stopPropagation" => {
                each!(self, event => event.stop_propagation());
                Value::Null
            }
            _ => return None,
        })
    }

    /// The methods of the exception event alone.
    fn exception(event: &mut ExceptionEvent, name: &str, first: &Value) -> Result<Value, Thrown> {
        match name {
            "getThrowable" => return Ok(throwable_value(event.get_throwable())),
            "setThrowable" => event.set_throwable(throwable_of(first).ok_or_else(|| {
                wrong_type(event.class(), name, ("exception", "Throwable"), first)
            })?),
            "allowCustomResponseCode" => event.allow_custom_response_code(),
            "isAllowingCustomResponseCode" => {
                return Ok(event.is_allowing_custom_response_code().into());
            }
            _ => return Ok(event.is_kernel_terminating().into()),
        }
        Ok(Value::Null)
    }

    /// The methods of the controller events alone.
    fn controller(&self, name: &str, arguments: &[Value]) -> Value {
        let first = arguments.first().unwrap_or(&Value::Null);
        let class = || {
            let class = first.to_php_string().filter(|_| !first.is_null());
            class.map(|class| class.to_string_lossy().into_owned())
        };
        let callable = |controller: &Controller| controller.callable().cloned().unwrap_or_default();
        match (self, name) {
            (Self::Controller(event), "getController") => callable(&event.get_controller()),
            (Self::Controller(event), _) => event.get_attributes(class().as_deref()).into(),
            (Self::Arguments(event), "getController") => callable(&event.get_controller()),
            (Self::Arguments(event), "getAttributes") => {
                event.get_attributes(class().as_deref()).into()
            }
            (Self::Arguments(event), "getArguments") => {
                PhpArray::list(event.get_arguments()).into()
            }
            (Self::Arguments(event), "getNamedArguments") => event.get_named_arguments().into(),
            (Self::Arguments(event), _) => {
                let given = first.as_array().into_iter().flat_map(PhpArray::values);
                event.set_arguments(given.cloned().collect());
                Value::Null
            }
            _ => Value::Null,
        }
    }

    fn call(&mut self, name: &str, arguments: &[Value]) -> Result<Value, Thrown> {
        let first = arguments.first().unwrap_or(&Value::Null);
        if let Some(value) = self.common(name) {
            return Ok(value);
        }
        Ok(match (self, name) {
            (state, "getResponse") => state
                .response()
                .map_or(Value::Null, |found| ResponseObject::value(found.clone())),
            (state, "hasResponse") => state.response().is_some().into(),
            (state, "setResponse") => {
                let Some(given) = ResponseObject::handle(first) else {
                    let expected = ("response", response::CLASS);
                    return Err(wrong_type(state.class(), name, expected, first));
                };
                state.set_response(given);
                Value::Null
            }
            (Self::View(event), "getControllerResult") => event.get_controller_result().clone(),
            (Self::View(event), _) => {
                event.set_controller_result(first.clone());
                Value::Null
            }
            (Self::Exception(event), name) => Self::exception(event, name, first)?,
            (state, name) => state.controller(name, arguments),
        })
    }
}

/// PHP's error for an argument of another type.
fn wrong_type(
    class: &str,
    method: &str,
    (parameter, expected): (&str, &str),
    given: &Value,
) -> Thrown {
    let class = match class {
        // the method is of the parent class
        ExceptionEvent::CLASS | ViewEvent::CLASS if method == "setResponse" => RequestEvent::CLASS,
        class => class,
    };
    Thrown::new(
        "TypeError",
        format!(
            "{class}::{method}(): Argument #1 (${parameter}) must be of type {expected}, {} given",
            given.debug_type()
        ),
        0,
    )
}

/// A kernel event as a PHP value.
struct KernelEventObject {
    class: &'static str,
    state: Mutex<State>,
    /// What a listener of the port threw ([`listen`]): a [`Thrown`] alone
    /// cannot carry the status of an `HttpException`.
    failure: Mutex<Option<Throwable>>,
}

impl KernelEventObject {
    fn new(event: &dyn EventObject) -> Option<Self> {
        Some(Self {
            class: event.class(),
            state: Mutex::new(State::of(event)?),
            failure: Mutex::new(None),
        })
    }

    fn of(value: &Value) -> Option<&Self> {
        value.as_object()?.downcast_ref()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn failure(&self) -> MutexGuard<'_, Option<Throwable>> {
        self.failure.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn names(&self) -> impl Iterator<Item = &'static str> {
        let own = self.state().methods();
        METHODS.into_iter().chain(own.iter().copied())
    }
}

impl fmt::Debug for KernelEventObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("KernelEventObject")
            .field(&self.class)
            .finish()
    }
}

impl PhpObject for KernelEventObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        self.names().map(str::to_owned).collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let name = self.names().find(|own| own.eq_ignore_ascii_case(name))?;
        Some(self.state().call(name, arguments))
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        let extends_request = [ExceptionEvent::CLASS, ViewEvent::CLASS].contains(&self.class);
        extends_request && class.eq_ignore_ascii_case(RequestEvent::CLASS)
            || [
                self.class,
                KernelEvent::CLASS,
                symfony_event_dispatcher::Event::CLASS,
                "Psr\\EventDispatcher\\StoppableEventInterface",
            ]
            .iter()
            .any(|known| class.eq_ignore_ascii_case(known))
    }
}

/// Calls the listener with the value of a kernel event, and puts what it
/// changed into the event; `None` for another event.
pub fn with_value(
    event: &mut dyn EventObject,
    call: &mut CallWithValue<'_>,
) -> Option<Result<(), ListenerError>> {
    let value = Value::new_object(KernelEventObject::new(event)?);
    let result = call(&value);
    let changed = KernelEventObject::of(&value)?.state().clone();
    changed.store(event);
    Some(result)
}

/// Calls a listener of the port with the kernel event that `value` holds,
/// and puts what it changed into the value; `None` for another value.
pub fn with_event(value: &Value, listen: &mut ListenWithEvent<'_>) -> Option<Result<(), Thrown>> {
    let object = KernelEventObject::of(value)?;
    // The lock is free during the call: the listener can use the object.
    let mut state = object.state().clone();
    let result = match &mut state {
        State::Request(event) => listen(event),
        State::Controller(event) => listen(event),
        State::Arguments(event) => listen(event),
        State::View(event) => listen(&mut **event),
        State::Response(event) => listen(event),
        State::Finish(event) => listen(event),
        State::Terminate(event) => listen(event),
        State::Exception(event) => listen(&mut **event),
    };
    *object.state() = state;
    Some(result.map_err(|error| {
        let error = Throwable::from(error);
        let thrown = to_thrown(&*error);
        *object.failure() = Some(error);
        thrown
    }))
}

/// `$closure($event)`, for a closure of the container
/// (`closure([service('argument_resolver.request_payload'),
/// 'onKernelControllerArguments'])`).
///
/// # Errors
///
/// What the closure, or the listener it calls, throws.
pub fn call(closure: &Closure, event: &ControllerArgumentsEvent) -> Result<(), Throwable> {
    let Some(object) = KernelEventObject::new(event) else {
        return Ok(());
    };
    let value = Value::new_object(object);
    closure
        .invoke(std::slice::from_ref(&value))
        .map(|_| ())
        .map_err(|error| {
            let failure = KernelEventObject::of(&value).and_then(|event| event.failure().take());
            failure.unwrap_or_else(|| std::sync::Arc::new(error))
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
    let object = KernelEventObject::of(given);
    let event = object.map(|object| (object, object.state().clone()));
    let Some((object, State::Arguments(event))) = event else {
        return Err(Thrown::new(
            "TypeError",
            format!(
                "{method}(): Argument #1 ($event) must be of type {}, {} given",
                ControllerArgumentsEvent::CLASS,
                given.debug_type()
            ),
            0,
        ));
    };
    listen(&event).map(|()| Value::Null).map_err(|error| {
        let thrown = to_thrown(&*error);
        *object.failure() = Some(error);
        thrown
    })
}
