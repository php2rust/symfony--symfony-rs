//! Port of Symfony\Component\HttpKernel\Tests\DataCollector\TimeDataCollectorTest.php.
//!
//! The mocked kernel and stopwatch events count their calls.
//!
//! Upstream: symfony/http-kernel Tests/DataCollector/TimeDataCollectorTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{Key, Value};
use php2rs_rustfony_http_kernel::data_collector::time_data_collector::{
    Event, StartTime, TimelineEvent,
};
use php2rs_rustfony_http_kernel::data_collector::{
    DataCollectorInterface, LateDataCollectorInterface, TimeDataCollector,
};
use rstest::rstest;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_stopwatch::Stopwatch;

/// The mocked `KernelInterface`: `getStartTime()` gives `123456.0`.
struct MockKernel {
    calls: AtomicUsize,
}

impl StartTime for MockKernel {
    fn get_start_time(&self) -> f64 {
        self.calls.fetch_add(1, Ordering::SeqCst);
        123_456.0
    }
}

/// The mocked `StopwatchEvent`.
#[derive(Default)]
struct MockEvent {
    origin: f64,
    duration: f64,
    ensure_stopped: AtomicUsize,
    get_origin: AtomicUsize,
    get_duration: AtomicUsize,
}

impl TimelineEvent for MockEvent {
    fn ensure_stopped(&self) {
        self.ensure_stopped.fetch_add(1, Ordering::SeqCst);
    }

    fn get_origin(&self) -> f64 {
        self.get_origin.fetch_add(1, Ordering::SeqCst);
        self.origin
    }

    fn get_duration(&self) -> f64 {
        self.get_duration.fetch_add(1, Ordering::SeqCst);
        self.duration
    }
}

fn collect(collector: &mut TimeDataCollector, request: &Request) {
    collector.collect(request, &Response::default(), None);
}

#[rstest]
fn testCollect() {
    let mut c = TimeDataCollector::new(None, None);

    let mut request = Request::default();
    request.server_mut().set("REQUEST_TIME", Value::Int(1));

    collect(&mut c, &request);

    assert_eq!(0.0, c.get_start_time());

    request
        .server_mut()
        .set("REQUEST_TIME_FLOAT", Value::Int(2));

    collect(&mut c, &request);

    assert_eq!(2000.0, c.get_start_time());

    let request = Request::default();
    collect(&mut c, &request);
    assert_eq!(0.0, c.get_start_time());

    let kernel = Arc::new(MockKernel {
        calls: AtomicUsize::new(0),
    });

    let mut c = TimeDataCollector::new(Some(kernel.clone()), None);
    let mut request = Request::default();
    request.server_mut().set("REQUEST_TIME", Value::Int(1));

    collect(&mut c, &request);
    assert_eq!(123_456_000.0, c.get_start_time());
    assert_eq!(1, kernel.calls.load(Ordering::SeqCst));
    // class_exists(Stopwatch::class, false): the stopwatch is linked.
    assert!(c.is_stopwatch_installed());
}

#[rstest]
fn testReset() {
    let mut collector = TimeDataCollector::new(None, None);

    // Fill Collector
    let request = Request::create("http://test.com/foo?bar=baz").unwrap();
    collect(&mut collector, &request);

    collector.reset();

    assert!(collector.get_events().is_empty());
    assert_eq!(0.0, collector.get_start_time());
    assert!(!collector.is_stopwatch_installed());
}

#[rstest]
fn testLateCollect() {
    let stopwatch = Arc::new(Stopwatch::new(false));
    stopwatch.start("test", None);

    let mut collector = TimeDataCollector::new(None, Some(stopwatch));

    let mut request = Request::default();
    request
        .attributes_mut()
        .set("_stopwatch_token", Value::from("__root__"));

    collect(&mut collector, &request);
    LateDataCollectorInterface::late_collect(&mut collector);

    let keys: Vec<Key> = collector.get_events().into_iter().map(|(k, _)| k).collect();
    assert_eq!(vec![Key::from("test")], keys);
}

#[rstest]
fn testSetEvents() {
    let mut collector = TimeDataCollector::new(None, None);

    let event = Arc::new(MockEvent::default());

    let events: Vec<(Key, Event)> = vec![(Key::Int(0), event.clone())];

    collector.set_events(events);

    assert_eq!(1, event.ensure_stopped.load(Ordering::SeqCst));
    assert_eq!(1, collector.get_events().len());
}

#[rstest]
fn testGetDurationHasEvents() {
    let mut collector = TimeDataCollector::new(None, None);

    let mut request = Request::default();
    request
        .server_mut()
        .set("REQUEST_TIME_FLOAT", Value::Int(1));
    collect(&mut collector, &request);

    let event = Arc::new(MockEvent {
        duration: 2000.0,
        origin: 1000.0,
        ..MockEvent::default()
    });
    let events: Vec<(Key, Event)> = vec![(Key::from("__section__"), event.clone())];
    collector.set_events(events);

    assert_eq!(1000.0 + 2000.0 - 1000.0, collector.get_duration());
    assert_eq!(1, event.get_duration.load(Ordering::SeqCst));
    assert_eq!(1, event.get_origin.load(Ordering::SeqCst));
}

#[rstest]
fn testGetDurationNotEvents() {
    let collector = TimeDataCollector::new(None, None);

    assert_eq!(0.0, collector.get_duration());
}

#[rstest]
fn testGetInitTimeNotEvents() {
    let collector = TimeDataCollector::new(None, None);

    assert_eq!(0.0, collector.get_init_time());
}

#[rstest]
fn testGetInitTimeHasEvents() {
    let mut collector = TimeDataCollector::new(None, None);

    let mut request = Request::default();
    request
        .server_mut()
        .set("REQUEST_TIME_FLOAT", Value::Int(1));
    collect(&mut collector, &request);

    let event = Arc::new(MockEvent {
        origin: 2000.0,
        ..MockEvent::default()
    });
    let events: Vec<(Key, Event)> = vec![(Key::from("__section__"), event.clone())];
    collector.set_events(events);

    assert_eq!(2000.0 - 1000.0, collector.get_init_time());
    assert_eq!(1, event.get_origin.load(Ordering::SeqCst));
}

#[rstest]
fn testGetName() {
    let collector = TimeDataCollector::new(None, None);

    assert_eq!("time", collector.get_name());
}
