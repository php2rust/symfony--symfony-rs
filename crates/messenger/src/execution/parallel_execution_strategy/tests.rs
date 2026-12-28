//! The strategy with the channels of a test in place of its workers.
//!
//! Upstream: symfony/messenger Tests/Execution/ParallelExecutionStrategyTest.php

#![allow(
    non_snake_case,
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the names of the upstream tests"
)]

mod keepalive;

use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Value};

use super::*;
use crate::exception::{
    ExceptionClass, HandlerFailedException, MessengerException, WrappedExceptions, downcast, thrown,
};
use crate::execution::message::DeferredEnvelopeMessage;

const DUMMY_MESSAGE: &str = "Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyMessage";
const CHILD_DUMMY_MESSAGE: &str =
    "Symfony\\Component\\Messenger\\Tests\\Fixtures\\ChildDummyMessage";
const SECOND_MESSAGE: &str = "Symfony\\Component\\Messenger\\Tests\\Fixtures\\SecondMessage";

fn envelope_of(class: &'static str, text: &str) -> Envelope {
    let mut properties = PhpArray::new();
    properties.insert("message", Value::from(text));
    let message: Object = Arc::new(GenericObject::new(class, properties));
    Envelope::new(message, Vec::new())
}

fn dummy(text: &str) -> Envelope {
    envelope_of(DUMMY_MESSAGE, text)
}

fn second() -> Envelope {
    envelope_of(SECOND_MESSAGE, "")
}

fn text_of(envelope: &Envelope) -> String {
    match envelope
        .get_message()
        .properties()
        .get(&Key::from("message"))
    {
        Some(Value::String(text)) => text.to_string(),
        other => panic!("a message with a text, got {other:?}"),
    }
}

/// `$expected === $actual` for an envelope that the strategy passed on.
fn is_same(expected: &Envelope, actual: &Envelope) -> bool {
    Arc::ptr_eq(expected.get_message(), actual.get_message())
        && expected.all().len() == actual.all().len()
}

fn deferred(request_id: u64) -> ChannelEvent {
    ChannelEvent::Response(WorkerResponse::Deferred(DeferredEnvelopeMessage {
        request_id,
    }))
}

fn handled(request_id: u64, envelope: &Envelope) -> ChannelEvent {
    failed(request_id, envelope, None)
}

fn failed(request_id: u64, envelope: &Envelope, error: Option<Throwable>) -> ChannelEvent {
    ChannelEvent::Response(WorkerResponse::Handled(HandledEnvelopeMessage {
        request_id,
        envelope: envelope.clone(),
        error,
    }))
}

fn flushed(force: Force) -> ChannelEvent {
    ChannelEvent::Response(WorkerResponse::Flushed(FlushBatchHandlersMessage { force }))
}

/// `null`: the worker exits.
fn stopped() -> ChannelEvent {
    ChannelEvent::Response(WorkerResponse::Stopped)
}

/// `new ChannelException('Channel source closed unexpectedly')`.
fn closed() -> ChannelEvent {
    ChannelEvent::Closed(channel_exception("Channel source closed unexpectedly"))
}

/// `createFakeChannel($responses, $flushResponses)`.
struct FakeChannel {
    id: ChannelId,
    inbox: Arc<Inbox>,
    sent: Mutex<Vec<WorkerRequest>>,
    flush_responses: Mutex<Vec<ChannelEvent>>,
    send_failure: Mutex<Option<Throwable>>,
}

impl Channel for FakeChannel {
    fn send(&self, request: Option<WorkerRequest>) -> Result<()> {
        if let Some(failure) = &*lock(&self.send_failure) {
            return Err(Arc::clone(failure));
        }
        let Some(request) = request else {
            return Ok(());
        };
        let is_flush = matches!(request, WorkerRequest::Flush(_));
        lock(&self.sent).push(request);
        if is_flush {
            let responses = std::mem::take(&mut *lock(&self.flush_responses));
            for response in responses {
                self.push(response);
            }
        }
        Ok(())
    }
}

impl FakeChannel {
    fn push(&self, event: ChannelEvent) {
        self.inbox.push(self.id, event);
    }

    fn sent(&self) -> Vec<WorkerRequest> {
        lock(&self.sent).clone()
    }

    fn sent_count(&self) -> usize {
        lock(&self.sent).len()
    }

    fn respond_to_flush(&self, responses: Vec<ChannelEvent>) {
        *lock(&self.flush_responses) = responses;
    }

    /// The `force` of a request that has to be a flush.
    fn sent_force(&self, at: usize) -> Force {
        match &lock(&self.sent)[at] {
            WorkerRequest::Flush(message) => message.force,
            WorkerRequest::Dispatch(_) => panic!("a flush"),
        }
    }

    /// The request that has to be a message.
    fn dispatched(&self, at: usize) -> DispatchEnvelopeMessage {
        match &lock(&self.sent)[at] {
            WorkerRequest::Dispatch(message) => message.clone(),
            WorkerRequest::Flush(_) => panic!("a message"),
        }
    }

    fn assert_dispatched(&self, expected: &[&Envelope]) {
        assert_eq!(expected.len(), self.sent_count());
        for (at, envelope) in expected.iter().enumerate() {
            assert!(is_same(envelope, &self.dispatched(at).envelope), "{at}");
        }
    }
}

/// `[$envelope, $transportName, $error]`.
type HandledCall = (Envelope, String, Option<Throwable>);

/// `$calls`, filled by `createOnHandled()`.
#[derive(Clone, Default)]
struct Calls(Arc<Mutex<Vec<HandledCall>>>);

impl Calls {
    fn on_handled(&self) -> OnHandled {
        let calls = self.clone();
        OnHandled::Callable(Arc::new(move |envelope, transport_name, _, error| {
            lock(&calls.0).push((envelope, transport_name.to_owned(), error));
            Ok(())
        }))
    }

    /// `new MessageExecutionCallback($this->createOnHandled($calls), static function () {})`.
    fn callback(&self) -> OnHandled {
        let OnHandled::Callable(on_handled) = self.on_handled() else {
            unreachable!()
        };
        OnHandled::Callback(super::super::MessageExecutionCallback::new(
            on_handled,
            Arc::new(|_, _, _, _| {}),
        ))
    }

    fn all(&self) -> Vec<HandledCall> {
        lock(&self.0).clone()
    }

    fn count(&self) -> usize {
        lock(&self.0).len()
    }

    fn texts(&self) -> Vec<String> {
        lock(&self.0).iter().map(|call| text_of(&call.0)).collect()
    }
}

fn message_of(error: Option<&Throwable>) -> String {
    error.map_or_else(String::new, |e| e.message().to_string())
}

const STOPPED: &str = "The parallel worker stopped before returning a result.";

fn strategy_of(concurrency_limit: usize) -> ParallelExecutionStrategy {
    ParallelExecutionStrategy::new(
        Arc::new(|| Err(thrown("LogicException", "No worker has to be created."))),
        concurrency_limit,
        1,
        None,
        None,
    )
}

/// `createStrategy($channels, $concurrencyLimit)`, with the responses that
/// each channel has from the start.
fn create_strategy(
    responses: Vec<Vec<ChannelEvent>>,
    concurrency_limit: usize,
) -> (ParallelExecutionStrategy, Vec<Arc<FakeChannel>>) {
    let strategy = strategy_of(concurrency_limit);
    let mut channels = Vec::new();
    let mut state = strategy.state();
    for (id, responses) in (1..).zip(responses) {
        let channel = Arc::new(FakeChannel {
            id,
            inbox: Arc::clone(&strategy.inbox),
            sent: Mutex::default(),
            flush_responses: Mutex::default(),
            send_failure: Mutex::default(),
        });
        for response in responses {
            channel.push(response);
        }
        state.next_channel_id = id;
        state
            .channels
            .insert(id, Arc::clone(&channel) as Arc<dyn Channel>);
        channels.push(channel);
    }
    drop(state);
    (strategy, channels)
}

/// The strategy with one channel.
fn single(responses: Vec<ChannelEvent>) -> (ParallelExecutionStrategy, Arc<FakeChannel>) {
    let (strategy, mut channels) = create_strategy(vec![responses], 1);
    (strategy, channels.remove(0))
}

/// The strategy with two channels.
fn pair(
    first: Vec<ChannelEvent>,
    second: Vec<ChannelEvent>,
    concurrency_limit: usize,
) -> (
    ParallelExecutionStrategy,
    Arc<FakeChannel>,
    Arc<FakeChannel>,
) {
    let (strategy, mut channels) = create_strategy(vec![first, second], concurrency_limit);
    let second = channels.remove(1);
    (strategy, channels.remove(0), second)
}

/// The affinity key of a class that no bus and no transport stamped.
fn key(class: &str) -> String {
    format!("message.bus||{class}")
}

fn set_key_mode(strategy: &ParallelExecutionStrategy, class: &str, mode: KeyMode) {
    strategy.state().key_modes.insert(key(class), mode);
}

fn pin(strategy: &ParallelExecutionStrategy, class: &str, channel: &FakeChannel) {
    set_key_mode(strategy, class, KeyMode::Batching);
    strategy
        .state()
        .batching_key_affinities
        .set(&key(class), channel.id);
}

fn execute(strategy: &ParallelExecutionStrategy, envelope: &Envelope, calls: &Calls) {
    strategy
        .execute(envelope.clone(), "async", &calls.on_handled())
        .unwrap();
}

fn wait(strategy: &ParallelExecutionStrategy, calls: &Calls) -> bool {
    strategy.wait(&calls.on_handled(), None).unwrap()
}

fn flush(strategy: &ParallelExecutionStrategy, calls: &Calls, force: Force) -> bool {
    strategy.flush(&calls.on_handled(), force).unwrap()
}

/// `pushHandled($firstChannel, $secondChannel, $requestId, $envelope)`.
fn push_handled(channels: [&FakeChannel; 2], request_id: u64, envelope: &Envelope) {
    let channel = channels
        .into_iter()
        .find(|channel| {
            channel.sent().iter().any(|request| {
                matches!(request, WorkerRequest::Dispatch(message) if message.request_id == request_id)
            })
        })
        .unwrap_or_else(|| panic!("No channel was sent the request \"{request_id}\"."));
    channel.push(handled(request_id, envelope));
}

#[test]
fn testPublicPhaseCallbacksKeepTheirArity() {
    for method in ["wait", "flush"] {
        let envelope = dummy("Hello");
        let (strategy, channel) = single(vec![deferred(1)]);
        let initial = Calls::default();
        let calls = Calls::default();
        execute(&strategy, &envelope, &initial);
        channel.push(handled(1, &envelope));
        if method == "wait" {
            wait(&strategy, &calls);
        } else {
            flush(&strategy, &calls, Force::Bool(false));
        }

        assert_eq!(0, initial.count(), "{method}");
        assert_eq!(1, calls.count(), "{method}");
    }
}

#[test]
fn testInternalCompletionsFollowOutOfOrderRequests() {
    let envelope = dummy("Hello");
    let (strategy, channel) = single(vec![deferred(1)]);
    let (first, second, phase) = (Calls::default(), Calls::default(), Calls::default());
    for calls in [&first, &second] {
        strategy
            .execute(envelope.clone(), "async", &calls.callback())
            .unwrap();
    }
    let completion = phase.callback();
    channel.push(handled(2, &envelope));
    strategy.wait(&completion, None).unwrap();
    assert_eq!((0, 1), (first.count(), second.count()));
    channel.push(handled(1, &envelope));
    strategy.wait(&completion, None).unwrap();
    assert_eq!((1, 1), (first.count(), second.count()));
    assert_eq!(0, phase.count());
}

#[test]
fn testAProbeDoesNotPauseConsumptionOfOtherKeys() {
    let (strategy, probe_channel, channel) = pair(vec![], vec![], 2);
    let calls = Calls::default();

    execute(&strategy, &dummy("slow"), &calls);
    assert!(!strategy.should_pause_consumption());

    execute(&strategy, &second(), &calls);
    assert_eq!(0, calls.count());
    assert_eq!(1, probe_channel.sent_count());
    assert_eq!(1, channel.sent_count());
}

#[test]
fn testMessagesOfAProbedKeyAreHeldUntilItsProbeDefers() {
    let (strategy, probe_channel, channel) = pair(vec![], vec![], 2);
    let calls = Calls::default();
    execute(&strategy, &dummy("probe"), &calls);
    execute(&strategy, &dummy("sibling"), &calls);

    assert_eq!(0, calls.count());
    assert_eq!(1, probe_channel.sent_count());
    assert_eq!(0, channel.sent_count());

    probe_channel.push(deferred(1));

    assert!(wait(&strategy, &calls));
    assert_eq!(0, calls.count());
    assert_eq!(2, probe_channel.sent_count());
    assert_eq!(0, channel.sent_count());
    assert!(!strategy.should_pause_consumption());
}

#[test]
fn testHeldMessagesRunOnceAProbeCompletesWithoutBatching() {
    let (strategy, probe_channel, _channel) = pair(vec![], vec![], 2);
    let calls = Calls::default();
    let probe = dummy("probe");
    let sibling = dummy("sibling");
    execute(&strategy, &probe, &calls);
    execute(&strategy, &sibling, &calls);
    assert_eq!(0, calls.count());

    probe_channel.push(handled(1, &probe));
    assert!(wait(&strategy, &calls));
    assert_eq!(vec!["probe"], calls.texts());
    assert_eq!(2, probe_channel.sent_count());

    probe_channel.push(handled(2, &sibling));
    assert!(wait(&strategy, &calls));
    assert_eq!(vec!["probe", "sibling"], calls.texts());
}

#[test]
fn testHeldMessagesCountTowardsTheConcurrencyLimit() {
    let (strategy, probe_channel, channel) = pair(vec![], vec![], 2);
    let calls = Calls::default();
    let (probe, envelope_b, envelope_c) = (dummy("A"), dummy("B"), dummy("C"));
    for envelope in [&probe, &envelope_b, &envelope_c] {
        execute(&strategy, envelope, &calls);
    }
    assert!(strategy.should_pause_consumption());

    probe_channel.push(handled(1, &probe));
    assert!(wait(&strategy, &calls));
    // the held messages are dispatched once the probe completed: their workers are busy now
    assert!(strategy.should_pause_consumption());

    push_handled([&probe_channel, &channel], 2, &envelope_b);
    assert!(wait(&strategy, &calls));
    assert!(!strategy.should_pause_consumption());

    push_handled([&probe_channel, &channel], 3, &envelope_c);
    assert!(wait(&strategy, &calls));
    assert!(!strategy.should_pause_consumption());
    assert_eq!(3, calls.count());
}

#[test]
fn testFlushForceDoesNotStrandHeldMessages() {
    let probe = dummy("probe");
    let sibling = dummy("sibling");
    let (strategy, probe_channel, channel) = pair(vec![], vec![], 2);
    probe_channel.respond_to_flush(vec![handled(1, &probe)]);
    channel.respond_to_flush(vec![handled(2, &sibling)]);
    let calls = Calls::default();
    execute(&strategy, &probe, &calls);
    execute(&strategy, &sibling, &calls);
    assert_eq!(0, calls.count());

    assert!(flush(&strategy, &calls, Force::Bool(true)));
    assert_eq!(2, calls.count());
    assert!(!strategy.should_pause_consumption());
}

#[test]
fn testTheHeldMessagesOfAProbeWhoseWorkerFailedProbeAgain() {
    let (strategy, failing_channel, channel) = pair(vec![], vec![], 1);
    let calls = Calls::default();
    let (probe, sibling) = (dummy("probe"), dummy("sibling"));
    execute(&strategy, &probe, &calls);
    execute(&strategy, &sibling, &calls);
    assert_eq!(0, channel.sent_count());

    failing_channel.push(closed());
    assert!(wait(&strategy, &calls));

    let calls = calls.all();
    assert_eq!(1, calls.len());
    assert!(is_same(&probe, &calls[0].0));
    assert_eq!(STOPPED, message_of(calls[0].2.as_ref()));
    channel.assert_dispatched(&[&sibling]);
    assert!(strategy.should_pause_consumption());
}

#[test]
fn testShouldPauseConsumptionWhenAllWorkersAreBusy() {
    let strategy = strategy_of(2);
    strategy.state().busy_channels = BTreeSet::from([1, 2]);
    assert!(strategy.should_pause_consumption());
}

#[test]
fn testShouldNotPauseConsumptionWhileMoreWorkersCanBeCreated() {
    let strategy = strategy_of(2);
    strategy.state().busy_channels = BTreeSet::from([1]);
    assert!(!strategy.should_pause_consumption());
}

#[test]
fn testExecuteDispatchesTheEnvelopeToAWorkerAndProbesTheMessageKey() {
    let (strategy, channel) = single(vec![]);
    let envelope = dummy("Hello");
    let calls = Calls::default();
    execute(&strategy, &envelope, &calls);

    channel.assert_dispatched(&[&envelope]);
    assert_eq!(0, calls.count());
    assert!(strategy.should_pause_consumption());
}

/// `[$envelope->getMessage(), 'async', null] === $calls[0]`, the only call.
fn assert_handled_once(envelope: &Envelope, calls: &Calls) {
    let calls = calls.all();
    assert_eq!(1, calls.len());
    let (handled, transport_name, error) = &calls[0];
    assert!(Arc::ptr_eq(envelope.get_message(), handled.get_message()));
    assert_eq!("async", transport_name);
    assert!(error.is_none());
}

#[test]
fn testHandledResponseCompletesTheRequestAndReleasesTheWorker() {
    let envelope = dummy("Hello");
    let (strategy, _channel) = single(vec![handled(1, &envelope)]);
    let calls = Calls::default();
    execute(&strategy, &envelope, &calls);

    assert_handled_once(&envelope, &calls);
    assert!(!strategy.should_pause_consumption());
}

#[test]
fn testWaitReturnsOnceItsTimeoutElapses() {
    let envelope = dummy("Hello");
    let (strategy, _channel) = single(vec![]);
    let calls = Calls::default();
    execute(&strategy, &envelope, &calls);

    // no response ever arrives: a wait without the timeout would not return
    let start = Instant::now();
    assert!(!strategy.wait(&calls.on_handled(), Some(0.2)).unwrap());
    assert!(start.elapsed() >= Duration::from_millis(200));
    assert_eq!(0, calls.count());
}

#[test]
fn testDeferredResponseReleasesTheWorkerWhileKeepingTheRequestPending() {
    let (strategy, _channel) = single(vec![deferred(1)]);
    let calls = Calls::default();
    execute(&strategy, &dummy("Hello"), &calls);

    assert_eq!(0, calls.count());
    assert!(!strategy.should_pause_consumption());
}

#[test]
fn testDuplicateDeferredResponsesAreIgnored() {
    let (strategy, _channel) = single(vec![deferred(1), deferred(1)]);
    let calls = Calls::default();
    execute(&strategy, &dummy("Hello"), &calls);
    flush(&strategy, &calls, Force::Bool(false));

    assert_eq!(0, calls.count());
    assert!(!strategy.should_pause_consumption());
}

#[test]
fn testForcedFlushDeliversDeferredEnvelopes() {
    let envelope = dummy("Hello");
    let (strategy, channel) = single(vec![deferred(1)]);
    channel.respond_to_flush(vec![handled(1, &envelope)]);
    let calls = Calls::default();
    execute(&strategy, &envelope, &calls);
    assert_eq!(0, calls.count());

    assert!(flush(&strategy, &calls, Force::Bool(true)));
    assert_eq!(Force::Bool(true), channel.sent_force(1));
    assert_handled_once(&envelope, &calls);
    assert!(!strategy.should_pause_consumption());
}

#[test]
fn testFlushSkipsTheWorkersThatAreInsideAHandler() {
    let first = dummy("A");
    let second = second();
    // the first worker runs a handler and does not answer: it is not reading its channel either, so it only answers once a flush reaches it
    let (strategy, busy, batching) = pair(vec![], vec![deferred(2)], 2);
    busy.respond_to_flush(vec![handled(1, &first)]);
    batching.respond_to_flush(vec![handled(2, &second)]);
    set_key_mode(&strategy, SECOND_MESSAGE, KeyMode::Batching);
    let calls = Calls::default();
    execute(&strategy, &first, &calls);
    execute(&strategy, &second, &calls);
    assert_eq!(1, busy.sent_count());
    assert_eq!(1, batching.sent_count());

    assert!(flush(&strategy, &calls, Force::After(30.0)));
    assert_eq!(1, busy.sent_count());
    assert_eq!(2, batching.sent_count());
    assert_eq!(Force::After(30.0), batching.sent_force(1));
    assert_handled_once(&second, &calls);

    assert!(flush(&strategy, &calls, Force::Bool(true)));
    assert_eq!(2, busy.sent_count());
    assert_eq!(Force::Bool(true), busy.sent_force(1));
    assert_eq!(2, calls.count());
    assert!(!strategy.should_pause_consumption());
}

#[test]
fn testFlushSkipsTheWorkersThatDidNotAnswerThePreviousFlush() {
    let envelope = dummy("Hello");
    let (strategy, channel) = single(vec![deferred(1)]);
    let calls = Calls::default();
    execute(&strategy, &envelope, &calls);

    assert!(!flush(&strategy, &calls, Force::Bool(false)));
    assert!(!flush(&strategy, &calls, Force::After(30.0)));
    assert_eq!(2, channel.sent_count());
    assert_eq!(Force::Bool(false), channel.sent_force(1));

    channel.push(flushed(Force::Bool(false)));
    assert!(!flush(&strategy, &calls, Force::After(30.0)));
    assert_eq!(3, channel.sent_count());
    assert_eq!(Force::After(30.0), channel.sent_force(2));

    channel.respond_to_flush(vec![handled(1, &envelope)]);
    assert!(flush(&strategy, &calls, Force::Bool(true)));
    assert_eq!(4, channel.sent_count());
    assert_eq!(Force::Bool(true), channel.sent_force(3));
    assert_eq!(1, calls.count());
    assert!(!strategy.should_pause_consumption());
}

#[test]
fn testMessagesAvoidTheWorkersThatDidNotAnswerAFlush() {
    let (strategy, flushing, idle) = pair(vec![deferred(1)], vec![], 2);
    set_key_mode(&strategy, SECOND_MESSAGE, KeyMode::Batching);
    set_key_mode(&strategy, DUMMY_MESSAGE, KeyMode::NonBatching);
    let calls = Calls::default();
    execute(&strategy, &second(), &calls);
    assert!(!flush(&strategy, &calls, Force::Bool(false)));
    assert_eq!(2, flushing.sent_count());

    let envelope = dummy("Hello");
    execute(&strategy, &envelope, &calls);
    assert_eq!(2, flushing.sent_count());
    idle.assert_dispatched(&[&envelope]);
    assert_eq!(0, calls.count());
}

#[test]
fn testMessagesOfABatchingKeyWaitWhileTheirWorkerIsBusy() {
    let (strategy, channel, idle) = pair(vec![], vec![], 2);
    pin(&strategy, SECOND_MESSAGE, &channel);
    let calls = Calls::default();
    let (first, next, third) = (second(), second(), second());
    execute(&strategy, &first, &calls);
    execute(&strategy, &next, &calls);
    assert_eq!(1, channel.sent_count());
    assert!(strategy.should_pause_consumption());

    channel.push(deferred(1));
    assert!(wait(&strategy, &calls));
    channel.assert_dispatched(&[&first, &next]);
    assert!(!strategy.should_pause_consumption());

    execute(&strategy, &third, &calls);
    assert_eq!(2, channel.sent_count());

    channel.respond_to_flush(vec![
        handled(1, &first),
        handled(2, &next),
        handled(3, &third),
    ]);
    assert!(flush(&strategy, &calls, Force::Bool(true)));
    let calls = calls.all();
    assert_eq!(3, calls.len());
    for (expected, call) in [&first, &next, &third].into_iter().zip(&calls) {
        assert!(Arc::ptr_eq(expected.get_message(), call.0.get_message()));
    }
    assert_eq!(0, idle.sent_count());
    assert!(!strategy.should_pause_consumption());
}

#[test]
fn testTheMessagesThatWaitForAFailedWorkerGoToAnotherWorker() {
    let (strategy, failing, channel) = pair(vec![], vec![], 1);
    pin(&strategy, SECOND_MESSAGE, &failing);
    let calls = Calls::default();
    let (first, next) = (second(), second());
    execute(&strategy, &first, &calls);
    execute(&strategy, &next, &calls);
    assert_eq!(1, failing.sent_count());

    failing.push(closed());
    assert!(wait(&strategy, &calls));
    let calls = calls.all();
    assert_eq!(1, calls.len());
    assert!(is_same(&first, &calls[0].0));
    assert_eq!(STOPPED, message_of(calls[0].2.as_ref()));
    channel.assert_dispatched(&[&next]);
}

#[test]
fn testTheMessagesThatWaitForAnExitingWorkerGoToAnotherWorkerAfterTheOnesItDidNotRead() {
    let (strategy, exiting, channel) = pair(vec![], vec![], 1);
    pin(&strategy, SECOND_MESSAGE, &exiting);
    let calls = Calls::default();
    let (first, next, third) = (second(), second(), second());
    for envelope in [&first, &next, &third] {
        execute(&strategy, envelope, &calls);
    }
    assert_eq!(1, exiting.sent_count());

    exiting.push(handled(1, &first));
    assert!(wait(&strategy, &calls));
    exiting.assert_dispatched(&[&first, &next]);

    exiting.push(stopped());
    assert!(!strategy.wait(&calls.on_handled(), Some(0.2)).unwrap());
    assert_eq!(1, calls.count());
    channel.assert_dispatched(&[&next]);

    channel.push(deferred(channel.dispatched(0).request_id));
    assert!(wait(&strategy, &calls));
    channel.assert_dispatched(&[&next, &third]);
}

#[test]
fn testAForcedFlushCompletesTheMessagesThatAnExitingWorkerDidNotRead() {
    let (first, next) = (dummy("A"), dummy("B"));
    let (strategy, exiting, channel) = pair(vec![], vec![deferred(3)], 1);
    exiting.respond_to_flush(vec![handled(1, &first), stopped()]);
    channel.respond_to_flush(vec![handled(3, &next)]);
    pin(&strategy, DUMMY_MESSAGE, &exiting);
    let calls = Calls::default();
    execute(&strategy, &first, &calls);
    execute(&strategy, &next, &calls);

    // ends the test if the forced flush never reaches the second worker
    let stuck = Arc::clone(&channel);
    let (done, is_done) = mpsc::channel::<()>();
    let guard = std::thread::spawn(move || {
        if is_done.recv_timeout(Duration::from_secs(10)) == Err(mpsc::RecvTimeoutError::Timeout) {
            stuck.push(ChannelEvent::Closed(channel_exception(
                "The forced flush never reached this worker.",
            )));
        }
    });
    let is_handled = flush(&strategy, &calls, Force::Bool(true));
    drop(done);
    guard.join().unwrap();

    assert!(is_handled);
    assert_eq!(vec!["A", "B"], calls.texts());
    assert!(calls.all().iter().all(|call| call.2.is_none()));
    assert_eq!(Force::Bool(true), channel.sent_force(1));
}

#[test]
fn testHandlerErrorsAreRebuiltAroundTheLocalEnvelope() {
    let envelope = dummy("Hello");
    let remote_error = HandlerFailedException::new(
        envelope.clone(),
        vec![(Key::from("handler"), thrown("RuntimeException", "boom"))],
    )
    .into_throwable();
    let (strategy, _channel) = single(vec![failed(1, &envelope, Some(Arc::clone(&remote_error)))]);
    let calls = Calls::default();
    execute(&strategy, &envelope, &calls);

    let calls = calls.all();
    assert_eq!(1, calls.len());
    let (handled_envelope, transport_name, error) = &calls[0];
    assert_eq!("async", transport_name);
    assert!(Arc::ptr_eq(
        envelope.get_message(),
        handled_envelope.get_message()
    ));
    let error = error.as_ref().unwrap();
    assert!(!Arc::ptr_eq(&remote_error, error));
    let wrapped = downcast::<HandlerFailedException>(error)
        .unwrap()
        .get_wrapped_exceptions(None, false);
    assert_eq!(1, wrapped.len());
    assert_eq!(Key::from("handler"), wrapped[0].0);
    assert_eq!("boom", message_of(Some(&wrapped[0].1)));
}

#[test]
fn testAFailedWorkerFailsItsPendingRequests() {
    let envelope = dummy("Hello");
    let (strategy, _channel) = single(vec![ChannelEvent::Closed(thrown(
        "RuntimeException",
        "worker crashed",
    ))]);
    let calls = Calls::default();
    execute(&strategy, &envelope, &calls);

    let calls = calls.all();
    assert_eq!(1, calls.len());
    let (failed_envelope, transport_name, error) = &calls[0];
    assert!(is_same(&envelope, failed_envelope));
    assert_eq!("async", transport_name);
    let error = error.as_ref().unwrap();
    assert!(error.is_a("RuntimeException"));
    assert_eq!(STOPPED, message_of(Some(error)));
    assert_eq!("worker crashed", message_of(error.previous().as_ref()));
    assert!(!strategy.should_pause_consumption());
}

#[test]
fn testTheMessagesThatAnExitingWorkerDidNotReadAreSentToAnotherWorker() {
    let (strategy, _exiting, channel) = pair(vec![stopped()], vec![], 1);
    let calls = Calls::default();
    let envelope = dummy("Hello");
    execute(&strategy, &envelope, &calls);
    assert_eq!(0, calls.count());
    channel.assert_dispatched(&[&envelope]);

    channel.push(handled(channel.dispatched(0).request_id, &envelope));
    assert!(wait(&strategy, &calls));
    assert_handled_once(&envelope, &calls);
    assert!(!strategy.should_pause_consumption());
}

fn set_task_failure(strategy: &ParallelExecutionStrategy, channel: &FakeChannel, message: &str) {
    lock(&strategy.inbox.content)
        .task_failures
        .push((channel.id, thrown("RuntimeException", message)));
}

#[test]
fn testAWorkerWhoseTaskFailedIsReplacedOnceItsRequestsAreSettled() {
    let (strategy, failed_channel, channel) = pair(vec![deferred(1)], vec![], 1);
    let calls = Calls::default();
    let (envelope_b, envelope_c) = (dummy("B"), dummy("C"));
    execute(&strategy, &dummy("A"), &calls);
    execute(&strategy, &envelope_b, &calls);
    failed_channel.push(handled(2, &envelope_b));
    failed_channel.push(closed());
    set_task_failure(&strategy, &failed_channel, "Reset failed.");
    execute(&strategy, &envelope_c, &calls);

    assert_eq!(vec!["B", "A"], calls.texts());
    let calls = calls.all();
    assert!(calls[0].2.is_none());
    let error = calls[1].2.as_ref().unwrap();
    assert_eq!(STOPPED, message_of(Some(error)));
    assert_eq!("Reset failed.", message_of(error.previous().as_ref()));
    channel.assert_dispatched(&[&envelope_c]);
}

#[test]
fn testTheMessagesThatAWorkerWhoseTaskFailedDidNotReadAreSentToAnotherWorker() {
    let (strategy, channels) = create_strategy(vec![vec![], vec![], vec![]], 1);
    let [stopped_channel, crashed_channel, channel] = channels.as_slice() else {
        unreachable!()
    };
    let calls = Calls::default();
    let (envelope_a, envelope_b, envelope_c) = (dummy("A"), dummy("B"), dummy("C"));
    execute(&strategy, &envelope_a, &calls);
    execute(&strategy, &envelope_c, &calls);
    stopped_channel.push(stopped());
    crashed_channel.push(closed());
    set_task_failure(&strategy, stopped_channel, "Reset failed.");
    set_task_failure(&strategy, crashed_channel, "Crashed.");
    execute(&strategy, &envelope_b, &calls);

    // the message that the stopped worker did not read probes again on another worker, and the messages of its key wait for it: the crashed worker had nothing left to settle
    assert_eq!(0, calls.count());
    channel.assert_dispatched(&[&envelope_a]);

    channel.push(handled(2, &envelope_a));
    assert!(wait(&strategy, &calls));
    assert_eq!(vec!["A"], calls.texts());
    channel.assert_dispatched(&[&envelope_a, &envelope_c, &envelope_b]);
}

/// `[$message, $error?->getMessage()]` of each call.
type Outcomes = Arc<Mutex<Vec<(String, Option<String>)>>>;

/// Records the outcomes, and throws `message` for the message "A" (only
/// when it was handled, if `only_handled`).
fn failing_to_settle(outcomes: &Outcomes, message: &'static str, only_handled: bool) -> OnHandled {
    let outcomes = Arc::clone(outcomes);
    OnHandled::Callable(Arc::new(move |envelope, _, _, error| {
        let text = text_of(&envelope);
        let fails = text == "A" && (error.is_none() || !only_handled);
        lock(&outcomes).push((text, error.map(|e| e.message().to_string())));
        if fails {
            return Err(MessengerException::new(ExceptionClass::Transport, message).into());
        }
        Ok(())
    }))
}

#[test]
fn testAFailureToSettleAnotherMessageIsNotChargedToTheDispatchedOne() {
    let (strategy, busy_channel, idle_channel) = pair(vec![], vec![], 2);
    set_key_mode(&strategy, DUMMY_MESSAGE, KeyMode::NonBatching);
    let outcomes = Outcomes::default();
    let on_handled = failing_to_settle(&outcomes, "Could not acknowledge the message.", true);
    let (envelope_a, envelope_b) = (dummy("A"), dummy("B"));
    strategy
        .execute(envelope_a.clone(), "async", &on_handled)
        .unwrap();
    busy_channel.push(handled(1, &envelope_a));

    let e = strategy
        .execute(envelope_b.clone(), "async", &on_handled)
        .unwrap_err();
    assert_eq!("Could not acknowledge the message.", message_of(Some(&e)));
    assert_eq!(vec![("A".to_owned(), None)], *lock(&outcomes));
    idle_channel.assert_dispatched(&[&envelope_b]);

    idle_channel.push(handled(2, &envelope_b));
    assert!(strategy.wait(&on_handled, None).unwrap());
    assert_eq!(
        vec![("A".to_owned(), None), ("B".to_owned(), None)],
        *lock(&outcomes)
    );
}

#[test]
fn testAFailureToSettleTheRequestsOfADeadWorkerIsNotChargedToTheDispatchedOne() {
    let (strategy, dead_channel, _busy_channel) = pair(vec![], vec![], 2);
    set_key_mode(&strategy, DUMMY_MESSAGE, KeyMode::NonBatching);
    let outcomes = Outcomes::default();
    let on_handled = failing_to_settle(&outcomes, "Could not reject the message.", false);
    for text in ["A", "C"] {
        strategy.execute(dummy(text), "async", &on_handled).unwrap();
    }
    *lock(&dead_channel.send_failure) = Some(channel_exception("The worker died."));

    let e = strategy
        .execute(dummy("B"), "async", &on_handled)
        .unwrap_err();
    assert_eq!("Could not reject the message.", message_of(Some(&e)));
    assert_eq!(
        vec![("A".to_owned(), Some(STOPPED.to_owned()))],
        *lock(&outcomes)
    );
}

#[test]
fn testHandledResponseReportsTheRequestsOwnTransport() {
    let (strategy, channel) = single(vec![deferred(1)]);
    let calls = Calls::default();
    strategy
        .execute(dummy("A"), "transport_a", &calls.on_handled())
        .unwrap();
    assert_eq!(0, calls.count());

    let envelope_b = second();
    channel.push(handled(2, &envelope_b));
    strategy
        .execute(envelope_b, "transport_b", &calls.on_handled())
        .unwrap();
    let calls = calls.all();
    assert_eq!(1, calls.len());
    assert_eq!("transport_b", calls[0].1);
}

#[test]
fn testDeferredResponseKeepsTheChannelBusyWhileAnotherDispatchIsInFlight() {
    let (strategy, channel) = single(vec![deferred(1)]);
    set_key_mode(&strategy, SECOND_MESSAGE, KeyMode::NonBatching);
    set_key_mode(&strategy, CHILD_DUMMY_MESSAGE, KeyMode::NonBatching);
    let calls = Calls::default();
    execute(&strategy, &dummy("A"), &calls);
    assert!(!strategy.should_pause_consumption());

    execute(&strategy, &second(), &calls);
    assert!(strategy.should_pause_consumption());

    channel.push(deferred(3));
    execute(&strategy, &envelope_of(CHILD_DUMMY_MESSAGE, "C"), &calls);
    assert_eq!(0, calls.count());
    assert!(strategy.should_pause_consumption());
}

#[test]
fn testHandledEnvelopeKeepsTheOriginalMessageIdentity() {
    let envelope = dummy("Hello");
    let remote_envelope = dummy("Hello").with_stamp(BusNameStamp::new("the-bus"));
    let (strategy, _channel) = single(vec![handled(1, &remote_envelope)]);
    let calls = Calls::default();
    execute(&strategy, &envelope, &calls);

    let calls = calls.all();
    assert_eq!(1, calls.len());
    assert!(Arc::ptr_eq(
        envelope.get_message(),
        calls[0].0.get_message()
    ));
    assert_eq!(
        "the-bus",
        calls[0]
            .0
            .last_of::<BusNameStamp>(BusNameStamp::CLASS)
            .unwrap()
            .get_bus_name()
    );
}

#[test]
fn testWaitSkipsStaleResponses() {
    let envelope = dummy("Hello");
    let (strategy, channel) = single(vec![]);
    let calls = Calls::default();
    execute(&strategy, &envelope, &calls);
    channel.push(handled(999, &envelope));
    channel.push(handled(1, &envelope));

    assert!(wait(&strategy, &calls));
    assert_eq!(1, calls.count());
    assert!(!strategy.should_pause_consumption());
}

#[test]
fn testBatchingMessagesKeepTheirWorkerAffinity() {
    let (strategy, channel_a, channel_b) = pair(vec![deferred(1)], vec![], 2);
    let calls = Calls::default();
    execute(&strategy, &dummy("First"), &calls);
    execute(&strategy, &dummy("Second"), &calls);

    assert_eq!(2, channel_a.sent_count());
    assert_eq!(0, channel_b.sent_count());
}
