//! Upstream: symfony/messenger Tests/EventListener/StopWorkerOnRestartSignalListenerTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{Value, clock};
use php2rs_rustfony_messenger::event::{WorkerRunningEvent, WorkerStartedEvent};
use php2rs_rustfony_messenger::event_listener::StopWorkerOnRestartSignalListener;
use php2rs_rustfony_messenger::transport::receiver::Receiver;
use php2rs_rustfony_messenger::worker::WorkerOptions;
use php2rs_rustfony_messenger::{MessageBus, Worker};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Throwable, Ttl};
use psr_log::LoggerInterface;
use rstest::rstest;

use crate::support::{MockReceiver, RecordingLogger};

/// An item of [`MockPool`].
pub(crate) struct MockItem {
    key: String,
    hit: bool,
    value: Value,
}

impl CacheItemInterface for MockItem {
    fn get_key(&self) -> &[u8] {
        self.key.as_bytes()
    }

    fn get(&self) -> Value {
        self.value.clone()
    }

    fn is_hit(&self) -> bool {
        self.hit
    }

    fn set(&mut self, value: Value) -> &mut Self {
        self.value = value;
        self
    }

    fn expires_at(&mut self, _expiration: Option<&DateTimeImmutable>) -> &mut Self {
        unreachable!("not called by the listener")
    }

    fn expires_after(&mut self, _time: Option<Ttl>) -> &mut Self {
        unreachable!("not called by the listener")
    }
}

/// `createMock(CacheItemPoolInterface::class)`: `getItem()` and
/// `getItems()` give the `values`, `save()` fails for the
/// `refused` key.
#[derive(Default)]
pub(crate) struct MockPool {
    pub(crate) values: Vec<(&'static str, Value)>,
    pub(crate) refused: Option<&'static str>,
    /// The keys of each `getItems()` call.
    pub(crate) asked: Mutex<Vec<Vec<String>>>,
    /// The saved items.
    pub(crate) saved: Mutex<Vec<(String, Value)>>,
}

impl MockPool {
    pub(crate) fn saved_keys(&self) -> Vec<String> {
        let saved = self.saved.lock().unwrap();
        saved.iter().map(|(key, _)| key.clone()).collect()
    }
}

impl CacheItemPoolInterface for MockPool {
    type Item = MockItem;

    fn get_item(&self, key: &[u8]) -> Result<MockItem, Throwable> {
        let key = String::from_utf8(key.to_vec()).unwrap();
        let value = self.values.iter().find(|(name, _)| *name == key);
        Ok(MockItem {
            hit: value.is_some(),
            value: value.map_or(Value::Null, |(_, value)| value.clone()),
            key,
        })
    }

    fn get_items(&self, keys: &[&[u8]]) -> Result<Vec<MockItem>, Throwable> {
        self.asked.lock().unwrap().push(
            keys.iter()
                .map(|key| String::from_utf8(key.to_vec()).unwrap())
                .collect(),
        );
        keys.iter().map(|key| self.get_item(key)).collect()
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
        self.saved
            .lock()
            .unwrap()
            .push((item.key.clone(), item.value.clone()));
        self.refused != Some(item.key.as_str())
    }

    fn save_deferred(&self, _item: &MockItem) -> bool {
        unreachable!("not called by the listener")
    }

    fn commit(&self) -> bool {
        unreachable!("not called by the listener")
    }
}

const ALL_WORKERS: &str = "workers.restart_requested_timestamp";
const SCHEDULER_DEFAULT: &str = "workers.restart_requested_timestamp.scheduler_default";
const FAILED: &str = "workers.restart_requested_timestamp.failed";

#[rstest]
#[case::no_restart_requested(None, false)]
#[case::no_cached_restart_time(Some((ALL_WORKERS, None)), false)]
#[case::all_workers_after_the_start(Some((ALL_WORKERS, Some(10))), true)]
#[case::all_workers_before_the_start(Some((ALL_WORKERS, Some(-10))), false)]
#[case::a_consumed_transport_after_the_start(Some((SCHEDULER_DEFAULT, Some(10))), true)]
#[case::a_consumed_transport_before_the_start(Some((SCHEDULER_DEFAULT, Some(-10))), false)]
#[case::another_transport(Some((FAILED, Some(10))), false)]
fn testWorkerStopsWhenARestartIsRequested(
    #[case] restart_time_offset: Option<(&'static str, Option<i64>)>,
    #[case] should_stop: bool,
) {
    // #[Group('time-sensitive')]
    let _clock = clock::mock_at(clock::microtime());
    let pool = Arc::new(MockPool {
        values: restart_time_offset
            .into_iter()
            .map(|(key, offset)| {
                let time = offset.map_or(Value::Null, |offset| Value::Int(clock::time() + offset));
                (key, time)
            })
            .collect(),
        ..MockPool::default()
    });

    let stops = Arc::new(RecordingLogger::default());
    let receiver = || Arc::new(MockReceiver::default()) as Receiver;
    let worker = Worker::new(
        vec![
            ("async".to_owned(), receiver()),
            ("scheduler_default".to_owned(), receiver()),
        ],
        Arc::new(MessageBus::new(Vec::new())),
        WorkerOptions {
            logger: Some(Arc::clone(&stops) as Arc<dyn LoggerInterface>),
            ..WorkerOptions::default()
        },
    );

    let stop_on_signal_listener =
        StopWorkerOnRestartSignalListener::new(Arc::clone(&pool) as _, None);
    stop_on_signal_listener.on_worker_started(&WorkerStartedEvent::new(
        worker.clone(),
        None,
        1_000_000,
    ));
    stop_on_signal_listener
        .on_worker_running(&WorkerRunningEvent::new(worker, false))
        .unwrap();

    assert_eq!(usize::from(should_stop), stops.stops());
    assert_eq!(
        vec![vec![
            ALL_WORKERS.to_owned(),
            "workers.restart_requested_timestamp.async".to_owned(),
            SCHEDULER_DEFAULT.to_owned(),
        ]],
        *pool.asked.lock().unwrap()
    );
}
