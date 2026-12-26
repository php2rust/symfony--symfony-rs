//! A worker that keeps the messages of its parallel workers alive.
//!
//! Upstream: symfony/messenger Tests/WorkerTest.php

use std::sync::atomic::{AtomicUsize, Ordering};

use symfony_clock::MockClock;
use symfony_event_dispatcher_contracts::{EventDispatcherInterface, EventObject};

use super::*;
use crate::event::WorkerRunningEvent;
use crate::message_bus::MessageBus;
use crate::transport::receiver::{KeepaliveReceiverInterface, Receiver, ReceiverInterface};
use crate::worker::{RunOptions, Worker, WorkerOptions};

/// `DummyKeepaliveReceiver`.
#[derive(Default)]
struct KeepaliveReceiver {
    envelopes: Mutex<Vec<Envelope>>,
    keepalives: Mutex<Vec<Envelope>>,
    acknowledged: AtomicUsize,
}

impl ReceiverInterface for KeepaliveReceiver {
    fn get(&self, _fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        Ok(std::mem::take(&mut *lock(&self.envelopes)))
    }

    fn ack(&self, _envelope: &Envelope) -> Result<()> {
        self.acknowledged.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn reject(&self, _envelope: &Envelope) -> Result<()> {
        Ok(())
    }

    fn as_keepalive_receiver(&self) -> Option<&dyn KeepaliveReceiverInterface> {
        Some(self)
    }
}

impl KeepaliveReceiverInterface for KeepaliveReceiver {
    fn keepalive(&self, envelope: &Envelope, _seconds: Option<i64>) -> Result<()> {
        lock(&self.keepalives).push(envelope.clone());
        Ok(())
    }
}

/// The listener of the `WorkerRunningEvent`.
struct Listener {
    receiver: Arc<KeepaliveReceiver>,
    channel: Arc<FakeChannel>,
    envelope: Envelope,
    handled: AtomicUsize,
    keepalives: Mutex<Vec<Vec<Envelope>>>,
}

impl EventDispatcherInterface for Listener {
    fn dispatch(
        &self,
        event: &mut dyn EventObject,
        _event_name: Option<&str>,
    ) -> std::result::Result<(), symfony_event_dispatcher_contracts::Throwable> {
        let Some(event) = event.downcast_ref::<WorkerRunningEvent>() else {
            return Ok(());
        };
        if event.is_worker_idle() {
            event.get_worker().keepalive(Some(2)).unwrap();
            lock(&self.keepalives).push(std::mem::take(&mut *lock(&self.receiver.keepalives)));
            self.channel.push(handled(1, &self.envelope));
            event.get_worker().stop();
        } else if 0 == self.handled.fetch_add(1, Ordering::SeqCst) {
            self.channel.push(deferred(1));
        } else {
            // the delay lets the flush that follows the dispatch pass, so that the worker reads this result while it waits for a free channel
            let channel = Arc::clone(&self.channel);
            let envelope = self.envelope.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(50));
                channel.push(handled(2, &envelope));
            });
        }
        Ok(())
    }
}

#[test]
fn testKeepaliveTracksEachParallelDeliveryWhileTheWorkerWaitsForAChannel() {
    let envelope = dummy("Hey");
    let receiver = Arc::new(KeepaliveReceiver::default());
    *lock(&receiver.envelopes) = vec![envelope.clone(), envelope.clone()];
    let (strategy, channel) = single(vec![]);
    let listener = Arc::new(Listener {
        receiver: Arc::clone(&receiver),
        channel,
        envelope: envelope.clone(),
        handled: AtomicUsize::new(0),
        keepalives: Mutex::default(),
    });

    let worker = Worker::new(
        vec![("transport".to_owned(), Arc::clone(&receiver) as Receiver)],
        Arc::new(MessageBus::new(Vec::new())),
        WorkerOptions {
            event_dispatcher: Some(Arc::clone(&listener) as Arc<dyn EventDispatcherInterface>),
            clock: Some(Arc::new(MockClock::new("now", None).unwrap())),
            message_execution_strategy: Some(Arc::new(strategy)),
            ..WorkerOptions::default()
        },
    );
    worker.run(&RunOptions::default()).unwrap();
    worker.keepalive(Some(2)).unwrap();

    let keepalives = lock(&listener.keepalives);
    assert_eq!(1, keepalives[0].len());
    assert!(Arc::ptr_eq(
        envelope.get_message(),
        keepalives[0][0].get_message()
    ));
    assert_eq!(0, lock(&receiver.keepalives).len());
    assert_eq!(2, receiver.acknowledged.load(Ordering::SeqCst));
}
