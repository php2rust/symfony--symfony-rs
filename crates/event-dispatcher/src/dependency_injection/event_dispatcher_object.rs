//! An event dispatcher as a PHP value: what a container holds for the
//! `event_dispatcher` service, and [`dispatcher_of`], which gives the
//! dispatcher back (`$container->get('event_dispatcher')` passed to code
//! that takes an `EventDispatcherInterface`).
//!
//! A container builds the dispatcher with `new EventDispatcher()` and
//! the `addListener()` and `addSubscriber()` calls that
//! `RegisterListenersPass` writes: the object takes them
//! ([`PhpObject::call_method`]). A listener is
//! `[$serviceClosure, 'method']` (lazy: the closure gives the service
//! the first time the event is dispatched) or `[$service, 'method']`;
//! the service is a [`CallableObject`]. A service that is not one, or a
//! closure that throws, gives its error when the listener is called, as
//! PHP's call of a missing method does.
//!
//! The listener's method name is a `&'static str` in [`Listener`]: the
//! names a container gives are interned once (a container has a fixed
//! set of them).
//!
//! Upstream: none

use std::collections::BTreeSet;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::deep_clone::{DeepCloner, NotInstantiable};
use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::exception::to_thrown;
use symfony_dependency_injection::service_object;
use symfony_event_dispatcher_contracts::EventDispatcherInterface as ContractsEventDispatcherInterface;

use super::value_events::{self, ValueEvent};
use super::{
    CONTRACTS_EVENT_DISPATCHER_INTERFACE, EVENT_DISPATCHER, EVENT_DISPATCHER_INTERFACE,
    LISTENER_INTROSPECTION_INTERFACE, PSR_EVENT_DISPATCHER_INTERFACE,
};
use crate::interface::{EventDispatcherInterface, EventSubscriber};
use crate::listener::{Callable, Listener, Object};
use crate::{
    CompiledEventDispatcher, EventDispatcher, EventObject, ListenerMap, ServiceListeners, Throwable,
};

/// `EventSubscriberInterface::class`.
const EVENT_SUBSCRIBER_INTERFACE: &str =
    "Symfony\\Component\\EventDispatcher\\EventSubscriberInterface";

/// A dispatcher as a PHP object: an instance of `class` and of the
/// dispatcher interfaces.
#[derive(Clone)]
pub struct EventDispatcherObject {
    class: String,
    dispatcher: Arc<dyn ContractsEventDispatcherInterface>,
    /// The dispatcher's `addListener()` and `addSubscriber()`, when it
    /// has them.
    full: Option<Arc<dyn EventDispatcherInterface>>,
    /// The parent classes of `class`, for `instanceof`.
    parents: &'static [&'static str],
    /// The object's `reset()`, when it has one (a services resetter
    /// calls it).
    reset: Option<Arc<dyn Fn() + Send + Sync>>,
    /// The object's `shutdown()`, when it has one (a services resetter
    /// calls it when the container shuts down).
    shutdown: Option<Arc<dyn Fn() + Send + Sync>>,
    /// The Rust dispatcher the object was made from, for the classes that
    /// take its own type ([`Self::with_source`]).
    source: Option<Arc<dyn std::any::Any + Send + Sync>>,
}

impl EventDispatcherObject {
    /// `new EventDispatcher()`.
    pub fn event_dispatcher() -> Self {
        Self::full(EVENT_DISPATCHER, Arc::new(EventDispatcher::new()))
    }

    /// `new CompiledEventDispatcher($listeners, $locator)`.
    pub fn compiled(listeners: &Value, locator: Value) -> Self {
        let map = ListenerMap::from_services(service_listeners(listeners), move |id| {
            listener_service(service_object::call_method(
                &locator,
                "get",
                &[Value::from(id)],
            ))
        });
        let dispatcher = Arc::new(CompiledEventDispatcher::new(map));
        let released = Arc::clone(&dispatcher);
        Self {
            shutdown: Some(Arc::new(move || released.shutdown())),
            ..Self::full(CompiledEventDispatcher::CLASS, dispatcher)
        }
    }

    /// `dispatcher` as an `EventDispatcher` object that only dispatches.
    pub fn new(dispatcher: Arc<dyn ContractsEventDispatcherInterface>) -> Self {
        Self::with_class(EVENT_DISPATCHER, dispatcher)
    }

    /// `dispatcher` as an object of `class`, which implements
    /// `EventDispatcherInterface` (a mock's class, for example) and only
    /// dispatches.
    pub fn with_class(class: &str, dispatcher: Arc<dyn ContractsEventDispatcherInterface>) -> Self {
        Self {
            class: class.to_owned(),
            dispatcher,
            full: None,
            parents: &[],
            reset: None,
            shutdown: None,
            source: None,
        }
    }

    /// `dispatcher` as an object of `class`, with its `addListener()` and
    /// `addSubscriber()`.
    pub fn full(class: &str, dispatcher: Arc<dyn EventDispatcherInterface>) -> Self {
        Self {
            class: class.to_owned(),
            dispatcher: Arc::clone(&dispatcher) as Arc<dyn ContractsEventDispatcherInterface>,
            full: Some(dispatcher),
            parents: &[],
            reset: None,
            shutdown: None,
            source: None,
        }
    }

    /// The parent classes of the object's class.
    #[must_use]
    pub fn with_parents(mut self, parents: &'static [&'static str]) -> Self {
        self.parents = parents;
        self
    }

    /// The object's `reset()` method.
    #[must_use]
    pub fn with_reset(mut self, reset: impl Fn() + Send + Sync + 'static) -> Self {
        self.reset = Some(Arc::new(reset));
        self
    }

    /// The Rust dispatcher the object was made from ([`source_of`]).
    #[must_use]
    pub fn with_source(mut self, source: Arc<dyn std::any::Any + Send + Sync>) -> Self {
        self.source = Some(source);
        self
    }

    /// The object as a PHP value.
    pub fn into_value(self) -> Value {
        Value::new_object(self)
    }

    /// The dispatcher.
    pub fn dispatcher(&self) -> &Arc<dyn ContractsEventDispatcherInterface> {
        &self.dispatcher
    }

    /// `addListener($eventName, $listener, $priority = 0)`.
    fn add_listener(
        &self,
        dispatcher: &dyn EventDispatcherInterface,
        arguments: &[Value],
    ) -> Result<Value, Thrown> {
        let event_name = match arguments.first() {
            Some(Value::String(name)) => name.to_string_lossy().into_owned(),
            // the event name of a subscriber can be an integer key
            Some(Value::Int(name)) => name.to_string(),
            other => {
                return Err(self.type_error(
                    "addListener",
                    1,
                    "eventName",
                    "string",
                    other.unwrap_or(&Value::Null),
                ));
            }
        };
        let Some(listener) = arguments.get(1).and_then(listener_of) else {
            return Err(self.type_error(
                "addListener",
                2,
                "listener",
                "callable|array",
                arguments.get(1).unwrap_or(&Value::Null),
            ));
        };
        let priority = match arguments.get(2) {
            None => 0,
            Some(Value::Int(priority)) => *priority,
            Some(other) => {
                return Err(self.type_error("addListener", 3, "priority", "int", other));
            }
        };
        dispatcher
            .add_listener(&event_name, listener, priority)
            .map_err(|e| Thrown::new(e.class, e.to_string(), 0))?;
        Ok(Value::Null)
    }

    /// `addSubscriber($subscriber)`.
    fn add_subscriber(
        &self,
        dispatcher: &dyn EventDispatcherInterface,
        arguments: &[Value],
    ) -> Result<Value, Thrown> {
        let value = arguments.first().unwrap_or(&Value::Null);
        if let Some(object) = value.as_object()
            && object.instance_of(EVENT_SUBSCRIBER_INTERFACE)
            && let Some(events) = object.call_method("getSubscribedEvents", &[])
        {
            return self.subscribe(dispatcher, value, &events?);
        }
        let Some(subscriber) = subscriber_of(value) else {
            return Err(self.type_error(
                "addSubscriber",
                1,
                "subscriber",
                EVENT_SUBSCRIBER_INTERFACE,
                value,
            ));
        };
        dispatcher
            .add_subscriber(subscriber)
            .map_err(|e| Thrown::new(e.class, e.to_string(), 0))?;
        Ok(Value::Null)
    }

    /// Adds the listeners that `getSubscribedEvents()` of an application's
    /// object gives.
    fn subscribe(
        &self,
        dispatcher: &dyn EventDispatcherInterface,
        subscriber: &Value,
        events: &Value,
    ) -> Result<Value, Thrown> {
        let Some(events) = events.as_array() else {
            return Ok(Value::Null);
        };
        for (event_name, params) in events.iter() {
            let event_name = event_name.to_value();
            let add = |method: Value, priority: Value| {
                let listener = PhpArray::list([subscriber.clone(), method]);
                let arguments = [event_name.clone(), listener.into(), priority];
                self.add_listener(dispatcher, &arguments)
            };
            let Value::Array(params) = params else {
                add(params.clone(), Value::Int(0))?;
                continue;
            };
            let is_one = is_set(params, &"method".into())
                || matches!(params.get(&Key::Int(0)), Some(Value::String(_)));
            let given = Value::Array(params.clone());
            for listener in if is_one {
                vec![&given]
            } else {
                params.values().collect()
            } {
                let Value::Array(listener) = listener else {
                    continue;
                };
                let item = |name: &str, position: i64| {
                    [name.into(), Key::Int(position)]
                        .iter()
                        .find(|key| is_set(listener, key))
                        .and_then(|key| listener.get(key))
                        .cloned()
                };
                let priority = match item("priority", 1) {
                    Some(priority) => priority,
                    None => default_priority(subscriber, &event_name, listener)?,
                };
                add(item("method", 0).unwrap_or_default(), priority)?;
            }
        }
        Ok(Value::Null)
    }

    /// `dispatch($event, $eventName = null)` of an event that is a PHP
    /// object.
    fn dispatch(&self, arguments: &[Value]) -> Result<Value, Thrown> {
        let event = arguments.first().unwrap_or(&Value::Null);
        let Some(object) = event.as_object() else {
            return Err(self.type_error("dispatch", 1, "event", "object", event));
        };
        let name = match arguments.get(1) {
            None | Some(Value::Null) => None,
            Some(Value::String(name)) => Some(name.to_string_lossy().into_owned()),
            Some(other) => {
                return Err(self.type_error("dispatch", 2, "eventName", "?string", other));
            }
        };
        let mut dispatched = ValueEvent::new(Arc::clone(object));
        self.dispatcher
            .dispatch(&mut dispatched, name.as_deref())
            .map_err(thrown_of)?;
        Ok(event.clone())
    }

    /// `hasListeners($eventName = null)`.
    fn has_listeners(
        &self,
        dispatcher: &dyn EventDispatcherInterface,
        arguments: &[Value],
    ) -> Result<Value, Thrown> {
        match arguments.first() {
            None | Some(Value::Null) => Ok(dispatcher.has_listeners(None).into()),
            Some(Value::String(name)) => Ok(dispatcher
                .has_listeners(Some(&name.to_string_lossy()))
                .into()),
            Some(other) => Err(self.type_error("hasListeners", 1, "eventName", "?string", other)),
        }
    }

    fn type_error(
        &self,
        method: &str,
        position: usize,
        name: &str,
        expected: &str,
        given: &Value,
    ) -> Thrown {
        Thrown::new(
            "TypeError",
            format!(
                "{}::{method}(): Argument #{position} (${name}) must be of type {expected}, {} given",
                self.class,
                given.value_name()
            ),
            0,
        )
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
            LISTENER_INTROSPECTION_INTERFACE,
            PSR_EVENT_DISPATCHER_INTERFACE,
        ]
        .iter()
        .chain(self.parents)
        .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        let mut methods = vec!["dispatch".to_owned()];
        if self.full.is_some() {
            methods.extend(["addListener", "addSubscriber", "hasListeners"].map(str::to_owned));
        }
        if self.reset.is_some() {
            methods.push("reset".to_owned());
        }
        if self.shutdown.is_some() {
            methods.push("shutdown".to_owned());
        }
        methods
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("reset") {
            let reset = self.reset.as_deref()?;
            reset();
            return Some(Ok(Value::Null));
        }
        if name.eq_ignore_ascii_case("shutdown") {
            let shutdown = self.shutdown.as_deref()?;
            shutdown();
            return Some(Ok(Value::Null));
        }
        if name.eq_ignore_ascii_case("dispatch") {
            return Some(self.dispatch(arguments));
        }
        let full = self.full.as_deref()?;
        if name.eq_ignore_ascii_case("hasListeners") {
            return Some(self.has_listeners(full, arguments));
        }
        if name.eq_ignore_ascii_case("addListener") {
            Some(self.add_listener(full, arguments))
        } else if name.eq_ignore_ascii_case("addSubscriber") {
            Some(self.add_subscriber(full, arguments))
        } else {
            None
        }
    }
}

/// What a listener threw, as PHP throws it.
fn thrown_of(throwable: Throwable) -> Thrown {
    match throwable.downcast::<Thrown>() {
        Ok(thrown) => *thrown,
        Err(throwable) => match throwable.downcast::<symfony_dependency_injection::Error>() {
            Ok(error) => to_thrown(*error),
            Err(throwable) => Thrown::new("Error", throwable.to_string(), 0),
        },
    }
}

/// The Rust dispatcher a dispatcher object was made from
/// ([`EventDispatcherObject::with_source`]).
pub fn source_of(value: &Value) -> Option<Arc<dyn std::any::Any + Send + Sync>> {
    let object = value.as_object()?.downcast_ref::<EventDispatcherObject>()?;
    object.source.clone()
}

/// The dispatcher a PHP value holds, if it is one.
pub fn dispatcher_of(value: &Value) -> Option<Arc<dyn ContractsEventDispatcherInterface>> {
    let object = value.as_object()?.downcast_ref::<EventDispatcherObject>()?;
    Some(Arc::clone(&object.dispatcher))
}

/// The dispatcher a PHP value holds, if it is one that has
/// `addListener()` and the other introspection methods (PHP's
/// `instanceof Symfony\Component\EventDispatcher\EventDispatcherInterface`).
pub fn full_dispatcher_of(value: &Value) -> Option<Arc<dyn EventDispatcherInterface>> {
    let object = value.as_object()?.downcast_ref::<EventDispatcherObject>()?;
    object.full.clone()
}

/// A listener service as a PHP object: the Rust object whose methods the
/// dispatcher calls, and the subscriber when it is one.
#[derive(Clone)]
pub struct CallableObject {
    object: Object,
    subscriber: Option<Arc<dyn EventSubscriber>>,
    interfaces: &'static [&'static str],
    /// The object's other methods, by name, for callers that call them
    /// through `PhpObject` (a services resetter's `reset()`). The listener
    /// methods need no entry: a call with an event goes to `object`.
    methods: Option<(Vec<String>, Arc<Methods>)>,
    /// `clone $object`.
    clone: Option<Arc<dyn Fn() -> Value + Send + Sync>>,
}

/// The methods of a listener object other than its listener methods:
/// `None` for a method it does not have.
pub type Methods = dyn Fn(&str, &[Value]) -> Option<Result<Value, Thrown>> + Send + Sync;

impl CallableObject {
    /// A listener object.
    pub fn new(object: Object) -> Self {
        Self {
            object,
            subscriber: None,
            interfaces: &[],
            methods: None,
            clone: None,
        }
    }

    /// An event subscriber.
    pub fn subscriber(subscriber: Arc<dyn EventSubscriber>) -> Self {
        Self {
            object: Arc::clone(&subscriber) as Object,
            subscriber: Some(subscriber),
            interfaces: &[],
            methods: None,
            clone: None,
        }
    }

    /// The interfaces the class implements, beyond
    /// `EventSubscriberInterface`.
    #[must_use]
    pub fn with_interfaces(mut self, interfaces: &'static [&'static str]) -> Self {
        self.interfaces = interfaces;
        self
    }

    /// The object's other methods, `names`, which `call` calls.
    #[must_use]
    pub fn with_methods(
        mut self,
        names: &[&str],
        call: impl Fn(&str, &[Value]) -> Option<Result<Value, Thrown>> + Send + Sync + 'static,
    ) -> Self {
        self.methods = Some((
            names.iter().map(|&name| name.to_owned()).collect(),
            Arc::new(call),
        ));
        self
    }

    /// `clone $object`: the copy that `clone` makes. Without it, the
    /// object cannot be cloned.
    #[must_use]
    pub fn with_clone(mut self, clone: impl Fn() -> Value + Send + Sync + 'static) -> Self {
        self.clone = Some(Arc::new(clone));
        self
    }

    /// The object as a PHP value.
    pub fn into_value(self) -> Value {
        Value::new_object(self)
    }

    /// The Rust object.
    pub fn object(&self) -> &Object {
        &self.object
    }
}

impl fmt::Debug for CallableObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("CallableObject")
            .field(&self.object.class())
            .finish()
    }
}

impl PhpObject for CallableObject {
    fn deep_clone(
        &self,
        _: &mut DeepCloner,
    ) -> Result<php2rs_compatibility_tools::value::value::Object, NotInstantiable> {
        self.clone
            .as_ref()
            .and_then(|clone| clone().as_object().cloned())
            .ok_or_else(|| NotInstantiable::of_type(self.object.class()))
    }

    fn class(&self) -> &str {
        self.object.class()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        self.object.class().eq_ignore_ascii_case(class)
            || self
                .interfaces
                .iter()
                .any(|c| c.eq_ignore_ascii_case(class))
            || (self.subscriber.is_some() && EVENT_SUBSCRIBER_INTERFACE.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        self.methods
            .as_ref()
            .map_or_else(Vec::new, |(names, _)| names.clone())
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if let Some((names, call)) = &self.methods
            && names.iter().any(|n| n.eq_ignore_ascii_case(name))
        {
            return call(name, arguments);
        }
        value_events::call_listener(&self.object, name, arguments)
    }
}

/// The listener object a PHP value holds, if it is one.
pub fn callable_of(value: &Value) -> Option<Object> {
    let object = value.as_object()?.downcast_ref::<CallableObject>()?;
    Some(Arc::clone(&object.object))
}

/// The event subscriber a PHP value holds, if it is one.
pub fn subscriber_of(value: &Value) -> Option<Arc<dyn EventSubscriber>> {
    let object = value.as_object()?.downcast_ref::<CallableObject>()?;
    object.subscriber.clone()
}

/// `name` as a `&'static str`, allocated once per distinct name.
pub(super) fn intern(name: &str) -> &'static str {
    static NAMES: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
    let mut names = NAMES.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(interned) = names.get(name) {
        return interned;
    }
    let interned: &'static str = Box::leak(name.to_owned().into_boxed_str());
    names.insert(interned);
    interned
}

/// `isset($array[$key])`.
fn is_set(array: &PhpArray, key: &Key) -> bool {
    array.get(key).is_some_and(|value| !value.is_null())
}

/// `getDefaultPriority($subscriber, $eventName, $params)`.
fn default_priority(
    subscriber: &Value,
    event_name: &Value,
    params: &PhpArray,
) -> Result<Value, Thrown> {
    let has_order = ["before", "after"]
        .iter()
        .filter_map(|name| params.get(&Key::from(*name)))
        .any(|order| match order {
            Value::Null => false,
            Value::Array(order) => !order.is_empty(),
            _ => true,
        });
    if !has_order {
        return Ok(Value::Int(0));
    }
    let message = crate::event_dispatcher::order_without_priority(
        &subscriber.debug_type(),
        &event_name
            .to_php_string()
            .unwrap_or_default()
            .to_string_lossy(),
    );
    Err(Thrown::new("LogicException", message, 0))
}

/// The listener `addListener()` takes: an object that can be called, or
/// what a container gives: `[$closure, 'method']`, `[$closure]` or
/// `[$object, 'method']`.
fn listener_of(value: &Value) -> Option<Listener> {
    if let Value::Object(object) = value {
        let can_be_called = Closure::from_value(value).is_some()
            || object
                .methods()
                .iter()
                .any(|name| name.eq_ignore_ascii_case("__invoke"));
        return can_be_called.then(|| Listener::Method(object_of(value), "__invoke"));
    }
    let array = value.as_array()?;
    let target = array.get(&Key::Int(0))?.clone();
    let method = match array.get(&Key::Int(1)) {
        None => "__invoke",
        Some(Value::String(method)) => intern(&method.to_string_lossy()),
        Some(_) => return None,
    };
    if let Some(closure) = Closure::from_value(&target) {
        let closure = closure.clone();
        return Some(Listener::lazy(
            move || listener_service(closure.invoke(&[])),
            method,
        ));
    }
    target
        .as_object()
        .map(|_| Listener::Method(object_of(&target), method))
}

/// The listener object of a fetched service; one that throws the error of a
/// service that cannot be fetched.
fn listener_service(service: symfony_dependency_injection::Result<Value>) -> Object {
    match service {
        Ok(service) => object_of(&service),
        Err(e) => Arc::new(Failed(Thrown::new(e.class(), e.message(), e.code()))),
    }
}

/// `array<string, array<int, list<array{0: string, 1: string}>>>`, the map
/// `CompileListenersPass` writes; an entry of another form is left out.
fn service_listeners(listeners: &Value) -> ServiceListeners {
    let entries = |value: &Value| value.as_array().cloned().unwrap_or_default();
    let string = |value: Option<&Value>| {
        value
            .and_then(Value::to_php_string)
            .map(|s| s.to_string_lossy().into_owned())
    };
    entries(listeners)
        .iter()
        .map(|(event, by_priority)| {
            let by_priority = entries(by_priority)
                .iter()
                .filter_map(|(priority, services)| {
                    let Key::Int(priority) = priority else {
                        return None;
                    };
                    let services = entries(services)
                        .values()
                        .filter_map(|service| {
                            let service = service.as_array()?;
                            let id = string(service.get(&Key::Int(0)))?;
                            let method = string(service.get(&Key::Int(1)))?;
                            Some((id, intern(&method)))
                        })
                        .collect();
                    Some((*priority, services))
                })
                .collect();
            (
                string(Some(&Value::from(event.clone()))).unwrap_or_default(),
                by_priority,
            )
        })
        .collect()
}

/// What gives the listener object of a service that is not a
/// [`CallableObject`] (an application kernel, whose methods its own
/// crate knows), or `None` for another service.
pub type ListenerResolver = fn(&Value) -> Option<Object>;

static LISTENER_RESOLVERS: Mutex<Vec<ListenerResolver>> = Mutex::new(Vec::new());

/// Registers `resolver`, which the container's dispatcher asks for the
/// listener object of a service that is not a [`CallableObject`]; a
/// resolver registered again is kept once.
pub fn register_listener_resolver(resolver: ListenerResolver) {
    let mut resolvers = LISTENER_RESOLVERS
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if !resolvers.iter().any(|r| std::ptr::fn_addr_eq(*r, resolver)) {
        resolvers.push(resolver);
    }
}

fn resolved_listener(service: &Value) -> Option<Object> {
    let resolvers = LISTENER_RESOLVERS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    resolvers.iter().find_map(|resolve| resolve(service))
}

/// The object a listener calls: the service's, or one that gives PHP's
/// error for a service that has no such method.
fn object_of(service: &Value) -> Object {
    // a lazy service's proxy: its real instance, made now
    let service =
        &match symfony_dependency_injection::service_object::initialize_lazy_object(service) {
            Ok(real) => real,
            Err(e) => return Arc::new(Failed(Thrown::new(e.class(), e.message(), e.code()))),
        };
    callable_of(service)
        .or_else(|| resolved_listener(service))
        .or_else(|| service.as_object().map(value_events::listener))
        .unwrap_or_else(|| Arc::new(NotCallable(intern(&service.debug_type()))))
}

/// A service closure that threw: the listener throws it when called.
struct Failed(Thrown);

impl Callable for Failed {
    fn class(&self) -> &'static str {
        "Closure"
    }

    fn call(
        &self,
        _method: &str,
        _event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        Err(Box::new(self.0.clone()))
    }
}

/// A service with no Rust listener: each call is PHP's `Error` for an
/// undefined method.
struct NotCallable(&'static str);

impl Callable for NotCallable {
    fn class(&self) -> &'static str {
        self.0
    }

    fn call(
        &self,
        method: &str,
        _event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        Err(Box::new(Thrown::new(
            "Error",
            format!("Call to undefined method {}::{method}()", self.0),
            0,
        )))
    }
}
