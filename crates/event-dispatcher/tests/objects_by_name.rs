//! An application's PHP objects as events and listeners, and the dispatcher
//! called by name, checked against `tests/data/objects_by_name.json`,
//! recorded by `oracle/recorders/objects_by_name.php`
//! (`scripts/record.sh objects-by-name`). Each case here makes the same calls
//! as the recorder's case of the same name.
//!
//! Upstream: none

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::vectors::{Outcome, outcome};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_event_dispatcher::dependency_injection::{
    CallWithValue, EventDispatcherObject, register_event_converter,
};
use php2rs_rustfony_event_dispatcher::{Event, EventObject, Throwable};
use rstest::rstest;

type Case = Result<Value, Thrown>;

const SUBSCRIBER: &str = "Symfony\\Component\\EventDispatcher\\EventSubscriberInterface";
const STOPPABLE: &str = "Psr\\EventDispatcher\\StoppableEventInterface";

/// `OrderPlaced` and `StoppableOrderPlaced` of the recorder.
#[derive(Debug)]
struct Order {
    class: &'static str,
    log: Mutex<PhpArray>,
    stopped: AtomicBool,
}

impl Order {
    fn new(class: &'static str) -> Arc<Self> {
        Arc::new(Self {
            class,
            log: Mutex::default(),
            stopped: AtomicBool::new(false),
        })
    }

    fn log(&self) -> Value {
        self.log.lock().unwrap().clone().into()
    }
}

impl PhpObject for Order {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == self.class || (class == STOPPABLE && self.class == "StoppableOrderPlaced")
    }

    fn methods(&self) -> Vec<String> {
        vec!["isPropagationStopped".to_owned()]
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Case> {
        (name == "isPropagationStopped").then(|| Ok(self.stopped.load(Ordering::Relaxed).into()))
    }
}

/// `Listener` of the recorder.
#[derive(Debug)]
struct Listener;

impl PhpObject for Listener {
    fn class(&self) -> &'static str {
        "Listener"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        ["first", "second", "stop", "fail"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Case> {
        if name == "fail" {
            return Some(Err(Thrown::new(
                "DomainException",
                "The order is refused.",
                7,
            )));
        }
        let event = arguments[0].as_object()?;
        if let Some(event) = event.downcast_ref::<Order>() {
            if name == "stop" {
                event.stopped.store(true, Ordering::Relaxed);
            } else {
                let entry = php_array![0 => name, 1 => arguments[1].clone()];
                event.log.lock().unwrap().push(entry.into()).unwrap();
            }
            return Some(Ok(Value::Null));
        }
        event.call_method("stopPropagation", &[])
    }
}

/// `Subscriber` of the recorder.
#[derive(Debug)]
struct Subscriber(PhpArray);

impl PhpObject for Subscriber {
    fn class(&self) -> &'static str {
        "Subscriber"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == "Subscriber" || class == SUBSCRIBER
    }

    fn methods(&self) -> Vec<String> {
        ["getSubscribedEvents", "first", "second", "__invoke"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Case> {
        if name == "getSubscribedEvents" {
            return Some(Ok(self.0.clone().into()));
        }
        let event = arguments[0].as_object()?.downcast_ref::<Order>()?;
        let entry = php_array![0 => name, 1 => arguments[1].clone()];
        event.log.lock().unwrap().push(entry.into()).unwrap();
        Some(Ok(Value::Null))
    }
}

fn add(dispatcher: &Value, event: &str, method: &str, priority: i64) {
    let listener = php_array![0 => Value::new_object(Listener), 1 => method];
    let arguments = [event.into(), listener.into(), priority.into()];
    call(dispatcher, "addListener", &arguments).unwrap();
}

fn dispatcher(listeners: &[(&str, i64)]) -> Value {
    let dispatcher = EventDispatcherObject::event_dispatcher().into_value();
    for (method, priority) in listeners {
        add(&dispatcher, "order.placed", method, *priority);
    }
    dispatcher
}

fn call(object: &Value, method: &str, arguments: &[Value]) -> Case {
    let object = object.as_object().unwrap();
    object.call_method(method, arguments).unwrap()
}

fn listeners_by_priority() -> Case {
    let order = Order::new("OrderPlaced");
    let event = Value::Object(Arc::clone(&order) as _);
    let returned = call(
        &dispatcher(&[("second", 0), ("first", 5)]),
        "dispatch",
        &[event.clone(), "order.placed".into()],
    )?;
    Ok(php_array![0 => order.log(), 1 => returned.identical(&event)].into())
}

fn the_class_is_the_name() -> Case {
    let order = Order::new("OrderPlaced");
    let dispatcher = dispatcher(&[]);
    add(&dispatcher, "OrderPlaced", "first", 0);
    call(
        &dispatcher,
        "dispatch",
        &[Value::Object(Arc::clone(&order) as _)],
    )?;
    Ok(order.log())
}

fn log_of(class: &'static str, listeners: &[(&str, i64)]) -> Case {
    let order = Order::new(class);
    let event = Value::Object(Arc::clone(&order) as _);
    call(
        &dispatcher(listeners),
        "dispatch",
        &[event, "order.placed".into()],
    )?;
    Ok(order.log())
}

fn has_listeners() -> Case {
    let dispatcher = dispatcher(&[("first", 0)]);
    let empty = EventDispatcherObject::event_dispatcher().into_value();
    Ok(PhpArray::list([
        call(&dispatcher, "hasListeners", &[])?,
        call(&dispatcher, "hasListeners", &["order.placed".into()])?,
        call(&dispatcher, "hasListeners", &["other".into()])?,
        call(&empty, "hasListeners", &[])?,
    ])
    .into())
}

fn an_object_as_a_listener() -> Case {
    let order = Order::new("OrderPlaced");
    let dispatcher = dispatcher(&[]);
    let listener = Value::new_object(Subscriber(PhpArray::new()));
    call(
        &dispatcher,
        "addListener",
        &["order.placed".into(), listener],
    )?;
    let event = Value::Object(Arc::clone(&order) as _);
    call(&dispatcher, "dispatch", &[event, "order.placed".into()])?;
    Ok(order.log())
}

fn subscribed(events: PhpArray) -> Case {
    let order = Order::new("OrderPlaced");
    let dispatcher = dispatcher(&[("first", 1)]);
    let subscriber = Value::new_object(Subscriber(events));
    call(&dispatcher, "addSubscriber", &[subscriber])?;
    for name in ["order.placed", "order.sent"] {
        let event = Value::Object(Arc::clone(&order) as _);
        call(&dispatcher, "dispatch", &[event, name.into()])?;
    }
    Ok(order.log())
}

fn recorded(name: &str) -> Outcome {
    let cases: serde_json::Value =
        serde_json::from_str(include_str!("data/objects_by_name.json")).unwrap();
    let mut cases = cases.as_array().unwrap().iter();
    let case = cases.find(|case| case["name"] == name).unwrap();
    match outcome(&case["outcome"]).unwrap() {
        // where PHP called the method from
        Outcome::Throws { class, message } => Outcome::Throws {
            class,
            message: message.split(", called in").next().unwrap().to_owned(),
        },
        value @ Outcome::Value(_) => value,
    }
}

#[rstest]
#[case::listeners_by_priority("listeners_by_priority", listeners_by_priority())]
#[case::the_class_is_the_name("the_class_is_the_name", the_class_is_the_name())]
#[case::a_stopped_event(
    "a_stopped_event",
    log_of("StoppableOrderPlaced", &[("first", 9), ("stop", 5), ("second", 0)])
)]
#[case::an_event_that_cannot_stop(
    "an_event_that_cannot_stop",
    log_of("OrderPlaced", &[("stop", 5), ("second", 0)])
)]
#[case::has_listeners("has_listeners", has_listeners())]
#[case::a_listener_that_throws("a_listener_that_throws", log_of("OrderPlaced", &[("fail", 0)]))]
#[case::an_object_as_a_listener("an_object_as_a_listener", an_object_as_a_listener())]
#[case::a_subscriber_with_names(
    "a_subscriber_with_names",
    subscribed(php_array!["order.placed" => "second", "order.sent" => "first"])
)]
#[case::a_subscriber_with_priorities(
    "a_subscriber_with_priorities",
    subscribed(php_array![
        "order.placed" => php_array![0 => "second", 1 => 5],
        "order.sent" => php_array![0 => "first"],
    ])
)]
#[case::a_subscriber_with_lists(
    "a_subscriber_with_lists",
    subscribed(php_array!["order.placed" => php_array![
        0 => php_array![0 => "first", 1 => -5],
        1 => php_array![0 => "second", 1 => 5],
        2 => php_array![0 => "second"],
    ]])
)]
#[case::a_subscriber_with_keys(
    "a_subscriber_with_keys",
    subscribed(php_array![
        "order.placed" => php_array!["method" => "second", "priority" => 5],
        "order.sent" => php_array![
            0 => php_array!["method" => "second", "before" => PhpArray::new()],
            1 => php_array!["method" => "first", "priority" => 1],
        ],
    ])
)]
#[case::a_subscriber_with_an_order(
    "a_subscriber_with_an_order",
    subscribed(php_array![
        "order.placed" => php_array!["method" => "second", "before" => "other"],
    ])
)]
#[case::a_subscriber_that_is_none(
    "a_subscriber_that_is_none",
    call(&dispatcher(&[]), "addSubscriber", &[Value::new_object(Listener)])
)]
#[case::an_event_that_is_no_object(
    "an_event_that_is_no_object",
    call(&dispatcher(&[]), "dispatch", &["text".into()])
)]
fn the_dispatcher_does_what_php_does(#[case] name: &str, #[case] actual: Case) {
    let actual = match actual {
        Ok(value) => Outcome::Value(value),
        Err(thrown) => Outcome::Throws {
            class: thrown.class,
            message: thrown.message.to_string(),
        },
    };
    assert_eq!(actual, recorded(name));
}

/// The value of an [`Event`].
struct EventValue(Mutex<Event>);

impl fmt::Debug for EventValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("EventValue")
    }
}

impl PhpObject for EventValue {
    fn class(&self) -> &str {
        Event::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Case> {
        (name == "stopPropagation").then(|| {
            self.0.lock().unwrap().stop_propagation();
            Ok(Value::Null)
        })
    }
}

fn event_value(
    event: &mut dyn EventObject,
    call: &mut CallWithValue<'_>,
) -> Option<Result<(), Throwable>> {
    let event = event.downcast_mut::<Event>()?;
    let value = Value::new_object(EventValue(Mutex::new(event.clone())));
    let result = call(&value);
    let changed = value.as_object()?.downcast_ref::<EventValue>()?;
    *event = changed.0.lock().unwrap().clone();
    Some(result)
}

/// An event of Rust code that a PHP object listens to.
fn dispatch_to_stop(event: &mut dyn EventObject) -> Result<(), Throwable> {
    let value = dispatcher(&[("stop", 0)]);
    let object = value.as_object().unwrap();
    let dispatcher = object.downcast_ref::<EventDispatcherObject>().unwrap();
    dispatcher
        .dispatcher()
        .dispatch(event, Some("order.placed"))
}

#[test]
fn a_listener_changes_a_rust_event_with_a_converter() {
    register_event_converter(event_value);
    let mut event = Event::new();
    dispatch_to_stop(&mut event).unwrap();
    assert!(event.is_propagation_stopped());
}

#[derive(Debug)]
struct RustOnly;

impl EventObject for RustOnly {
    fn class(&self) -> &'static str {
        "RustOnly"
    }
}

#[test]
fn a_rust_event_without_a_converter_is_an_error() {
    let error = dispatch_to_stop(&mut RustOnly).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("the class RustOnly has no PHP value")
    );
}
