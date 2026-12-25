//! Port of Symfony\Component\HttpKernel\Tests\DataCollector\EventDataCollectorTest.php.
//! The dispatched `\stdClass` events are plain `Event`s (neither is
//! stoppable); `unserialize(serialize($collector))` is the collector made
//! again from its `__serialize()` data.
//!
//! Upstream: symfony/http-kernel Tests/DataCollector/EventDataCollectorTest.php

use std::sync::Arc;

use php_value::{Handle, Value, WeakHandle};
use symfony_event_dispatcher::debug::TraceableEventDispatcher;
use symfony_event_dispatcher::{
    ContractsEventDispatcherInterface, Event, EventDispatcher, EventDispatcherInterface, Listener,
};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::event_data_collector::EventDispatcherEntry;
use symfony_http_kernel::data_collector::{
    DataCollectorInterface, EventDataCollector, LateDataCollectorInterface,
};
use symfony_http_kernel::profiler::ProfiledCollector;
use symfony_stopwatch::Stopwatch;
use symfony_var_dumper::Data;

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
