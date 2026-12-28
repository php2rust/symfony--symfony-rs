//! CacheDataCollectorTest.php at symfony/cache. Names and assertions are
//! PHPUnit's. The stub `TraceableAdapter` whose `getCalls()` gives the
//! test's events is [`EventsStub`]; an event's properties the test does
//! not set are 0 (`hits`, `misses`) or unset (`result`), as PHP reads them.
//!
//! Upstream: symfony/cache Tests/DataCollector/CacheDataCollectorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_cache::data_collector::{CacheDataCollector, TraceableInstance};
use php2rs_rustfony_cache::traceable_adapter::TraceableAdapterEvent;
use php2rs_rustfony_cache::{NullAdapter, TraceableAdapter};
use symfony_cache_contracts::CacheInterface;
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::{DataCollectorInterface, LateDataCollectorInterface};

const INSTANCE_NAME: &str = "test";

/// `$this->createStub(TraceableAdapter::class)` whose `getCalls()` gives
/// the events.
struct EventsStub(Vec<TraceableAdapterEvent>);

impl TraceableInstance for EventsStub {
    fn get_calls(&self) -> Vec<TraceableAdapterEvent> {
        self.0.clone()
    }

    fn clear_calls(&self) {}

    fn pool_debug_type(&self) -> String {
        "null".to_owned()
    }
}

/// `new \stdClass()` with `name`, `start = 0` and `end = 0`.
fn event(name: &str) -> TraceableAdapterEvent {
    TraceableAdapterEvent {
        name: name.to_owned(),
        start: 0.0,
        end: Some(0.0),
        result: Value::Null,
        hits: 0,
        misses: 0,
        namespace: Vec::new(),
    }
}

fn request() -> Request {
    Request::new(Parameters::default()).unwrap()
}

/// `getCacheDataCollectorStatisticsFromEvents($traceableAdapterEvents)`.
fn statistics_from_events(events: Vec<TraceableAdapterEvent>) -> PhpArray {
    let mut cache_data_collector = CacheDataCollector::new();
    cache_data_collector.add_instance(INSTANCE_NAME, Arc::new(EventsStub(events)));
    cache_data_collector.collect(&request(), &Response::default(), None);

    match cache_data_collector
        .get_statistics()
        .get(&Key::from(INSTANCE_NAME))
    {
        Some(Value::Array(statistics)) => statistics.clone(),
        other => panic!("no statistics: {other:?}"),
    }
}

/// `$statistics[self::INSTANCE_NAME][$name]`.
fn stat(statistics: &PhpArray, name: &str) -> Value {
    statistics
        .get(&Key::from(name))
        .cloned()
        .unwrap_or(Value::Null)
}

/// The `assertSame()`s on calls, reads, hits, misses and writes.
fn assert_counts(statistics: &PhpArray, [calls, reads, hits, misses, writes]: [i64; 5]) {
    assert_eq!(Value::Int(calls), stat(statistics, "calls"), "calls");
    assert_eq!(Value::Int(reads), stat(statistics, "reads"), "reads");
    assert_eq!(Value::Int(hits), stat(statistics, "hits"), "hits");
    assert_eq!(Value::Int(misses), stat(statistics, "misses"), "misses");
    assert_eq!(Value::Int(writes), stat(statistics, "writes"), "writes");
}

#[test]
fn testEmptyDataCollector() {
    let statistics = statistics_from_events(Vec::new());

    assert_counts(&statistics, [0, 0, 0, 0, 0]);
}

#[test]
fn testOneEventDataCollector() {
    let statistics = statistics_from_events(vec![event("getItem")]);

    assert_counts(&statistics, [1, 1, 0, 1, 0]);
}

#[test]
fn testHitedEventDataCollector() {
    let mut traceable_adapter_event = event("hasItem");
    traceable_adapter_event.result = Value::Array(php_array!["foo" => false]);

    let statistics = statistics_from_events(vec![traceable_adapter_event]);

    assert_counts(&statistics, [1, 1, 0, 1, 0]);
}

#[test]
fn testSavedEventDataCollector() {
    let statistics = statistics_from_events(vec![event("save")]);

    assert_counts(&statistics, [1, 0, 0, 0, 1]);
}

#[test]
fn testSaveDeferredEventWithoutExplicitCommitDataCollector() {
    let statistics = statistics_from_events(vec![event("saveDeferred")]);

    assert_counts(&statistics, [1, 0, 0, 0, 1]);
}

#[test]
fn testSaveDeferredEventWithExplicitCommitDataCollector() {
    let statistics = statistics_from_events(vec![event("saveDeferred"), event("commit")]);

    assert_counts(&statistics, [2, 0, 0, 0, 1]);
}

/// `$adapter->get('foo', $callback)` where the callback runs `$collect`
/// on the collector.
fn get_while_collecting(collect: impl Fn(&mut CacheDataCollector)) -> CacheDataCollector {
    let adapter = Arc::new(TraceableAdapter::new(Arc::new(NullAdapter::new()), None));

    let collector = std::cell::RefCell::new(CacheDataCollector::new());
    collector
        .borrow_mut()
        .add_instance(INSTANCE_NAME, adapter.clone());

    let mut metadata = PhpArray::new();
    adapter
        .get(
            b"foo",
            &mut |_, _| {
                collect(&mut collector.borrow_mut());
                Ok(Value::Int(123))
            },
            None,
            &mut metadata,
        )
        .unwrap();
    collector.into_inner()
}

fn instance_stats(collector: &CacheDataCollector) -> PhpArray {
    match collector.get_statistics().get(&Key::from(INSTANCE_NAME)) {
        Some(Value::Array(stats)) => stats.clone(),
        other => panic!("no statistics: {other:?}"),
    }
}

#[test]
fn testCollectBeforeEnd() {
    let collector = get_while_collecting(|collector| {
        collector.collect(&request(), &Response::default(), None);
    });

    let stats = instance_stats(&collector);
    assert!(php2rs_compatibility_tools::value::ops::to_float(&stat(&stats, "time")) > 0.0);
    assert_eq!(Value::Int(0), stat(&stats, "hits"), "hits");
    assert_eq!(Value::Int(1), stat(&stats, "misses"), "misses");
}

#[test]
fn testLateCollect() {
    let collector = get_while_collecting(LateDataCollectorInterface::late_collect);

    let stats = instance_stats(&collector);
    assert!(php2rs_compatibility_tools::value::ops::to_float(&stat(&stats, "time")) > 0.0);
    assert_eq!(Value::Int(0), stat(&stats, "hits"), "hits");
    assert_eq!(Value::Int(1), stat(&stats, "misses"), "misses");
    assert_eq!(Value::Int(1), stat(&stats, "calls"), "calls");
    // assertInstanceOf(Data::class, $collector->getCalls())
    assert!(collector.get_calls().is_some());
}

#[test]
fn testLateCollectAfterCollect() {
    let adapter = Arc::new(TraceableAdapter::new(Arc::new(NullAdapter::new()), None));

    let mut collector = CacheDataCollector::new();
    collector.add_instance(INSTANCE_NAME, adapter.clone());

    let mut metadata = PhpArray::new();
    adapter
        .get(b"foo", &mut |_, _| Ok(Value::Int(123)), None, &mut metadata)
        .unwrap();
    collector.collect(&request(), &Response::default(), None);
    adapter
        .get(b"bar", &mut |_, _| Ok(Value::Int(234)), None, &mut metadata)
        .unwrap();
    collector.late_collect();

    let stats = instance_stats(&collector);
    assert_eq!(Value::Int(2), stat(&stats, "calls"), "calls");
    assert_eq!(Value::Int(2), stat(&stats, "misses"), "misses");
    assert_eq!(
        Some(&Value::Int(2)),
        collector.get_totals().get(&Key::from("calls"))
    );
    let calls = collector.get_calls().expect("a Data");
    let calls = calls.seek(&Key::from(INSTANCE_NAME)).expect("a Data");
    assert_eq!(2, calls.count().unwrap());
}
