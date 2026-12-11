//! Upstream: symfony/messenger Tests/EventListener/StopWorkerOnRestartSignalListenerTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php_date::DateTimeImmutable;
use php_value::{Value, clock};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Throwable, Ttl};
use symfony_messenger::event::{WorkerRunningEvent, WorkerStartedEvent};
use symfony_messenger::event_listener::StopWorkerOnRestartSignalListener;

use crate::support::stop_counting_worker;

/// The calls the mocks expect.
#[derive(Default)]
pub(crate) struct Calls {
    pub(crate) get_item: AtomicUsize,
    pub(crate) is_hit: AtomicUsize,
    pub(crate) get: AtomicUsize,
    pub(crate) set: AtomicUsize,
    pub(crate) save: AtomicUsize,
}

/// `createMock(CacheItemInterface::class)`.
pub(crate) struct MockItem {
    hit: bool,
    value: Value,
    calls: Arc<Calls>,
}

impl CacheItemInterface for MockItem {
    fn get_key(&self) -> &[u8] {
        unreachable!("not called by the listener")
    }

    fn get(&self) -> Value {
        self.calls.get.fetch_add(1, Ordering::SeqCst);
        self.value.clone()
    }

    fn is_hit(&self) -> bool {
        self.calls.is_hit.fetch_add(1, Ordering::SeqCst);
        self.hit
    }

    fn set(&mut self, _value: Value) -> &mut Self {
        self.calls.set.fetch_add(1, Ordering::SeqCst);
        self
    }

    fn expires_at(&mut self, _expiration: Option<&DateTimeImmutable>) -> &mut Self {
        unreachable!("not called by the listener")
    }

    fn expires_after(&mut self, _time: Option<Ttl>) -> &mut Self {
        unreachable!("not called by the listener")
    }
}

/// `createMock(CacheItemPoolInterface::class)`: `getItem()` returns the
/// item, `save()` returns `saved`.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the answers of the mocked methods"
)]
pub(crate) struct MockPool {
    pub(crate) hit: bool,
    pub(crate) value: Value,
    pub(crate) saved: bool,
    pub(crate) calls: Arc<Calls>,
}

impl CacheItemPoolInterface for MockPool {
    type Item = MockItem;

    fn get_item(&self, key: &[u8]) -> Result<MockItem, Throwable> {
        assert_eq!(b"workers.restart_requested_timestamp", key);
        self.calls.get_item.fetch_add(1, Ordering::SeqCst);
        Ok(MockItem {
            hit: self.hit,
            value: self.value.clone(),
            calls: Arc::clone(&self.calls),
        })
    }

    fn get_items(&self, _keys: &[&[u8]]) -> Result<Vec<MockItem>, Throwable> {
        unreachable!("not called by the listener")
    }

    fn has_item(&self, _key: &[u8]) -> Result<bool, Throwable> {
        unreachable!("not called by the listener")
    }

    fn clear(&self) -> bool {
        unreachable!("not called by the listener")
    }

    fn delete_item(&self, _key: &[u8]) -> Result<bool, Throwable> {
        unreachable!("not called by the listener")
    }

    fn delete_items(&self, _keys: &[&[u8]]) -> Result<bool, Throwable> {
        unreachable!("not called by the listener")
    }

    fn save(&self, item: &MockItem) -> bool {
        assert!(Arc::ptr_eq(&self.calls, &item.calls));
        self.calls.save.fetch_add(1, Ordering::SeqCst);
        self.saved
    }

    fn save_deferred(&self, _item: &MockItem) -> bool {
        unreachable!("not called by the listener")
    }

    fn commit(&self) -> bool {
        unreachable!("not called by the listener")
    }
}

/// Runs the listener on a worker: how many times it stopped the worker.
fn run(pool: MockPool) -> usize {
    let (worker, stops) = stop_counting_worker();
    let event = WorkerRunningEvent::new(worker.clone(), false);

    let stop_on_signal_listener = StopWorkerOnRestartSignalListener::new(Arc::new(pool), None);
    stop_on_signal_listener.on_worker_started(&WorkerStartedEvent::new(worker, None, 1_000_000));
    stop_on_signal_listener.on_worker_running(&event).unwrap();
    stops.stops()
}

/// `restartTimeProvider()`.
fn restart_time_provider() -> Vec<(Option<i64>, bool)> {
    vec![
        (None, false),      // no cached restart time, do not restart
        (Some(10), true),   // 10 seconds after starting, a restart was requested
        (Some(-10), false), // a restart was requested, but 10 seconds before we started
    ]
}

#[test]
fn testWorkerStopsWhenMemoryLimitExceeded() {
    // #[Group('time-sensitive')]
    let _clock = clock::mock_at(clock::microtime());
    for (last_restart_time_offset, should_stop) in restart_time_provider() {
        let calls = Arc::new(Calls::default());
        let pool = MockPool {
            hit: true,
            value: last_restart_time_offset
                .map_or(Value::Null, |offset| Value::Int(clock::time() + offset)),
            saved: true,
            calls: Arc::clone(&calls),
        };

        let stops = run(pool);

        assert_eq!(
            usize::from(should_stop),
            stops,
            "{last_restart_time_offset:?}"
        );
        assert_eq!(1, calls.get_item.load(Ordering::SeqCst));
        assert_eq!(1, calls.is_hit.load(Ordering::SeqCst));
        assert_eq!(1, calls.get.load(Ordering::SeqCst));
    }
}

#[test]
fn testWorkerDoesNotStopIfRestartNotInCache() {
    let calls = Arc::new(Calls::default());
    let pool = MockPool {
        hit: false,
        value: Value::Null,
        saved: true,
        calls: Arc::clone(&calls),
    };

    assert_eq!(0, run(pool));
    assert_eq!(1, calls.get_item.load(Ordering::SeqCst));
    assert_eq!(1, calls.is_hit.load(Ordering::SeqCst));
    assert_eq!(0, calls.get.load(Ordering::SeqCst));
}
