//! Upstream: symfony/messenger Tests/Transport/Sync/SyncTransportTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use php2rs_compatibility_tools::value::{Object, PhpArray, Value, php_array};
use php2rs_rustfony_messenger::event::{SyncMessageFailedEvent, SyncMessageRetryingEvent};
use php2rs_rustfony_messenger::exception::{
    DelayedMessageHandlingException, ExceptionClass, HandlerFailedException, MessengerException,
    Result, Throwable, WrappedExceptions as _, downcast, thrown,
};
use php2rs_rustfony_messenger::handler::HandlerDescriptor;
use php2rs_rustfony_messenger::middleware::{
    DispatchAfterCurrentBusMiddleware, Middleware, SendMessageMiddleware,
};
use php2rs_rustfony_messenger::retry::{MultiplierRetryStrategy, RetryStrategyInterface};
use php2rs_rustfony_messenger::stamp::{
    BusNameStamp, DelayStamp, DispatchAfterCurrentBusStamp, DispatchOnFailureStamp,
    ErrorDetailsStamp, FailedMessageStamp, HandledStamp, OutboxStamp, ReceivedStamp,
    RedeliveryStamp, RedispatchStamp, SentStamp, SentToFailureTransportStamp, Stamp,
    TransportMessageIdStamp, TrustStamp, stamp, stamp_as,
};
use php2rs_rustfony_messenger::transport::in_memory::InMemoryTransport;
use php2rs_rustfony_messenger::transport::outbox_sender::OutboxSender;
use php2rs_rustfony_messenger::transport::sender::{Sender, SenderInterface as _, SendersLocator};
use php2rs_rustfony_messenger::transport::serialization::{
    PhpSerializer, SerializerInterface as _, SigningSerializer,
};
use php2rs_rustfony_messenger::transport::sync::SyncTransport;
use php2rs_rustfony_messenger::{Envelope, MessageBus, MessageBusInterface};
use psr_log::LogLevel;
use rstest::rstest;
use symfony_event_dispatcher_contracts::{
    EventDispatcherInterface, EventObject, Throwable as DispatcherError,
};

use crate::harness::LateBus;
use crate::php_serializer_test::load_fixtures;
use crate::support::{
    CallbackMiddleware, DUMMY_MESSAGE, LateSenders, RecordingLogger, RecordingMiddleware,
    SECOND_MESSAGE, THIRD_MESSAGE, dummy_message, enveloped, handle_middleware, logged,
    logged_exception, no_op_handler, same_stamp, second_message, senders_map, std_class,
    third_message, throwing_handler,
};

/// `createMock(MessageBusInterface::class)` with `dispatch` called once
/// with an envelope, `willReturnArgument(0)`.
#[derive(Default)]
struct EchoBus {
    calls: Mutex<Vec<Object>>,
}

impl MessageBusInterface for EchoBus {
    fn dispatch(&self, message: Object, stamps: Vec<Stamp>) -> Result<Envelope> {
        assert_eq!(Envelope::CLASS, message.class());
        self.calls.lock().unwrap().push(Arc::clone(&message));
        Ok(Envelope::wrap(message, stamps))
    }
}

#[test]
fn testSend() {
    let bus = Arc::new(EchoBus::default());
    let message = std_class();
    let envelope = Envelope::new(Arc::clone(&message), Vec::new());
    let transport = SyncTransport::new(Arc::clone(&bus) as Arc<dyn MessageBusInterface>);
    let envelope = transport.send(envelope).unwrap();

    assert_eq!(1, bus.calls.lock().unwrap().len());
    assert!(Arc::ptr_eq(&message, envelope.get_message()));
    assert!(envelope.last(ReceivedStamp::CLASS).is_some());
}

/// The number of calls of a handler.
type Calls = Arc<AtomicUsize>;

/// A handler that counts its calls and throws `$exception($call)` as long
/// as there is one.
fn counting(
    calls: &Calls,
    exception: impl Fn(usize) -> Option<Throwable> + Send + Sync + 'static,
) -> HandlerDescriptor {
    named(calls, PhpArray::new(), exception)
}

fn named(
    calls: &Calls,
    options: PhpArray,
    exception: impl Fn(usize) -> Option<Throwable> + Send + Sync + 'static,
) -> HandlerDescriptor {
    let calls = Arc::clone(calls);
    HandlerDescriptor::closure(
        move |_| {
            let call = calls.fetch_add(1, Ordering::SeqCst) + 1;
            exception(call).map_or(Ok(Value::Null), Err)
        },
        options,
    )
}

fn count(calls: &Calls) -> usize {
    calls.load(Ordering::SeqCst)
}

/// `new \RuntimeException('Attempt '.$call)`.
fn attempt(call: usize) -> Throwable {
    thrown("RuntimeException", format!("Attempt {call}"))
}

fn no() -> Throwable {
    thrown("RuntimeException", "no!")
}

fn recoverable(force_retry: bool) -> Throwable {
    let class = ExceptionClass::RecoverableMessageHandling {
        retry_delay: None,
        force_retry,
    };
    MessengerException::new(class, "retry").into()
}

fn unrecoverable() -> Throwable {
    MessengerException::new(ExceptionClass::UnrecoverableMessageHandling, "stop").into()
}

/// `new MultiplierRetryStrategy($maxRetries)`.
fn retries(max_retries: i64) -> Arc<MultiplierRetryStrategy> {
    Arc::new(MultiplierRetryStrategy::new(max_retries, 1000, 1.0, 0, 0.1).unwrap())
}

/// `createBus(...$handlers)`.
fn create_bus(handlers: Vec<HandlerDescriptor>) -> Arc<MessageBus> {
    Arc::new(MessageBus::new(vec![handle_middleware(vec![(
        DUMMY_MESSAGE,
        handlers,
    )])]))
}

/// The same with a `RecordingMiddleware`.
fn create_recording_bus(handler: HandlerDescriptor) -> (Arc<MessageBus>, Arc<RecordingMiddleware>) {
    let recorder = Arc::new(RecordingMiddleware::default());
    let bus = MessageBus::new(vec![
        Arc::clone(&recorder) as Middleware,
        handle_middleware(vec![(DUMMY_MESSAGE, vec![handler])]),
    ]);
    (Arc::new(bus), recorder)
}

fn in_memory() -> Arc<InMemoryTransport> {
    Arc::new(InMemoryTransport::new(None, None))
}

fn hey(stamps: Vec<Stamp>) -> Envelope {
    Envelope::new(dummy_message("Hey"), stamps)
}

/// `new SentStamp(SyncTransport::class, 'my_sync')`.
fn my_sync() -> Stamp {
    stamp(SentStamp::new(
        SyncTransport::CLASS,
        Some("my_sync".to_owned()),
    ))
}

fn received(transport: &str) -> Stamp {
    stamp(ReceivedStamp::new(transport))
}

fn trusted() -> Stamp {
    stamp(TrustStamp::trusted())
}

fn untrusted() -> Stamp {
    stamp(TrustStamp::untrusted())
}

fn is_trusted(envelope: &Envelope) -> Option<bool> {
    let trust = envelope.last_of::<TrustStamp>(TrustStamp::CLASS);
    trust.map(|stamp| stamp.is_trusted())
}

fn transport_name(envelope: &Envelope) -> Option<String> {
    let received = envelope.last_of::<ReceivedStamp>(ReceivedStamp::CLASS);
    received.map(|stamp| stamp.get_transport_name().to_owned())
}

fn original_receiver_name(envelope: &Envelope) -> Option<String> {
    envelope
        .last_of::<SentToFailureTransportStamp>(SentToFailureTransportStamp::CLASS)
        .map(|stamp| stamp.get_original_receiver_name().to_owned())
}

fn error_details(envelope: &Envelope) -> ErrorDetailsStamp {
    envelope
        .last_of::<ErrorDetailsStamp>(ErrorDetailsStamp::CLASS)
        .expect("an ErrorDetailsStamp")
}

/// `getRetryCounts($envelope)`.
fn retry_counts(envelope: &Envelope) -> Vec<i64> {
    envelope
        .all_of(RedeliveryStamp::CLASS)
        .iter()
        .filter_map(stamp_as::<RedeliveryStamp>)
        .map(RedeliveryStamp::get_retry_count)
        .collect()
}

/// The `HandlerFailedException` that `send()` throws.
fn send_failing(transport: &SyncTransport, envelope: Envelope) -> Throwable {
    let error = transport
        .send(envelope)
        .expect_err("An exception should have been thrown.");
    assert_eq!(HandlerFailedException::CLASS, error.class());
    error
}

fn failed(error: &Throwable) -> &HandlerFailedException {
    downcast::<HandlerFailedException>(error).unwrap()
}

/// `$e->getPrevious()->getMessage()`.
fn previous_message(error: &Throwable) -> String {
    let (_, previous) = &failed(error).get_wrapped_exceptions(None, false)[0];
    previous.message().to_string_lossy().into_owned()
}

#[test]
fn testSendHandlesTheMessageOnce() {
    let calls = Calls::default();
    let transport = SyncTransport::new(create_bus(vec![counting(&calls, |_| None)]));

    let envelope = transport.send(hey(vec![])).unwrap();

    assert_eq!(1, count(&calls));
    assert_eq!(1, envelope.all_of(HandledStamp::CLASS).len());
    assert_eq!(1, envelope.all_of(ReceivedStamp::CLASS).len());
    assert_eq!(0, envelope.all_of(RedeliveryStamp::CLASS).len());
}

/// The transport whose handler throws `Attempt n` at each call.
fn always_failing(calls: &Calls) -> SyncTransport {
    SyncTransport::new(create_bus(vec![counting(calls, |call| {
        Some(attempt(call))
    })]))
}

#[test]
fn testSendRethrowsWithoutRetryStrategyNorFailureSender() {
    let calls = Calls::default();

    let error = send_failing(&always_failing(&calls), hey(vec![]));

    assert_eq!("Attempt 1", previous_message(&error));
    assert_eq!(1, count(&calls));
}

#[test]
fn testRetryableFailuresAreRetriedUntilTheHandlerSucceeds() {
    let calls = Calls::default();
    let (bus, recorder) =
        create_recording_bus(counting(&calls, |call| (call < 3).then(|| attempt(call))));
    let transport = SyncTransport::new(bus).with_retry_strategy(retries(3));

    let envelope = transport.send(hey(vec![my_sync()])).unwrap();

    assert_eq!(3, count(&calls));
    assert_eq!(1, envelope.all_of(HandledStamp::CLASS).len());
    assert_eq!(1, envelope.all_of(ReceivedStamp::CLASS).len());
    assert_eq!(vec![1, 2], retry_counts(&envelope));

    let envelopes = recorder.envelopes();
    assert_eq!(3, envelopes.len());
    for (attempt, envelope) in (0..).zip(&envelopes) {
        assert_eq!(1, envelope.all_of(ReceivedStamp::CLASS).len());
        assert_eq!(Some("my_sync"), transport_name(envelope).as_deref());
        assert_eq!(
            attempt,
            RedeliveryStamp::get_retry_count_from_envelope(envelope)
        );
    }
}

#[test]
fn testTheLastExceptionIsRethrownWhenTheStrategyGivesUp() {
    let calls = Calls::default();
    let transport = always_failing(&calls).with_retry_strategy(retries(2));

    let error = send_failing(&transport, hey(vec![]));

    assert_eq!("Attempt 3", previous_message(&error));
    assert_eq!(vec![1, 2], retry_counts(failed(&error).get_envelope()));
    assert_eq!(3, count(&calls));
}

#[test]
fn testTheRetryCountStartsFromTheEnvelope() {
    let calls = Calls::default();
    let transport = always_failing(&calls).with_retry_strategy(retries(3));

    let redelivered = stamp(RedeliveryStamp::new(2, None));
    let error = send_failing(&transport, hey(vec![redelivered]));

    assert_eq!(vec![2, 3], retry_counts(failed(&error).get_envelope()));
    assert_eq!(2, count(&calls));
}

/// `createMock(RetryStrategyInterface::class)` that is never asked.
struct NeverAsked;

impl RetryStrategyInterface for NeverAsked {
    fn is_retryable(&self, _message: &Envelope, _throwable: Option<&Throwable>) -> bool {
        panic!("isRetryable() must not be called");
    }

    fn get_waiting_time(&self, _message: &Envelope, _throwable: Option<&Throwable>) -> Result<i64> {
        panic!("getWaitingTime() must not be called");
    }
}

#[test]
fn testUnrecoverableExceptionsAreNotRetried() {
    let calls = Calls::default();
    let bus = create_bus(vec![counting(&calls, |_| Some(unrecoverable()))]);
    let transport = SyncTransport::new(bus).with_retry_strategy(Arc::new(NeverAsked));

    let error = send_failing(&transport, hey(vec![]));

    assert!(error.message().to_string_lossy().contains("stop"));
    assert_eq!(1, count(&calls));
}

#[test]
fn testForcedRetriesAreStillBoundedByTheStrategy() {
    let calls = Calls::default();
    let bus = create_bus(vec![counting(&calls, |_| Some(recoverable(true)))]);
    let transport = SyncTransport::new(bus).with_retry_strategy(retries(2));

    let error = send_failing(&transport, hey(vec![]));

    assert!(error.message().to_string_lossy().contains("retry"));
    assert_eq!(3, count(&calls));
}

#[test]
fn testRecoverableExceptionsWithoutForcedRetryFollowTheStrategy() {
    let calls = Calls::default();
    let bus = create_bus(vec![counting(&calls, |_| Some(recoverable(false)))]);
    let transport = SyncTransport::new(bus).with_retry_strategy(retries(0));

    send_failing(&transport, hey(vec![]));

    assert_eq!(1, count(&calls));
}

#[rstest]
#[case::all_unrecoverable([unrecoverable(), unrecoverable()], 2)]
#[case::one_forced_recoverable([unrecoverable(), recoverable(true)], 4)]
#[case::one_plain_exception([unrecoverable(), no()], 4)]
fn testNestedExceptionsFollowTheWorkerRules(
    #[case] exceptions: [Throwable; 2],
    #[case] expected_calls: usize,
) {
    let calls = Calls::default();
    let handlers = ["a", "b"]
        .into_iter()
        .zip(exceptions)
        .map(|(alias, exception)| {
            named(&calls, php_array!["alias" => alias], move |_| {
                Some(Arc::clone(&exception))
            })
        })
        .collect();
    let transport = SyncTransport::new(create_bus(handlers)).with_retry_strategy(retries(1));

    send_failing(&transport, hey(vec![]));

    assert_eq!(expected_calls, count(&calls));
}

/// A bus with a handler `first` that succeeds and a handler `second` that
/// fails at its first call, and their calls.
fn failing_once() -> (Arc<MessageBus>, Calls, Calls) {
    let first_calls = Calls::default();
    let second_calls = Calls::default();
    let bus = create_bus(vec![
        named(&first_calls, php_array!["alias" => "first"], |_| None),
        named(&second_calls, php_array!["alias" => "second"], |call| {
            (call < 2).then(|| attempt(call))
        }),
    ]);
    (bus, first_calls, second_calls)
}

#[test]
fn testRetriesSkipTheHandlersThatSucceeded() {
    let (bus, first_calls, second_calls) = failing_once();
    let transport = SyncTransport::new(bus).with_retry_strategy(retries(3));

    let envelope = transport.send(hey(vec![])).unwrap();

    assert_eq!((1, 2), (count(&first_calls), count(&second_calls)));
    assert_eq!(2, envelope.all_of(HandledStamp::CLASS).len());
    assert_eq!(1, envelope.all_of(ReceivedStamp::CLASS).len());
}

#[test]
fn testFailuresAreSentToTheFailureTransportAfterTheRetries() {
    let calls = Calls::default();
    let failure_transport = in_memory();
    let transport = always_failing(&calls)
        .with_retry_strategy(retries(2))
        .with_failure_sender(Arc::clone(&failure_transport) as Sender);

    let envelope = transport.send(hey(vec![my_sync()])).unwrap();

    assert_eq!(3, count(&calls));
    assert_eq!(
        Some("my_sync"),
        original_receiver_name(&envelope).as_deref()
    );
    let sent = failure_transport.get_sent().unwrap();
    assert_eq!(1, sent.len());
    let failed = &sent[0];
    assert_eq!(Some("my_sync"), original_receiver_name(failed).as_deref());
    let delay = failed.last_of::<DelayStamp>(DelayStamp::CLASS);
    assert_eq!(Some(0), delay.map(|stamp| stamp.get_delay()));
    assert_eq!(vec![1, 2, 0], retry_counts(failed));
    let details = error_details(failed);
    assert_eq!("RuntimeException", details.get_exception_class());
    assert_eq!("Attempt 3", exception_message(&details));
    assert!(failed.last(ReceivedStamp::CLASS).is_none());
    assert!(failed.last(HandledStamp::CLASS).is_none());
}

fn exception_message(details: &ErrorDetailsStamp) -> String {
    details
        .get_exception_message()
        .to_string_lossy()
        .into_owned()
}

/// A transport whose handler always throws, with this failure transport.
fn failing_to(failure_transport: &Arc<InMemoryTransport>) -> SyncTransport {
    SyncTransport::new(create_bus(vec![throwing_handler(&no())]))
        .with_failure_sender(Arc::clone(failure_transport) as Sender)
}

#[test]
fn testFailuresKeepTheReceivedStampsTheyCameWith() {
    let failure_transport = in_memory();
    let transport = failing_to(&failure_transport).with_retry_strategy(retries(1));

    transport
        .send(hey(vec![received("outbox"), my_sync()]))
        .unwrap();

    let sent = failure_transport.get_sent().unwrap();
    assert_eq!(1, sent.len());
    assert_eq!(1, sent[0].all_of(ReceivedStamp::CLASS).len());
    assert_eq!(Some("outbox"), transport_name(&sent[0]).as_deref());
}

#[test]
fn testAFailureOfAMessageReceivedUnverifiedIsSignedAsUnverified() {
    load_fixtures();
    let failure_transport = in_memory();
    let transport = failing_to(&failure_transport);

    transport.send(hey(vec![received("outbox")])).unwrap();
    transport.send(hey(vec![untrusted()])).unwrap();
    transport.send(hey(vec![])).unwrap();

    let php_serializer = Arc::new(PhpSerializer::new());
    let serializer = SigningSerializer::new(php_serializer, "secret", None, false).unwrap();
    let sign_trust: Vec<Option<Value>> = failure_transport
        .get_sent()
        .unwrap()
        .iter()
        .map(|envelope| {
            let encoded = serializer.encode(envelope).unwrap();
            match encoded.get(&"headers".into()) {
                Some(Value::Array(headers)) => headers.get(&"Sign-Trust".into()).cloned(),
                headers => panic!("no headers: {headers:?}"),
            }
        })
        .collect();
    let unverified = || Some(Value::from("unverified"));
    assert_eq!(vec![unverified(), unverified(), None], sign_trust);
}

#[test]
fn testEnvelopesDispatchedInThisProcessAreHandledTrusted() {
    let calls = Calls::default();
    let (bus, recorder) =
        create_recording_bus(counting(&calls, |call| (call < 2).then(|| attempt(call))));
    let transport = SyncTransport::new(bus).with_retry_strategy(retries(1));

    let envelope = transport.send(hey(vec![])).unwrap();

    let envelopes = recorder.envelopes();
    assert_eq!(2, envelopes.len());
    for attempt in &envelopes {
        assert!(attempt.last(ReceivedStamp::CLASS).is_some());
        assert_eq!(Some(true), is_trusted(attempt));
    }
    assert_eq!(1, envelope.all_of(TrustStamp::CLASS).len());
    assert_eq!(Some(true), is_trusted(&envelope));
}

#[test]
fn testEnvelopesReceivedFromATransportAreHandledWithTheirOwnTrust() {
    let (bus, recorder) = create_recording_bus(no_op_handler());
    let transport = SyncTransport::new(bus);
    let untrusted = untrusted();
    let trusted = trusted();

    transport.send(hey(vec![received("outbox")])).unwrap();
    transport.send(hey(vec![Arc::clone(&untrusted)])).unwrap();
    transport
        .send(hey(vec![
            received("scheduler_default"),
            Arc::clone(&trusted),
        ]))
        .unwrap();

    let envelopes = recorder.envelopes();
    let trust: Vec<&[Stamp]> = envelopes
        .iter()
        .map(|envelope| envelope.all_of(TrustStamp::CLASS))
        .collect();
    let [[], [second], [third]] = trust.as_slice() else {
        panic!("unexpected stamps: {trust:?}");
    };
    assert!(same_stamp(&untrusted, second));
    assert!(same_stamp(&trusted, third));
}

/// A bus that sends `DummyMessage` to `sync`, then records, then handles.
fn sending_bus(
    senders: &Arc<LateSenders>,
    handler: HandlerDescriptor,
) -> (Arc<MessageBus>, Arc<RecordingMiddleware>) {
    let recorder = Arc::new(RecordingMiddleware::default());
    let bus = MessageBus::new(vec![
        send_to_sync(senders),
        Arc::clone(&recorder) as Middleware,
        handle_middleware(vec![(DUMMY_MESSAGE, vec![handler])]),
    ]);
    (Arc::new(bus), recorder)
}

fn send_to_sync(senders: &Arc<LateSenders>) -> Middleware {
    let locator = SendersLocator::new(
        senders_map(&[(DUMMY_MESSAGE, &["sync"])]),
        Arc::clone(senders) as _,
    );
    Arc::new(SendMessageMiddleware::new(Arc::new(locator), None, true))
}

#[test]
fn testMessagesDispatchedOnTheBusAreTrustedButNotTheRelayedOnes() {
    let senders = Arc::new(LateSenders::default());
    let (bus, recorder) = sending_bus(&senders, no_op_handler());
    let sync = || Arc::new(SyncTransport::new(Arc::clone(&bus) as _));
    senders.set("sync", sync());
    let relayed = OutboxSender::new(sync(), in_memory(), "relayed", "outbox", None);
    senders.set("relayed", Arc::new(relayed));

    bus.dispatch(dummy_message("Hey"), vec![]).unwrap();
    let outbox = stamp(OutboxStamp::new("relayed", PhpArray::new()));
    bus.dispatch(dummy_message("Hey"), vec![received("outbox"), outbox])
        .unwrap();

    let envelopes = recorder.envelopes();
    let actual: Vec<_> = envelopes
        .iter()
        .map(|envelope| (transport_name(envelope), is_trusted(envelope)))
        .collect();
    assert_eq!(
        vec![
            (Some("sync".to_owned()), Some(true)),
            (Some("relayed".to_owned()), None),
        ],
        actual
    );
}

#[test]
fn testHandlersThatRequireASignatureRefuseTheEnvelopesMarkedUntrusted() {
    let calls = Calls::default();
    let senders = Arc::new(LateSenders::default());
    let (bus, recorder) = sending_bus(
        &senders,
        named(&calls, php_array!["sign" => true], |_| None),
    );
    let transport = SyncTransport::new(Arc::clone(&bus) as _).with_retry_strategy(retries(3));
    senders.set("sync", Arc::new(transport));

    bus.dispatch(dummy_message("Hey"), vec![]).unwrap();
    assert_eq!(1, count(&calls));

    let error = bus
        .dispatch(dummy_message("Hey"), vec![untrusted()])
        .expect_err("Exception not thrown.");
    let class = "Symfony\\Component\\Messenger\\Exception\\InvalidMessageSignatureException";
    let wrapped = failed(&error).get_wrapped_exceptions(Some(class), false);
    assert_eq!(1, wrapped.len());
    assert_eq!(1, count(&calls));
    assert_eq!(2, recorder.envelopes().len());
}

#[test]
fn testFailuresAreSentToTheFailureTransportWithoutRetryStrategy() {
    let calls = Calls::default();
    let failure_transport = in_memory();
    let transport = SyncTransport::new(create_bus(vec![counting(&calls, |_| Some(no()))]))
        .with_failure_sender(Arc::clone(&failure_transport) as Sender);

    let envelope = transport.send(hey(vec![])).unwrap();

    assert_eq!(1, count(&calls));
    assert_eq!(Some("sync"), original_receiver_name(&envelope).as_deref());
    let sent = failure_transport.get_sent().unwrap();
    assert_eq!(1, sent.len());
    assert_eq!(vec![0], retry_counts(&sent[0]));
}

/// `createBusHandlingTheFailureMessage($recorder)`.
fn bus_handling_the_failure_message() -> (Arc<MessageBus>, Arc<RecordingMiddleware>) {
    let recorder = Arc::new(RecordingMiddleware::default());
    let bus = MessageBus::new(vec![
        Arc::clone(&recorder) as Middleware,
        handle_middleware(vec![
            (DUMMY_MESSAGE, vec![throwing_handler(&no())]),
            (SECOND_MESSAGE, vec![no_op_handler()]),
        ]),
    ]);
    (Arc::new(bus), recorder)
}

fn on_failure(message: &Object) -> Stamp {
    stamp(DispatchOnFailureStamp::new(Arc::clone(message)))
}

fn failed_message(envelope: &Envelope) -> Object {
    let stamp = envelope.last_of::<FailedMessageStamp>(FailedMessageStamp::CLASS);
    Arc::clone(stamp.unwrap().get_message())
}

#[test]
fn testAFailureMessageIsDispatchedInsteadOfSendingTheMessageToTheFailureTransport() {
    let (bus, recorder) = bus_handling_the_failure_message();
    let failure_transport = in_memory();
    let transport = SyncTransport::new(bus)
        .with_retry_strategy(retries(1))
        .with_failure_sender(Arc::clone(&failure_transport) as Sender);
    let failed = dummy_message("Hey");
    let failure = second_message();

    let stamps = vec![stamp(BusNameStamp::new("the_bus")), on_failure(&failure)];
    let envelope = transport
        .send(Envelope::new(Arc::clone(&failed), stamps))
        .unwrap();

    assert_eq!(0, failure_transport.get_sent().unwrap().len());
    assert!(Arc::ptr_eq(&failed, envelope.get_message()));
    assert_eq!(None, original_receiver_name(&envelope));
    let details = error_details(&envelope);
    assert_eq!("RuntimeException", details.get_exception_class());
    assert_eq!("no!", exception_message(&details));

    let envelopes = recorder.envelopes();
    assert_eq!(3, envelopes.len());
    let dispatched = &envelopes[2];
    assert!(Arc::ptr_eq(&failure, dispatched.get_message()));
    assert!(Arc::ptr_eq(&failed, &failed_message(dispatched)));
    assert!(details.equals(Some(&error_details(dispatched))));
    let bus_name = dispatched.last_of::<BusNameStamp>(BusNameStamp::CLASS);
    assert_eq!("the_bus", bus_name.unwrap().get_bus_name());
    assert_eq!(0, dispatched.all_of(ReceivedStamp::CLASS).len());
    assert_eq!(0, dispatched.all_of(TrustStamp::CLASS).len());
}

#[test]
fn testTheFailureMessagesOfTheDelayedMessagesThatFailedAreDispatchedBeforeTheMessageIsSentToTheFailureTransport()
 {
    let recorder = Arc::new(RecordingMiddleware::default());
    let failure_transport = in_memory();
    let second = second_message();
    let failure = third_message();
    let delayed = enveloped(
        Arc::clone(&second),
        vec![
            stamp(DispatchAfterCurrentBusStamp::new()),
            on_failure(&failure),
        ],
    );
    let bus_slot: Arc<OnceLock<Arc<MessageBus>>> = Arc::default();
    let slot = Arc::clone(&bus_slot);
    let dispatching = HandlerDescriptor::closure(
        move |_| {
            let bus = slot.get().unwrap();
            bus.dispatch(Arc::clone(&delayed), vec![])
                .map(|_| Value::Null)
        },
        PhpArray::new(),
    );
    let bus = bus_slot.get_or_init(|| {
        Arc::new(MessageBus::new(vec![
            Arc::clone(&recorder) as Middleware,
            Arc::new(DispatchAfterCurrentBusMiddleware::new()),
            handle_middleware(vec![
                (DUMMY_MESSAGE, vec![dispatching]),
                (SECOND_MESSAGE, vec![throwing_handler(&no())]),
                (THIRD_MESSAGE, vec![no_op_handler()]),
            ]),
        ]))
    });
    let transport = SyncTransport::new(Arc::clone(bus) as _)
        .with_failure_sender(Arc::clone(&failure_transport) as Sender);
    let first = dummy_message("Hey");

    let envelope = transport
        .send(Envelope::new(Arc::clone(&first), vec![]))
        .unwrap();

    assert_eq!(Some("sync"), original_receiver_name(&envelope).as_deref());
    let sent = failure_transport.get_sent().unwrap();
    assert_eq!(1, sent.len());
    assert!(Arc::ptr_eq(&first, sent[0].get_message()));
    assert_eq!(
        DelayedMessageHandlingException::CLASS,
        error_details(&sent[0]).get_exception_class()
    );

    let envelopes = recorder.envelopes();
    assert_eq!(3, envelopes.len());
    let dispatched = &envelopes[2];
    assert!(Arc::ptr_eq(&failure, dispatched.get_message()));
    assert!(Arc::ptr_eq(&second, &failed_message(dispatched)));
    assert_eq!("no!", exception_message(&error_details(dispatched)));
}

#[test]
fn testTheFailureMessageIsUntrustedWhenTheFailedMessageCameFromATransport() {
    let (bus, recorder) = bus_handling_the_failure_message();
    let transport = SyncTransport::new(bus).with_failure_sender(in_memory());

    transport
        .send(hey(vec![received("outbox"), on_failure(&second_message())]))
        .unwrap();

    let envelopes = recorder.envelopes();
    assert_eq!(2, envelopes.len());
    assert_eq!(1, envelopes[1].all_of(TrustStamp::CLASS).len());
    assert_eq!(Some(false), is_trusted(&envelopes[1]));
}

#[test]
fn testTheMessageIsSentToTheFailureTransportWhenItsFailureMessageCannotBeDispatched() {
    let logger = Arc::new(RecordingLogger::default());
    let failure_transport = in_memory();
    let transport = failing_to(&failure_transport).with_logger(Arc::clone(&logger) as _);

    let envelope = transport
        .send(hey(vec![on_failure(&second_message())]))
        .unwrap();

    let errors = logger.at(LogLevel::Error);
    assert_eq!(1, errors.len());
    let (message, context) = &errors[0];
    assert!(message.contains("{failure_class}"));
    assert_eq!(Some(Value::from(DUMMY_MESSAGE)), logged(context, "class"));
    assert_eq!(
        Some(Value::from(SECOND_MESSAGE)),
        logged(context, "failure_class")
    );
    assert_eq!(
        "Symfony\\Component\\Messenger\\Exception\\NoHandlerForMessageException",
        logged_exception(context).class()
    );
    assert_eq!(Some("sync"), original_receiver_name(&envelope).as_deref());
    let sent = failure_transport.get_sent().unwrap();
    assert_eq!(1, sent.len());
    assert_eq!("no!", exception_message(&error_details(&sent[0])));
}

#[test]
fn testTheFailureMessageIsNotDispatchedWhenTheExceptionIsRethrown() {
    let (bus, recorder) = create_recording_bus(throwing_handler(&no()));

    send_failing(
        &SyncTransport::new(bus),
        hey(vec![on_failure(&second_message())]),
    );

    assert_eq!(1, recorder.envelopes().len());
}

/// `createBusWithSyncSender()`: the handler of `DummyMessage` dispatches
/// `SecondMessage` after the current bus, then throws `$exception($call)`.
struct SyncSenderBus {
    bus: Arc<MessageBus>,
    senders: Arc<LateSenders>,
    calls: Calls,
    second_message_calls: Calls,
}

fn create_bus_with_sync_sender(
    exception: impl Fn(usize) -> Option<Throwable> + Send + Sync + 'static,
) -> SyncSenderBus {
    let senders = Arc::new(LateSenders::default());
    let calls = Calls::default();
    let second_message_calls = Calls::default();
    let bus_slot: Arc<OnceLock<Arc<MessageBus>>> = Arc::default();
    let slot = Arc::clone(&bus_slot);
    let count = Arc::clone(&calls);
    let handler = HandlerDescriptor::closure(
        move |_| {
            slot.get().unwrap().dispatch(
                second_message(),
                vec![stamp(DispatchAfterCurrentBusStamp::new())],
            )?;
            let call = count.fetch_add(1, Ordering::SeqCst) + 1;
            exception(call).map_or(Ok(Value::Null), Err)
        },
        PhpArray::new(),
    );
    let bus = Arc::new(MessageBus::new(vec![
        Arc::new(DispatchAfterCurrentBusMiddleware::new()),
        send_to_sync(&senders),
        handle_middleware(vec![
            (DUMMY_MESSAGE, vec![handler]),
            (
                SECOND_MESSAGE,
                vec![counting(&second_message_calls, |_| None)],
            ),
        ]),
    ]));
    assert!(bus_slot.set(Arc::clone(&bus)).is_ok());
    SyncSenderBus {
        bus,
        senders,
        calls,
        second_message_calls,
    }
}

#[test]
fn testMessagesQueuedByAFailedAttemptAreNotDispatchedAfterARetry() {
    let test = create_bus_with_sync_sender(|call| (call < 2).then(|| attempt(call)));
    let transport = SyncTransport::new(Arc::clone(&test.bus) as _).with_retry_strategy(retries(3));
    test.senders.set("sync", Arc::new(transport));

    test.bus.dispatch(dummy_message("Hey"), vec![]).unwrap();

    assert_eq!(2, count(&test.calls));
    assert_eq!(1, count(&test.second_message_calls));
}

#[test]
fn testMessagesQueuedByAFailedAttemptAreNotDispatchedWhenSentToTheFailureTransport() {
    let test = create_bus_with_sync_sender(|call| Some(attempt(call)));
    let failure_transport = in_memory();
    let transport = SyncTransport::new(Arc::clone(&test.bus) as _)
        .with_failure_sender(Arc::clone(&failure_transport) as Sender);
    test.senders.set("sync", Arc::new(transport));

    let envelope = test.bus.dispatch(dummy_message("Hey"), vec![]).unwrap();

    assert_eq!(1, count(&test.calls));
    assert_eq!(0, count(&test.second_message_calls));
    assert!(original_receiver_name(&envelope).is_some());
    assert_eq!(1, failure_transport.get_sent().unwrap().len());
}

/// `LoopGuardMiddleware`.
fn loop_guard() -> Middleware {
    let depth = AtomicUsize::new(0);
    CallbackMiddleware::new(move |envelope, stack| {
        if depth.fetch_add(1, Ordering::SeqCst) >= 5 {
            return Err(thrown(
                "LogicException",
                "The message is dispatched in a loop.",
            ));
        }
        let result = stack.next().handle(envelope, stack);
        depth.fetch_sub(1, Ordering::SeqCst);
        result
    })
}

#[test]
fn testARedispatchedMessageRoutedToTheSyncTransportIsHandledOnce() {
    let calls = Calls::default();
    let senders = Arc::new(LateSenders::default());
    let bus = Arc::new(MessageBus::new(vec![
        loop_guard(),
        send_to_sync(&senders),
        handle_middleware(vec![(DUMMY_MESSAGE, vec![counting(&calls, |_| None)])]),
    ]));
    senders.set("sync", Arc::new(SyncTransport::new(Arc::clone(&bus) as _)));

    let stamps = vec![
        received("scheduler_default"),
        trusted(),
        stamp(RedispatchStamp::new()),
    ];
    let envelope = bus.dispatch(dummy_message("Hey"), stamps).unwrap();

    assert_eq!(1, count(&calls));
    assert_eq!(1, envelope.all_of(HandledStamp::CLASS).len());
    assert_eq!(1, envelope.all_of(SentStamp::CLASS).len());
    assert!(envelope.last(RedispatchStamp::CLASS).is_none());
}

/// An event of `createDispatcher($events)`.
#[derive(Clone)]
enum SyncEvent {
    Failed(SyncMessageFailedEvent),
    Retrying(SyncMessageRetryingEvent),
}

#[derive(Default)]
struct SyncEvents(Mutex<Vec<SyncEvent>>);

impl SyncEvents {
    fn all(&self) -> Vec<SyncEvent> {
        self.0.lock().unwrap().clone()
    }
}

impl EventDispatcherInterface for SyncEvents {
    fn dispatch(
        &self,
        event: &mut dyn EventObject,
        _event_name: Option<&str>,
    ) -> std::result::Result<(), DispatcherError> {
        let event = if let Some(event) = event.downcast_ref::<SyncMessageFailedEvent>() {
            SyncEvent::Failed(event.clone())
        } else if let Some(event) = event.downcast_ref::<SyncMessageRetryingEvent>() {
            SyncEvent::Retrying(event.clone())
        } else {
            panic!("unexpected event {}", event.class());
        };
        self.0.lock().unwrap().push(event);
        Ok(())
    }
}

#[test]
fn testEventsAreDispatchedForARetryFollowedBySuccess() {
    let (bus, first_calls, _) = failing_once();
    let events = Arc::new(SyncEvents::default());
    let transport = SyncTransport::new(bus)
        .with_retry_strategy(retries(3))
        .with_event_dispatcher(Arc::clone(&events) as _);

    transport.send(hey(vec![my_sync()])).unwrap();

    let events = events.all();
    let [SyncEvent::Failed(failed), SyncEvent::Retrying(retried)] = events.as_slice() else {
        panic!("unexpected events");
    };
    assert_eq!("my_sync", failed.get_transport_name());
    assert!(failed.will_retry());
    assert_eq!(
        HandlerFailedException::CLASS,
        failed.get_throwable().class()
    );
    assert_eq!("Attempt 1", previous_message(failed.get_throwable()));
    let handled = failed
        .get_envelope()
        .last_of::<HandledStamp>(HandledStamp::CLASS);
    assert_eq!("Closure@first", handled.unwrap().get_handler_name());
    assert!(failed.get_envelope().last(ReceivedStamp::CLASS).is_none());
    assert_eq!(0, retry_counts(failed.get_envelope()).len());

    assert_eq!("my_sync", retried.get_transport_name());
    assert_eq!(vec![1], retry_counts(retried.get_envelope()));
    let expected = failed.get_envelope().all_of(HandledStamp::CLASS);
    let actual = retried.get_envelope().all_of(HandledStamp::CLASS);
    assert!(same_stamps(expected, actual));
    assert!(retried.get_envelope().last(ReceivedStamp::CLASS).is_none());
    assert_eq!(1, count(&first_calls));
}

fn same_stamps(expected: &[Stamp], actual: &[Stamp]) -> bool {
    expected.len() == actual.len() && expected.iter().zip(actual).all(|(a, b)| same_stamp(a, b))
}

#[test]
fn testEventsAreDispatchedUntilTheMessageIsSentToTheFailureTransport() {
    let calls = Calls::default();
    let events = Arc::new(SyncEvents::default());
    let failure_transport = in_memory();
    let transport = always_failing(&calls)
        .with_retry_strategy(retries(1))
        .with_failure_sender(Arc::clone(&failure_transport) as Sender)
        .with_event_dispatcher(Arc::clone(&events) as _);

    transport.send(hey(vec![])).unwrap();

    let events = events.all();
    let [
        SyncEvent::Failed(first),
        SyncEvent::Retrying(_),
        SyncEvent::Failed(last),
    ] = events.as_slice()
    else {
        panic!("unexpected events");
    };
    assert!(first.will_retry());
    assert!(!last.will_retry());
    assert_eq!("sync", last.get_transport_name());
    assert_eq!("Attempt 2", previous_message(last.get_throwable()));

    // the stamps without the failure ones
    let sent = failure_transport.get_sent().unwrap();
    let expected: Vec<(&str, &[Stamp])> = sent[0]
        .all()
        .iter()
        .filter_map(|(class, stamps)| match class.as_str() {
            SentToFailureTransportStamp::CLASS
            | DelayStamp::CLASS
            | ErrorDetailsStamp::CLASS
            | TransportMessageIdStamp::CLASS => None,
            RedeliveryStamp::CLASS => Some((class.as_str(), &stamps[..stamps.len() - 1])),
            class => Some((class, stamps.as_slice())),
        })
        .collect();
    let actual = last.get_envelope().all();
    assert_eq!(expected.len(), actual.len());
    for ((expected_class, expected), (class, stamps)) in expected.into_iter().zip(actual) {
        assert_eq!(expected_class, class);
        assert!(same_stamps(expected, stamps), "{class}");
    }
}

#[test]
fn testAFailedEventIsDispatchedBeforeTheExceptionIsRethrown() {
    let events = Arc::new(SyncEvents::default());
    let transport = SyncTransport::new(create_bus(vec![throwing_handler(&no())]))
        .with_event_dispatcher(Arc::clone(&events) as _);

    let error = send_failing(&transport, hey(vec![]));

    let events = events.all();
    let [SyncEvent::Failed(event)] = events.as_slice() else {
        panic!("unexpected events");
    };
    assert!(!event.will_retry());
    assert!(Arc::ptr_eq(&error, event.get_throwable()));
    assert_eq!("sync", event.get_transport_name());
}

#[test]
fn testNoEventIsDispatchedWhenTheMessageIsHandled() {
    let events = Arc::new(SyncEvents::default());
    let transport = SyncTransport::new(create_bus(vec![no_op_handler()]))
        .with_retry_strategy(retries(3))
        .with_failure_sender(in_memory())
        .with_event_dispatcher(Arc::clone(&events) as _);

    transport.send(hey(vec![])).unwrap();

    assert_eq!(0, events.all().len());
}

#[test]
fn testRetriesAndFailuresAreLogged() {
    let logger = Arc::new(RecordingLogger::default());
    let transport = failing_to(&in_memory())
        .with_retry_strategy(retries(1))
        .with_logger(Arc::clone(&logger) as _);

    transport.send(hey(vec![])).unwrap();

    let warnings = logger.at(LogLevel::Warning);
    assert_eq!(1, warnings.len());
    let (message, context) = &warnings[0];
    assert!(message.contains("Retrying"));
    assert_eq!(Some(Value::from(DUMMY_MESSAGE)), logged(context, "class"));
    assert_eq!(Some(Value::Int(1)), logged(context, "retryCount"));
    assert_eq!(
        HandlerFailedException::CLASS,
        logged_exception(context).class()
    );
    let critical = logger.at(LogLevel::Critical);
    assert_eq!(1, critical.len());
    let (message, context) = &critical[0];
    assert!(message.contains("failure transport"));
    assert_eq!(Some(Value::Int(1)), logged(context, "retryCount"));
}

/// A handler that dispatches `SecondMessage` after the current bus.
fn queueing_second_message(calls: &Calls, slot: &LateBus, options: PhpArray) -> HandlerDescriptor {
    let calls = Arc::clone(calls);
    let bus = slot.clone();
    HandlerDescriptor::closure(
        move |_| {
            calls.fetch_add(1, Ordering::SeqCst);
            bus.dispatch(
                second_message(),
                vec![stamp(DispatchAfterCurrentBusStamp::new())],
            )
            .map(|_| Value::Null)
        },
        options,
    )
}

#[test]
fn testARetryRunsAgainTheHandlersWhoseQueuedMessagesWereDropped() {
    let calls = Calls::default();
    let second_message_calls = Calls::default();
    let senders = Arc::new(LateSenders::default());
    let slot = LateBus::default();
    let bus = Arc::new(MessageBus::new(vec![
        Arc::new(DispatchAfterCurrentBusMiddleware::new()),
        send_to_sync(&senders),
        handle_middleware(vec![
            (
                DUMMY_MESSAGE,
                vec![
                    queueing_second_message(
                        &Calls::default(),
                        &slot,
                        php_array!["alias" => "first"],
                    ),
                    named(&calls, php_array!["alias" => "second"], |call| {
                        (call < 2).then(|| attempt(call))
                    }),
                ],
            ),
            (
                SECOND_MESSAGE,
                vec![counting(&second_message_calls, |_| None)],
            ),
        ]),
    ]));
    slot.set(&bus);
    let transport = SyncTransport::new(Arc::clone(&bus) as _).with_retry_strategy(retries(3));
    senders.set("sync", Arc::new(transport));

    bus.dispatch(dummy_message("Hey"), vec![]).unwrap();

    assert_eq!(2, count(&calls));
    assert_eq!(1, count(&second_message_calls));
}

#[test]
fn testARetryRunsAgainTheHandlersWhoseDelayedMessagesFailed() {
    let calls = Calls::default();
    let second_message_calls = Calls::default();
    let slot = LateBus::default();
    let bus = Arc::new(MessageBus::new(vec![
        Arc::new(DispatchAfterCurrentBusMiddleware::new()),
        handle_middleware(vec![
            (
                DUMMY_MESSAGE,
                vec![queueing_second_message(&calls, &slot, PhpArray::new())],
            ),
            (
                SECOND_MESSAGE,
                vec![counting(&second_message_calls, |call| {
                    (call < 2).then(|| attempt(call))
                })],
            ),
        ]),
    ]));
    slot.set(&bus);

    // BatchDispatcher sends the messages once the bus is done with them
    SyncTransport::new(bus)
        .with_retry_strategy(retries(3))
        .send(hey(vec![]))
        .unwrap();

    assert_eq!(2, count(&calls));
    assert_eq!(2, count(&second_message_calls));
}
