//! Upstream: symfony/messenger Tests/Execution/DeferredBatchMessageQueueTest.php

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::execution::{
    Acked, BatchKey, DeferredBatchMessage, DeferredBatchMessageQueue, Force,
};

use crate::support::{dummy_message, envelopes_equal};

fn std_class_key() -> BatchKey {
    Arc::new(())
}

/// `assertEquals(new DeferredBatchMessage(...), $actual)`.
fn assert_deferred(expected: &DeferredBatchMessage, actual: &DeferredBatchMessage) {
    assert_eq!(expected.context, actual.context);
    assert!(envelopes_equal(&expected.envelope, &actual.envelope));
    assert_eq!(expected.is_acked(), actual.is_acked());
    assert!((expected.queued_at - actual.queued_at).abs() < f64::EPSILON);
}

fn find(messages: &[(BatchKey, DeferredBatchMessage)], key: &BatchKey) -> DeferredBatchMessage {
    messages
        .iter()
        .find(|(k, _)| Arc::ptr_eq(k, key))
        .map(|(_, message)| message.clone())
        .unwrap()
}

#[test]
fn testItReturnsAllEntriesWhenForceFlushing() {
    let mut queue = DeferredBatchMessageQueue::new();
    let batch_handler = std_class_key();
    let acked: Acked = Arc::new(AtomicBool::new(false));
    let envelope = Envelope::new(dummy_message("Hello"), Vec::new());

    queue.add(
        Arc::clone(&batch_handler),
        "7",
        envelope.clone(),
        &acked,
        10.0,
    );
    let flushable = queue.pop_flushable(Force::Bool(true), 10.0);

    assert_eq!(1, flushable.len());
    assert!(!queue.has_pending());
    assert_deferred(
        &DeferredBatchMessage::new("7", envelope, &acked, 10.0),
        &find(&flushable, &batch_handler),
    );
}

#[test]
fn testItKeepsRecentEntriesWhenFlushingByIdleTimeout() {
    let mut queue = DeferredBatchMessageQueue::new();
    let ready_handler = std_class_key();
    let waiting_handler = std_class_key();
    let ready_acked: Acked = Arc::new(AtomicBool::new(false));
    let waiting_acked: Acked = Arc::new(AtomicBool::new(false));
    let ready_envelope = Envelope::new(dummy_message("ready"), Vec::new());
    let waiting_envelope = Envelope::new(dummy_message("waiting"), Vec::new());

    queue.add(
        Arc::clone(&ready_handler),
        "1",
        ready_envelope.clone(),
        &ready_acked,
        10.0,
    );
    queue.add(
        Arc::clone(&waiting_handler),
        "2",
        waiting_envelope.clone(),
        &waiting_acked,
        19.5,
    );

    let flushable = queue.pop_flushable(Force::After(5.0), 20.0);

    assert_eq!(1, flushable.len());
    assert!(queue.has_pending());
    assert_deferred(
        &DeferredBatchMessage::new("1", ready_envelope, &ready_acked, 10.0),
        &find(&flushable, &ready_handler),
    );

    let remaining = queue.pop_flushable(Force::Bool(true), 20.0);

    assert_eq!(1, remaining.len());
    assert!(!queue.has_pending());
    assert_deferred(
        &DeferredBatchMessage::new("2", waiting_envelope, &waiting_acked, 19.5),
        &find(&remaining, &waiting_handler),
    );
}
