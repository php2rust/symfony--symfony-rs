//! Upstream: symfony/messenger Tests/EventListener/ReleaseDeduplicationLockOnFailureListenerTest.php
//!
//! `createMock(LockFactory::class)` is a real `LockFactory` over a mocked
//! store: `release()` of the lock it makes is the store's `delete()`
//! (then `exists()`), and a factory that made no lock leaves the store
//! untouched.

use std::sync::Arc;

use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::container::ServiceMap;
use php2rs_rustfony_messenger::event::WorkerMessageFailedEvent;
use php2rs_rustfony_messenger::event_listener::{
    ReleaseDeduplicationLockOnFailureListener, SendFailedMessageForRetryListener,
};
use php2rs_rustfony_messenger::exception::thrown;
use php2rs_rustfony_messenger::retry::RetryStrategyInterface;
use php2rs_rustfony_messenger::stamp::{DeduplicateStamp, Stamp};
use php2rs_rustfony_messenger::transport::sender::SenderInterface;
use symfony_event_dispatcher::{EventSubscriber, SubscribedMethod, Subscription};
use symfony_lock::{LockFactory, Store};

use crate::deduplicate_middleware_test::MockStore;
use crate::support::std_class;

fn failed_event(stamps: Vec<Stamp>) -> WorkerMessageFailedEvent {
    let envelope = Envelope::new(std_class(), stamps);
    WorkerMessageFailedEvent::new(envelope, "my_receiver", thrown("Exception", "boom"))
}

fn listener(store: &Arc<MockStore>) -> ReleaseDeduplicationLockOnFailureListener {
    ReleaseDeduplicationLockOnFailureListener::new(LockFactory::new(Arc::clone(store) as Store))
}

#[test]
fn testLockIsReleasedWhenMessageWillNotRetry() {
    let store = Arc::new(MockStore::default());

    let mut event = failed_event(vec![Arc::new(DeduplicateStamp::new("id"))]);

    listener(&store).on_message_failed(&mut event).unwrap();
    assert_eq!(1, store.count("delete"));
}

#[test]
fn testLockIsNotReleasedWhenMessageWillRetry() {
    let store = Arc::new(MockStore::default());

    let mut event = failed_event(vec![Arc::new(DeduplicateStamp::new("id"))]);
    event.set_for_retry();

    listener(&store).on_message_failed(&mut event).unwrap();
    assert_eq!(0, store.total());
}

#[test]
fn testNoopWhenEnvelopeHasNoDeduplicateStamp() {
    let store = Arc::new(MockStore::default());

    let mut event = failed_event(vec![]);

    listener(&store).on_message_failed(&mut event).unwrap();
    assert_eq!(0, store.total());
}

#[test]
fn testLockIsNotReleasedWhenOnlyDeduplicateInQueue() {
    let store = Arc::new(MockStore::default());

    let mut event = failed_event(vec![Arc::new(DeduplicateStamp::with_options(
        "id",
        Some(300.0),
        true,
    ))]);

    listener(&store).on_message_failed(&mut event).unwrap();
    assert_eq!(0, store.total());
}

/// `getSubscribedEvents()[WorkerMessageFailedEvent::class][1]`.
fn failed_priority(subscriber: &dyn EventSubscriber) -> i64 {
    subscriber
        .subscribed_events()
        .into_iter()
        .find(|(event, _)| *event == WorkerMessageFailedEvent::CLASS)
        .map(|(_, subscription)| match subscription {
            Subscription::Prioritized(_, priority)
            | Subscription::Keyed(SubscribedMethod {
                priority: Some(priority),
                ..
            }) => priority,
            other => panic!("no priority: {other:?}"),
        })
        .unwrap()
}

#[test]
fn testListenerRunsAfterRetryListener() {
    let retry = SendFailedMessageForRetryListener::new(
        Arc::new(ServiceMap::<dyn SenderInterface>::default()),
        Arc::new(ServiceMap::<dyn RetryStrategyInterface>::default()),
    );
    let retry_priority = failed_priority(&retry);
    let store = Arc::new(MockStore::default());
    let own_priority = failed_priority(&listener(&store));

    assert!(
        own_priority < retry_priority,
        "Must run after SendFailedMessageForRetryListener so willRetry() is set."
    );
}
