//! Upstream: symfony/messenger Tests/Execution/DispatchTaskTest.php

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Object, Value};
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::exception::{
    DelayedMessageHandlingException, HandlerFailedException, Result, Throwable, downcast,
    envelope_of, thrown,
};
use php2rs_rustfony_messenger::execution::message::{
    DispatchEnvelopeMessage, FlushBatchHandlersMessage, HandledEnvelopeMessage, WorkerRequest,
    WorkerResponse,
};
use php2rs_rustfony_messenger::execution::{DispatchTask, Force, TaskChannel};
use php2rs_rustfony_messenger::stamp::{
    AckStamp, BusNameStamp, HandledStamp, ReceivedStamp, Stamp, stamp_as,
};

use crate::harness::message_text;
use crate::parallel_app::{
    App, ConnectionStamp, HandledByBusStamp, UNION_TYPE_TWO_MESSAGE, connect_stamp,
    failing_reset_stamp,
};
use crate::support::{DummyStamp, Plain, dummy_message, second_message, std_class, third_message};

const HOLDING_AN_OBJECT: &str =
    "Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyStampHoldingAnObject";

/// `new DummyStampHoldingAnObject(static fn () => null)`: the channel of
/// the test refuses it, as a real one refuses what cannot be serialized.
fn unsendable_stamp() -> Stamp {
    Arc::new(DummyStamp {
        class: HOLDING_AN_OBJECT,
        parents: &[],
    })
}

struct TestChannel {
    messages: Mutex<VecDeque<WorkerRequest>>,
    sent: Mutex<Vec<WorkerResponse>>,
}

impl TaskChannel for TestChannel {
    fn receive(&self) -> Option<WorkerRequest> {
        self.messages.lock().unwrap().pop_front()
    }

    fn send(&self, response: WorkerResponse) -> Result<()> {
        if let WorkerResponse::Handled(message) = &response
            && message.envelope.last(HOLDING_AN_OBJECT).is_some()
        {
            return Err(thrown(
                "Exception",
                "Serialization of 'Closure' is not allowed",
            ));
        }
        self.sent.lock().unwrap().push(response);
        Ok(())
    }
}

/// `$sent`: the exception that ended the task comes last.
struct Outcome {
    sent: Vec<WorkerResponse>,
    exception: Option<Throwable>,
}

impl Outcome {
    /// `array_map(get_debug_type(...), $sent)`, without the namespace.
    fn types(&self) -> Vec<&'static str> {
        self.sent
            .iter()
            .map(|response| match response {
                WorkerResponse::Deferred(_) => "Deferred",
                WorkerResponse::Handled(_) => "Handled",
                WorkerResponse::Flushed(_) => "Flushed",
                WorkerResponse::Stopped => "null",
            })
            .chain(self.exception.is_some().then_some("exception"))
            .collect()
    }

    fn request_ids(&self) -> Vec<u64> {
        self.sent
            .iter()
            .filter_map(|response| match response {
                WorkerResponse::Deferred(message) => Some(message.request_id),
                WorkerResponse::Handled(message) => Some(message.request_id),
                WorkerResponse::Flushed(_) | WorkerResponse::Stopped => None,
            })
            .collect()
    }

    fn handled(&self, at: usize) -> &HandledEnvelopeMessage {
        match &self.sent[at] {
            WorkerResponse::Handled(message) => message,
            other => panic!("an outcome, got {other:?}"),
        }
    }

    fn has_handler_failure(&self, at: usize) -> bool {
        self.handled(at)
            .error
            .as_ref()
            .is_some_and(|e| downcast::<HandlerFailedException>(e).is_some())
    }

    fn exception_message(&self) -> String {
        self.exception.as_ref().unwrap().message().to_string()
    }
}

/// `$resetInterval` and `$memoryLimit`.
struct Limits(i64, Option<i64>);

const DEFAULTS: Limits = Limits(1, None);

/// `runTaskWith(...$messages)`.
fn run_task_with(app: &App, limits: &Limits, messages: Vec<WorkerRequest>) -> Outcome {
    let channel = Arc::new(TestChannel {
        messages: Mutex::new(messages.into()),
        sent: Mutex::default(),
    });
    let exception = DispatchTask::new(app.factory(), limits.0, limits.1)
        .run(Arc::clone(&channel) as Arc<dyn TaskChannel>)
        .err();
    let sent = channel.sent.lock().unwrap().clone();
    Outcome { sent, exception }
}

/// `runTask($envelope)`.
fn run_task(envelope: Envelope) -> Envelope {
    let mut outcome = run_task_with(
        &App::default(),
        &DEFAULTS,
        vec![request(1, envelope), flush(Force::Bool(true))],
    );
    assert!(outcome.exception.is_none());
    assert!(matches!(
        outcome.sent.pop(),
        Some(WorkerResponse::Flushed(_))
    ));
    outcome.handled(outcome.sent.len() - 1).envelope.clone()
}

fn request(request_id: u64, envelope: Envelope) -> WorkerRequest {
    WorkerRequest::Dispatch(DispatchEnvelopeMessage {
        request_id,
        envelope,
        trusted: false,
    })
}

fn flush(force: Force) -> WorkerRequest {
    WorkerRequest::Flush(FlushBatchHandlersMessage { force })
}

fn envelope(message: Object, stamps: Vec<Stamp>) -> Envelope {
    Envelope::new(message, stamps)
}

fn dummy(text: &str) -> Envelope {
    envelope(dummy_message(text), Vec::new())
}

fn result(envelope: &Envelope) -> Option<Value> {
    envelope
        .last_of::<HandledStamp>(HandledStamp::CLASS)
        .map(|stamp| stamp.get_result().clone())
}

#[test]
fn testItBootstrapsTheApplicationUsingConsoleEntryPoint() {
    let envelope = run_task(dummy("Hello"));
    assert_eq!("Hello", message_text(envelope.get_message()));
}

#[test]
fn testItPreservesStampedBusRoutingWhenBootstrappingTheApplication() {
    let envelope = run_task(dummy("Hello").with_stamp(BusNameStamp::new("other.bus")));
    assert_eq!(
        "other.bus",
        envelope
            .last_of::<HandledByBusStamp>(HandledByBusStamp::CLASS)
            .unwrap()
            .0
    );
}

#[test]
fn testAFullBatchIsProcessedInADispatchOfItsOwn() {
    let app = App::default();
    let outcome = run_task_with(
        &app,
        &DEFAULTS,
        vec![request(1, dummy("Hey")), request(2, dummy("Bob"))],
    );
    assert_eq!(
        vec![
            "begin Hey",
            "end Hey",
            "begin Bob",
            "end Bob",
            "begin flush",
            "process Hey,Bob",
            "end flush",
        ],
        app.log()
    );
    assert_eq!(vec!["Deferred", "Handled", "Handled"], outcome.types());
    assert_eq!(vec![1, 1, 2], outcome.request_ids());
}

#[test]
fn testAFullBatchThatFailsIsCalledAgainOnRetry() {
    let app = App::default();
    let outcome = run_task_with(
        &app,
        &DEFAULTS,
        vec![request(1, dummy("Hey")), request(2, dummy("fail"))],
    );
    assert_eq!(
        vec![
            "begin Hey",
            "end Hey",
            "begin fail",
            "end fail",
            "begin flush",
            "process Hey,fail",
            "end flush",
        ],
        app.log()
    );
    assert_eq!(vec!["Deferred", "Handled", "Handled"], outcome.types());
    assert_eq!(vec![1, 1, 2], outcome.request_ids());
    for at in [1, 2] {
        assert!(outcome.has_handler_failure(at));
        assert!(result(&outcome.handled(at).envelope).is_none());
    }
}

#[test]
fn testItStopsAfterAFailedDispatchOnceItsMemoryLimitIsReached() {
    let outcome = run_task_with(
        &App::default(),
        &Limits(1, Some(1)),
        vec![
            request(1, envelope(std_class(), Vec::new())),
            request(2, dummy("Hey")),
        ],
    );
    assert_eq!(vec!["Handled", "null"], outcome.types());
    assert_eq!(1, outcome.handled(0).request_id);
    assert!(outcome.handled(0).error.is_some());
}

#[test]
fn testFailedDispatchesCountTowardsTheResetInterval() {
    let app = App::default();
    let outcome = run_task_with(
        &app,
        &Limits(2, None),
        vec![
            request(1, envelope(second_message(), Vec::new())),
            request(2, envelope(second_message(), Vec::new())),
        ],
    );
    assert_eq!(vec!["Handled", "Handled"], outcome.types());
    assert!(outcome.has_handler_failure(0));
    assert!(outcome.has_handler_failure(1));
    assert_eq!(1, app.resets());
}

#[test]
fn testItStopsLikeOnItsMemoryLimitWhenTheResetOfServicesFails() {
    let run = |message| {
        run_task_with(
            &App::default(),
            &DEFAULTS,
            vec![
                request(1, envelope(message, vec![failing_reset_stamp()])),
                request(2, dummy("Bob")),
            ],
        )
    };
    let handled = run(dummy_message("Hey"));
    let failed = run(second_message());

    assert_eq!(
        vec!["Deferred", "Handled", "null", "exception"],
        handled.types()
    );
    assert_eq!(Some(Value::Int(1)), result(&handled.handled(1).envelope));
    assert!(handled.exception.as_ref().unwrap().is_a("RuntimeException"));
    assert_eq!("Reset failed.", handled.exception_message());
    assert_eq!(vec!["Handled", "null", "exception"], failed.types());
    assert!(failed.exception.as_ref().unwrap().is_a("RuntimeException"));
    assert!(failed.has_handler_failure(0));
}

#[test]
fn testItDoesNotSendBackTheNonSendableStampsThatItAdded() {
    for message in [third_message(), dummy_message("Hello")] {
        let handled = run_task(envelope(
            Arc::clone(&message),
            vec![Arc::new(ReceivedStamp::new("async")), connect_stamp()],
        ));
        assert!(handled.last(ConnectionStamp::CLASS).is_none());
        assert_eq!(
            "async",
            handled
                .last_of::<ReceivedStamp>(ReceivedStamp::CLASS)
                .unwrap()
                .get_transport_name()
        );

        let stamp: Stamp = Arc::new(ConnectionStamp);
        let handled = run_task(envelope(message, vec![Arc::clone(&stamp), connect_stamp()]));
        let stamps = handled.all_of(ConnectionStamp::CLASS);
        assert_eq!(1, stamps.len());
        assert!(Arc::ptr_eq(&stamp, &stamps[0]));
    }
}

#[test]
fn testAnOutcomeThatCannotBeSentEndsTheTask() {
    let unsendable = |text| envelope(dummy_message(text), vec![unsendable_stamp()]);
    let flushed = run_task_with(
        &App::default(),
        &DEFAULTS,
        vec![request(1, unsendable("Hey")), flush(Force::Bool(true))],
    );
    let full = run_task_with(
        &App::default(),
        &DEFAULTS,
        vec![request(1, dummy("Hey")), request(2, unsendable("Bob"))],
    );
    assert_eq!(vec!["Deferred", "exception"], flushed.types());
    assert_eq!(vec!["Deferred", "Handled", "exception"], full.types());
    assert_eq!(
        "Serialization of 'Closure' is not allowed",
        full.exception_message()
    );
}

#[test]
fn testItAnswersEachFlush() {
    let app = App::default();
    let outcome = run_task_with(
        &app,
        &DEFAULTS,
        vec![
            flush(Force::Bool(false)),
            request(1, dummy("Hey")),
            flush(Force::After(30.0)),
            flush(Force::Bool(true)),
        ],
    );
    assert_eq!(
        vec!["Flushed", "Deferred", "Flushed", "Handled", "Flushed"],
        outcome.types()
    );
    let forces: Vec<_> = outcome
        .sent
        .iter()
        .filter_map(|response| match response {
            WorkerResponse::Flushed(message) => Some(message.force),
            _ => None,
        })
        .collect();
    assert_eq!(
        vec![Force::Bool(false), Force::After(30.0), Force::Bool(true)],
        forces
    );
    assert_eq!(
        vec![
            "begin Hey",
            "end Hey",
            "begin flush",
            "process Hey",
            "end flush",
        ],
        app.log()
    );
}

#[test]
fn testAnOutcomeThatCannotBeSentDoesNotLoseTheOtherOutcomesOfItsBatch() {
    let outcome = run_task_with(
        &App::default(),
        &DEFAULTS,
        vec![
            request(1, envelope(dummy_message("Hey"), vec![unsendable_stamp()])),
            request(2, dummy("Bob")),
        ],
    );
    assert_eq!(vec!["Deferred", "Handled", "exception"], outcome.types());
    let handled = outcome.handled(1);
    assert_eq!(2, handled.request_id);
    assert!(handled.error.is_none());
    assert_eq!(Some(Value::Int(2)), result(&handled.envelope));
}

#[test]
fn testAFailedDispatchKeepsTheStampsThatItAdded() {
    let outcome = run_task_with(
        &App::default(),
        &DEFAULTS,
        vec![request(
            1,
            envelope(
                second_message(),
                vec![Arc::new(ReceivedStamp::new("async")), connect_stamp()],
            ),
        )],
    );
    let handled = outcome.handled(0);
    assert!(outcome.has_handler_failure(0));
    let failed = envelope_of(handled.error.as_ref().unwrap()).unwrap();

    for envelope in [&handled.envelope, &failed] {
        assert_eq!(
            vec![(Value::from("second"), "Closure@succeeds".to_owned())],
            handled_by(envelope)
        );
        assert_eq!(Some("default.bus"), bus_name(envelope));
        assert_eq!(
            "async",
            envelope
                .last_of::<ReceivedStamp>(ReceivedStamp::CLASS)
                .unwrap()
                .get_transport_name()
        );
        assert!(envelope.last(ConnectionStamp::CLASS).is_none());
        assert!(envelope.last(AckStamp::CLASS).is_none());
    }
}

/// The results and the handler names of the `HandledStamp`s.
fn handled_by(envelope: &Envelope) -> Vec<(Value, String)> {
    envelope
        .all_of(HandledStamp::CLASS)
        .iter()
        .filter_map(stamp_as::<HandledStamp>)
        .map(|stamp| {
            (
                stamp.get_result().clone(),
                stamp.get_handler_name().to_owned(),
            )
        })
        .collect()
}

fn bus_name(envelope: &Envelope) -> Option<&'static str> {
    envelope
        .last_of::<HandledByBusStamp>(HandledByBusStamp::CLASS)
        .map(|stamp| stamp.0)
}

#[test]
fn testAFailedDelayedMessageKeepsOnlyTheHandlersOfEarlierAttempts() {
    let earlier: Stamp = Arc::new(HandledStamp::new(Value::from("one"), "earlier"));

    let outcome = run_task_with(
        &App::default(),
        &DEFAULTS,
        vec![request(
            1,
            envelope(
                Arc::new(Plain(UNION_TYPE_TWO_MESSAGE)),
                vec![Arc::clone(&earlier)],
            ),
        )],
    );

    let handled = outcome.handled(0);
    let error = handled.error.as_ref().unwrap();
    assert!(downcast::<DelayedMessageHandlingException>(error).is_some());
    let stamps = handled.envelope.all_of(HandledStamp::CLASS);
    assert_eq!(1, stamps.len());
    assert!(Arc::ptr_eq(&earlier, &stamps[0]));
    assert_eq!(Some("default.bus"), bus_name(&handled.envelope));
}
