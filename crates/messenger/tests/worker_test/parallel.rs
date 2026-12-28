//! The worker with parallel workers, each with the application of
//! `Tests/Fixtures/App`.
//!
//! Upstream: symfony/messenger Tests/WorkerTest.php

use php2rs_rustfony_messenger::execution::{
    MessageExecutionStrategyInterface, ParallelExecutionStrategy,
};
use php2rs_rustfony_messenger::stamp::TrustStamp;

use super::*;
use crate::parallel_app::{
    App, ConnectionStamp, HandledByBusStamp, SeenByWorkerStamp, connect_stamp, failing_reset_stamp,
};
use crate::support::{child_dummy_message, third_message};

/// `new ParallelExecutionStrategy($this->console)`.
fn parallel() -> Arc<ParallelExecutionStrategy> {
    parallel_with(None)
}

fn parallel_with(memory_limit: Option<i64>) -> Arc<ParallelExecutionStrategy> {
    Arc::new(ParallelExecutionStrategy::new(
        App::default().factory(),
        1,
        1,
        memory_limit,
        None,
    ))
}

fn worker(
    receivers: &[(&str, &Arc<DummyReceiver>)],
    dispatcher: &Arc<EventDispatcher>,
    strategy: &Arc<ParallelExecutionStrategy>,
) -> Worker {
    Worker::new(
        named(receivers),
        message_bus(),
        WorkerOptions {
            event_dispatcher: as_dispatcher(dispatcher),
            clock: as_clock(&mock_clock()),
            message_execution_strategy: Some(
                Arc::clone(strategy) as Arc<dyn MessageExecutionStrategyInterface>
            ),
            ..WorkerOptions::default()
        },
    )
}

/// Runs a worker on `transport` and shuts its strategy down.
fn run(
    receiver: &Arc<DummyReceiver>,
    dispatcher: &Arc<EventDispatcher>,
    strategy: &Arc<ParallelExecutionStrategy>,
) {
    worker(&[("transport", receiver)], dispatcher, strategy)
        .run(&RunOptions::default())
        .unwrap();
    strategy.shutdown();
}

fn limited(limit: i64) -> Arc<EventDispatcher> {
    let dispatcher = dispatcher();
    subscribe(&dispatcher, message_limit(limit));
    dispatcher
}

/// Stops the worker when it is idle.
fn stopped_when_idle() -> Arc<EventDispatcher> {
    let dispatcher = dispatcher();
    listen(
        &dispatcher,
        WorkerRunningEvent::CLASS,
        |event: &mut WorkerRunningEvent| {
            if event.is_worker_idle() {
                event.get_worker().stop();
            }
        },
    );
    dispatcher
}

/// `$envelope->last(HandledStamp::class)?->getResult()` of the acknowledged
/// envelopes.
fn last_results(receiver: &DummyReceiver) -> Vec<Option<Value>> {
    receiver
        .get_acknowledged_envelopes()
        .iter()
        .map(|envelope| {
            envelope
                .last_of::<HandledStamp>(HandledStamp::CLASS)
                .map(|stamp| stamp.get_result().clone())
        })
        .collect()
}

fn one(envelope: Envelope) -> Arc<DummyReceiver> {
    DummyReceiver::of(vec![vec![envelope]]).shared()
}

#[test]
fn testFuturesAreAcknowledgedOnTheirOriginatingTransport() {
    let without_messages = DummyReceiver::of(vec![vec![], vec![]]).shared();
    let with_future = DummyReceiver::of(vec![vec![envelope("API")], vec![]]).shared();
    let strategy = parallel();
    worker(
        &[("secondary", &without_messages), ("primary", &with_future)],
        &stopped_when_idle(),
        &strategy,
    )
    .run(&RunOptions::default())
    .unwrap();
    strategy.shutdown();

    assert_eq!(0, without_messages.get_acknowledge_count());
    assert_eq!(1, with_future.get_acknowledge_count());
}

#[test]
fn testParallelExecutionPreservesWorkerStamps() {
    let receiver = DummyReceiver::of(vec![vec![envelope("API"), envelope("IPA")]]).shared();
    let dispatcher = limited(2);
    let handled: Arc<Mutex<Vec<Envelope>>> = Arc::default();
    let seen = Arc::clone(&handled);
    listen(
        &dispatcher,
        WorkerMessageHandledEvent::CLASS,
        move |event: &mut WorkerMessageHandledEvent| {
            seen.lock().unwrap().push(event.get_envelope().clone());
        },
    );
    run(&receiver, &dispatcher, &parallel());

    let handled = handled.lock().unwrap();
    assert_eq!("API", text_of(handled[0].get_message()));
    assert_eq!("IPA", text_of(handled[1].get_message()));
    assert_eq!(1, handled[0].all_of(ReceivedStamp::CLASS).len());
    assert_eq!(1, handled[0].all_of(ConsumedByWorkerStamp::CLASS).len());
    assert_eq!(
        "transport",
        handled[0]
            .last_of::<ReceivedStamp>(ReceivedStamp::CLASS)
            .unwrap()
            .get_transport_name()
    );
}

#[test]
fn testParallelExecutionUsesExplicitBusName() {
    let receiver = one(envelope("API"));
    let strategy = parallel();
    worker(&[("transport", &receiver)], &limited(1), &strategy)
        .run(&options(|o| o.bus_name = Some("other.bus".to_owned())))
        .unwrap();
    strategy.shutdown();

    assert_eq!(
        "other.bus",
        receiver.get_acknowledged_envelopes()[0]
            .last_of::<HandledByBusStamp>(HandledByBusStamp::CLASS)
            .unwrap()
            .0
    );
}

#[test]
fn testParallelExecutionFlushesBatchOnMessageLimit() {
    let receiver = one(envelope("API"));
    run(&receiver, &limited(1), &parallel());

    assert_eq!(1, receiver.get_acknowledge_count());
    assert_eq!(vec![Some(Value::Int(1))], last_results(&receiver));
}

#[test]
fn testParallelExecutionAcknowledgesOnceAMessageThatSeveralBatchHandlersHandle() {
    let receiver = one(Envelope::new(child_dummy_message("API"), Vec::new()));
    run(&receiver, &limited(1), &parallel());

    assert_eq!(1, receiver.get_acknowledge_count());
    assert_eq!(
        2,
        receiver.get_acknowledged_envelopes()[0]
            .all_of(HandledStamp::CLASS)
            .len()
    );
}

#[test]
fn testParallelExecutionFlushesBatchWhenChildMemoryLimitIsReached() {
    let receiver = DummyReceiver::of(vec![vec![envelope("API")], vec![]]).shared();
    run(&receiver, &stopped_when_idle(), &parallel_with(Some(1)));

    assert_eq!(1, receiver.get_acknowledge_count());
    assert_eq!(vec![Some(Value::Int(1))], last_results(&receiver));
}

#[test]
fn testParallelExecutionSendsTheNextMessageToAnotherChildOnceTheMemoryLimitIsReached() {
    let receiver =
        DummyReceiver::of(vec![vec![envelope("Hey")], vec![envelope("Bob")], vec![]]).shared();
    run(&receiver, &stopped_when_idle(), &parallel_with(Some(1)));

    assert_eq!(0, receiver.get_reject_count());
    assert_eq!(
        vec![Some(Value::Int(1)), Some(Value::Int(1))],
        last_results(&receiver)
    );
}

#[test]
fn testParallelExecutionSendsTheNextMessageToAnotherChildOnceTheResetOfServicesFails() {
    let receiver = DummyReceiver::of(vec![
        vec![envelope("Hey").with(vec![failing_reset_stamp()])],
        vec![envelope("Bob")],
        vec![],
    ])
    .shared();
    run(&receiver, &stopped_when_idle(), &parallel());

    assert_eq!(0, receiver.get_reject_count());
    assert_eq!(
        vec![Some(Value::Int(1)), Some(Value::Int(1))],
        last_results(&receiver)
    );
}

#[test]
fn testParallelExecutionFailsTheMessagesOfAChildWhoseTaskFailed() {
    let receiver = one(envelope("Hey"));
    let dispatcher = limited(1);
    let failures = failures_listener(&dispatcher);
    let logger = Arc::new(RecordingLogger::default());
    // PHP: a console entry point that does not exist
    let strategy = Arc::new(ParallelExecutionStrategy::new(
        Arc::new(|| {
            Err(thrown(
                "RuntimeException",
                "Unable to bootstrap the Messenger worker.",
            ))
        }),
        1,
        1,
        None,
        Some(Arc::clone(&logger) as Arc<dyn LoggerInterface>),
    ));
    run(&receiver, &dispatcher, &strategy);

    assert_eq!(1, receiver.get_reject_count());
    let failures = failures.lock().unwrap();
    let failure = &failures[0].1;
    assert_eq!(
        "The parallel worker stopped before returning a result.",
        failure.message().to_string()
    );
    assert_eq!(
        "Unable to bootstrap the Messenger worker.",
        failure.previous().unwrap().message().to_string()
    );
    let errors = logger.at(LogLevel::Error);
    assert_eq!(1, errors.len());
    assert_eq!("A parallel worker failed: {error}", errors[0].0);
}

#[test]
fn testParallelExecutionBatchesMessagesOnTheSameTask() {
    let receiver =
        DummyReceiver::of(vec![vec![envelope("Hey")], vec![envelope("Bob")], vec![]]).shared();
    run(&receiver, &create_stopping_dispatcher(3), &parallel());

    assert_eq!(
        vec![Some(Value::Int(2)), Some(Value::Int(2))],
        last_results(&receiver)
    );
}

#[test]
fn testParallelExecutionRemembersBatchingKeysAfterThePreviousBatchWasFlushed() {
    let strategy = parallel();
    let first = one(envelope("first"));
    worker(&[("transport", &first)], &limited(1), &strategy)
        .run(&RunOptions::default())
        .unwrap();
    assert_eq!(vec![Some(Value::Int(1))], last_results(&first));

    let second =
        DummyReceiver::of(vec![vec![envelope("second"), envelope("third")], vec![]]).shared();
    let dispatcher = dispatcher();
    let consumed = Arc::clone(&second);
    listen(
        &dispatcher,
        WorkerRunningEvent::CLASS,
        move |event: &mut WorkerRunningEvent| {
            if event.is_worker_idle() && 0 < consumed.get_acknowledge_count() {
                event.get_worker().stop();
            }
        },
    );
    run(&second, &dispatcher, &strategy);

    let handled: Vec<_> = second
        .get_acknowledged_envelopes()
        .iter()
        .map(|envelope| text_of(envelope.get_message()))
        .zip(last_results(&second))
        .collect();
    assert_eq!(
        vec![
            ("second".to_owned(), Some(Value::Int(2))),
            ("third".to_owned(), Some(Value::Int(2))),
        ],
        handled
    );
}

#[test]
fn testParallelExecutionFailureKeepsDebugInfoWithoutLeakingControlStamp() {
    let receiver = one(envelope("fail"));
    let dispatcher = limited(1);
    let failures = failures_listener(&dispatcher);
    run(&receiver, &dispatcher, &parallel());

    assert_eq!(1, receiver.get_reject_count());
    let failures = failures.lock().unwrap();
    assert_eq!(1, failures.len());
    let (envelope, throwable) = &failures[0];
    assert!(envelope.last(NoAutoAckStamp::CLASS).is_none());
    let failed = failed_envelope(throwable);
    assert!(failed.last(NoAutoAckStamp::CLASS).is_none());
    assert_eq!(0, failed.all_of(HandledStamp::CLASS).len());
    assert_eq!(
        vec!["Parallel handler failed."],
        wrapped_messages(throwable)
    );
}

#[test]
fn testParallelExecutionSendsNonSendableStampsAndAcknowledgesWithTheParentInstances() {
    let stamp: Stamp = Arc::new(ConnectionStamp);
    let receiver = one(envelope("API").with(vec![Arc::clone(&stamp)]));
    run(&receiver, &limited(1), &parallel());

    let envelope = &receiver.get_acknowledged_envelopes()[0];
    assert!(
        envelope
            .last_of::<SeenByWorkerStamp>(SeenByWorkerStamp::CLASS)
            .unwrap()
            .stamp_classes
            .iter()
            .any(|class| class == ConnectionStamp::CLASS)
    );
    assert!(Arc::ptr_eq(
        &stamp,
        &envelope.last(ConnectionStamp::CLASS).unwrap()
    ));
}

#[test]
fn testParallelExecutionDropsTheNonSendableStampsThatTheChildAdded() {
    let receiver = one(Envelope::new(third_message(), vec![connect_stamp()]));
    run(&receiver, &limited(1), &parallel());

    assert_eq!(1, receiver.get_acknowledge_count());
    assert!(
        receiver.get_acknowledged_envelopes()[0]
            .last(ConnectionStamp::CLASS)
            .is_none()
    );
}

#[test]
fn testParallelExecutionTellsTheWorkerWhetherTheEnvelopeIsTrusted() {
    for (trust_stamp, trusted) in [
        (TrustStamp::trusted(), true),
        (TrustStamp::untrusted(), false),
    ] {
        let trust_stamp: Stamp = Arc::new(trust_stamp);
        let receiver = one(envelope("API").with(vec![Arc::clone(&trust_stamp)]));
        run(&receiver, &limited(1), &parallel());

        let envelope = &receiver.get_acknowledged_envelopes()[0];
        assert_eq!(
            Some(trusted),
            envelope
                .last_of::<SeenByWorkerStamp>(SeenByWorkerStamp::CLASS)
                .unwrap()
                .trusted
        );
        assert!(Arc::ptr_eq(
            &trust_stamp,
            &envelope.last(TrustStamp::CLASS).unwrap()
        ));
    }
}
