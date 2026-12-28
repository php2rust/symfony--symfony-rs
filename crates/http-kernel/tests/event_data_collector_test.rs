//! Port of Symfony\Component\HttpKernel\Tests\DataCollector\EventDataCollectorTest.php.
//! The dispatched `\stdClass` events are plain `Event`s (neither is
//! stoppable); `unserialize(serialize($collector))` is the collector made
//! again from its `__serialize()` data.
//!
//! Upstream: symfony/http-kernel Tests/DataCollector/EventDataCollectorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_compatibility_tools::value::{Handle, Key, PhpArray, Value, WeakHandle, php_array};
use php2rs_rustfony_http_kernel::data_collector::event_data_collector::EventDispatcherEntry;
use php2rs_rustfony_http_kernel::data_collector::{
    DataCollectorInterface, EventDataCollector, LateDataCollectorInterface,
};
use php2rs_rustfony_http_kernel::profiler::ProfiledCollector;
use symfony_event_dispatcher::debug::TraceableEventDispatcher;
use symfony_event_dispatcher::{
    Callable, ContractsEventDispatcherInterface, Event, EventDispatcher, EventDispatcherInterface,
    EventObject, Listener,
};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_foundation::response::Response;
use symfony_stopwatch::Stopwatch;
use symfony_var_dumper::caster::class_stub;
use symfony_var_dumper::{
    CliDumper, ClonerInterface as _, Data, DataDumperInterface as _, VarCloner,
};

/// `count($value)` of an array or a `Data`.
fn count(value: &Value) -> i64 {
    match value {
        Value::Array(array) => i64::try_from(array.len()).unwrap(),
        other => Data::from_value(other).unwrap().count().unwrap(),
    }
}

#[test]
fn testGettersOfTheDefaultDispatcherWorkAfterUnserialize() {
    let dispatcher =
        TraceableEventDispatcher::new(EventDispatcher::new(), Arc::new(Stopwatch::new(false)));
    dispatcher
        .add_listener("called", Listener::closure(|_, _, _| Ok(())), 0)
        .unwrap();
    dispatcher
        .add_listener("not_called", Listener::closure(|_, _, _| Ok(())), 0)
        .unwrap();
    dispatcher
        .dispatch(&mut Event::new(), Some("called"))
        .unwrap();
    dispatcher
        .dispatch(&mut Event::new(), Some("orphaned"))
        .unwrap();

    let mut collector = EventDataCollector::with_dispatcher(
        EventDispatcherEntry::Traceable(dispatcher),
        None,
        None,
    );
    collector.collect_handle(
        &Handle::new(Request::default()),
        &mut Response::default(),
        None,
    );
    LateDataCollectorInterface::late_collect(&mut collector);

    let collector = EventDataCollector::from_serialized(&collector.serialize());

    assert_eq!(
        (1, 1, 1),
        (
            count(&collector.get_called_listeners(None)),
            count(&collector.get_not_called_listeners(None)),
            count(&collector.get_orphaned_events(None)),
        )
    );
}

/// Collects a new request and gives a weak handle of it.
fn collect_released(collector: &mut EventDataCollector) -> WeakHandle<Request> {
    let sub_request = Handle::new(Request::default());
    collector.collect_handle(&sub_request, &mut Response::default(), None);
    sub_request.downgrade()
}

#[test]
fn testResetAndLateCollectReleaseCurrentRequest() {
    let request_stack = RequestStack::default();
    request_stack.push(Handle::new(Request::default()));

    let dispatcher =
        TraceableEventDispatcher::new(EventDispatcher::new(), Arc::new(Stopwatch::new(false)));
    let mut collector = EventDataCollector::with_dispatcher(
        EventDispatcherEntry::Traceable(dispatcher),
        Some(request_stack),
        None,
    );

    let request = collect_released(&mut collector);
    collector.reset();
    assert!(request.upgrade().is_none());

    let request = collect_released(&mut collector);
    LateDataCollectorInterface::late_collect(&mut collector);
    assert!(request.upgrade().is_none());
}

/// `EventDataCollectorTestListener`.
struct TestListener;

const TEST_LISTENER: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\DataCollector\\EventDataCollectorTestListener";

impl Callable for TestListener {
    fn class(&self) -> &'static str {
        TEST_LISTENER
    }

    fn call(
        &self,
        _method: &str,
        _event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        Ok(())
    }
}

/// `collect()`: `unserialize(serialize($c))` of a collector whose
/// dispatcher called one listener.
fn collect() -> EventDataCollector {
    let dispatcher =
        TraceableEventDispatcher::new(EventDispatcher::new(), Arc::new(Stopwatch::new(false)));
    let method = |method| Listener::Method(Arc::new(TestListener), method);
    dispatcher.add_listener("foo", method("onFoo"), 0).unwrap();
    dispatcher.add_listener("bar", method("onBar"), 0).unwrap();
    dispatcher
        .add_listener("baz", Listener::closure(|_, _, _| Ok(())), 0)
        .unwrap();
    dispatcher.dispatch(&mut Event::new(), Some("foo")).unwrap();
    dispatcher.dispatch(&mut Event::new(), Some("qux")).unwrap();

    let mut c = EventDataCollector::with_dispatcher(
        EventDispatcherEntry::Traceable(dispatcher),
        None,
        None,
    );
    c.collect_handle(
        &Handle::new(Request::default()),
        &mut Response::default(),
        None,
    );
    LateDataCollectorInterface::late_collect(&mut c);

    EventDataCollector::from_serialized(&c.serialize())
}

/// `$value[$key]` of a `Data`.
fn at(value: &Value, key: impl Into<Key>) -> Value {
    Data::from_value(value).unwrap().get(&key.into())
}

/// `dump($var)`.
fn dump(value: &Value) -> String {
    let mut dumper = CliDumper::new(None, None, 0);
    dumper.set_colors(false);
    let dump = dumper.dump(Data::from_value(value).unwrap(), true);
    dump.unwrap()
        .unwrap()
        .to_string_lossy()
        .trim_end()
        .to_owned()
}

/// `$this->dump(new ClassStub($method.'()', $method))` for a method of
/// the test listener.
fn method_stub(method: &str) -> Value {
    class_stub::with_method(
        &format!("{TEST_LISTENER}::{method}()"),
        TEST_LISTENER,
        method,
    )
    .to_value()
}

fn dump_stub(stub: Value) -> String {
    let data = VarCloner::default().clone_var(&Value::Array(PhpArray::list([stub])));
    dump(&data.seek(&Key::Int(0)).unwrap().to_value())
}

#[test]
fn testCollect() {
    let c = collect();

    let called = c.get_called_listeners(Some("event_dispatcher"));
    assert_eq!(1, count(&called));
    let listener = at(&called, 0);
    assert_eq!(Value::from("foo"), at(&listener, "event"));
    assert_eq!(
        Value::from(format!("{TEST_LISTENER}::onFoo")),
        at(&listener, "pretty")
    );
    assert_eq!(
        dump_stub(method_stub("onFoo")),
        dump(&at(&listener, "stub"))
    );

    let not_called = c.get_not_called_listeners(Some("event_dispatcher"));
    assert_eq!(2, count(&not_called));
    assert_eq!(Value::from("bar"), at(&at(&not_called, 0), "event"));
    assert_eq!(
        dump_stub(method_stub("onBar")),
        dump(&at(&at(&not_called, 0), "stub"))
    );
    assert_eq!(Value::from("baz"), at(&at(&not_called, 1), "event"));
    assert_eq!("\"closure()\"", dump(&at(&at(&not_called, 1), "stub")));

    let orphaned = c.get_orphaned_events(Some("event_dispatcher"));
    assert_eq!(
        Value::Array(PhpArray::list([Value::from("qux")])),
        Data::from_value(&orphaned).unwrap().get_value(true)
    );
}

#[test]
fn testListenerStubsAreNotCollected() {
    let data = serialize(&Value::Array(collect().serialize()));

    assert!(!String::from_utf8_lossy(&data).contains(&format!("{TEST_LISTENER}::onBar(")));
}

#[test]
fn testDataOfPreviousVersions() {
    let stub = method_stub("onFoo");
    let listener = php_array! {
        "event" => "foo",
        "priority" => 0,
        "pretty" => format!("{TEST_LISTENER}::onFoo"),
        "stub" => stub.clone(),
    };
    let dispatcher = php_array! {
        "called_listeners" => Value::Array(PhpArray::list([Value::Array(listener)])),
        "not_called_listeners" => Value::Array(PhpArray::new()),
        "orphaned_events" => Value::Array(PhpArray::new()),
    };
    let data = VarCloner::default().clone_var(&Value::Array(php_array! {
        "event_dispatcher" => Value::Array(dispatcher),
    }));
    let c = EventDataCollector::from_serialized(&php_array! { "data" => data.to_value() });

    assert_eq!(Some(&data), Data::from_value(c.get_data()));
    let called = c.get_called_listeners(Some("event_dispatcher"));
    assert_eq!(dump_stub(stub), dump(&at(&at(&called, 0), "stub")));
}
