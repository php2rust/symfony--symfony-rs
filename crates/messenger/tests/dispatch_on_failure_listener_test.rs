//! Upstream: symfony/messenger Tests/EventListener/DispatchOnFailureListenerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, Value};
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::container::ServiceMap;
use php2rs_rustfony_messenger::event::WorkerMessageFailedEvent;
use php2rs_rustfony_messenger::event_listener::{
    DispatchOnFailureListener, SendFailedMessageForRetryListener,
    SendFailedMessageToFailureTransportListener,
};
use php2rs_rustfony_messenger::exception::{
    DelayedMessageHandlingException, HandlerFailedException, Throwable, thrown,
};
use php2rs_rustfony_messenger::retry::RetryStrategyInterface;
use php2rs_rustfony_messenger::stamp::{
    BusNameStamp, DelayStamp, DispatchOnFailureStamp, ErrorDetailsStamp, FailedMessageStamp,
    HandlerArgumentsStamp, ReceivedStamp, SentToFailureTransportStamp, Stamp, TrustStamp, stamp,
};
use php2rs_rustfony_messenger::transport::in_memory::InMemoryTransport;
use php2rs_rustfony_messenger::transport::sender::SenderInterface;
use psr_log::LogLevel;
use rstest::rstest;
use symfony_event_dispatcher::{EventDispatcher, EventSubscriber, Subscription};
use symfony_event_dispatcher_contracts::EventDispatcherInterface as _;

use crate::harness::{in_memory, received, subscribe, transport_exception, trust};
use crate::support::{
    DUMMY_MESSAGE, RecordingBus, RecordingLogger, SECOND_MESSAGE, dummy_message, enveloped, logged,
    logged_exception, same_stamp, second_message,
};

fn bus() -> Arc<RecordingBus> {
    Arc::new(RecordingBus::default())
}

/// A bus whose `dispatch()` throws this exception.
fn failing_bus() -> (Arc<RecordingBus>, Throwable) {
    let exception = thrown("LogicException", "No handler for the failure message.");
    let bus = RecordingBus {
        throws: Some(Arc::clone(&exception)),
        ..RecordingBus::default()
    };
    (Arc::new(bus), exception)
}

fn it_failed() -> Throwable {
    thrown("RuntimeException", "It failed.")
}

fn event(envelope: Envelope, throwable: Throwable) -> WorkerMessageFailedEvent {
    WorkerMessageFailedEvent::new(envelope, "my_receiver", throwable)
}

/// `(new DispatchOnFailureListener($bus))->onMessageFailed($event)`.
fn on_message_failed(bus: &Arc<RecordingBus>, event: &mut WorkerMessageFailedEvent) {
    DispatchOnFailureListener::new(Arc::clone(bus) as _, None).on_message_failed(event);
}

/// The only envelope that the listener dispatches for this failure.
fn dispatched_for(envelope: Envelope, throwable: Throwable) -> Envelope {
    let bus = bus();
    on_message_failed(&bus, &mut event(envelope, throwable));
    bus.one()
}

fn failed(stamps: Vec<Stamp>) -> Envelope {
    Envelope::new(dummy_message("failed"), stamps)
}

fn on_failure(message: Object) -> Stamp {
    stamp(DispatchOnFailureStamp::new(message))
}

fn bus_name(name: &str) -> Stamp {
    stamp(BusNameStamp::new(name))
}

fn failed_message(envelope: &Envelope) -> Object {
    let stamp = envelope.last_of::<FailedMessageStamp>(FailedMessageStamp::CLASS);
    Arc::clone(stamp.unwrap().get_message())
}

fn last_bus_name(envelope: &Envelope) -> Option<String> {
    envelope
        .last_of::<BusNameStamp>(BusNameStamp::CLASS)
        .map(|stamp| stamp.get_bus_name().to_owned())
}

fn original_receiver_name(envelope: &Envelope) -> Option<String> {
    envelope
        .last_of::<SentToFailureTransportStamp>(SentToFailureTransportStamp::CLASS)
        .map(|stamp| stamp.get_original_receiver_name().to_owned())
}

/// `assertEquals([ErrorDetailsStamp::create($throwable)], ...)`.
#[track_caller]
fn assert_error_details(throwable: &Throwable, envelope: &Envelope) {
    assert_eq!(1, envelope.all_of(ErrorDetailsStamp::CLASS).len());
    let actual = envelope.last_of::<ErrorDetailsStamp>(ErrorDetailsStamp::CLASS);
    assert!(ErrorDetailsStamp::create(throwable).equals(actual.as_ref()));
}

/// `assertSame([$stamp], $envelope->all($stamp::class))`.
#[track_caller]
fn assert_only_stamp(expected: &Stamp, envelope: &Envelope) {
    let stamps = envelope.all_of(expected.class());
    assert_eq!(1, stamps.len());
    assert!(same_stamp(expected, &stamps[0]));
}

/// `new HandlerFailedException($envelope, [new \RuntimeException($message)])`.
fn handler_failed(envelope: Envelope, message: &str) -> Throwable {
    let exception = thrown("RuntimeException", message);
    HandlerFailedException::new(envelope, vec![(0.into(), exception)]).into_throwable()
}

/// `new DelayedMessageHandlingException($exceptions)`.
fn delayed_failed(exceptions: Vec<Throwable>) -> Throwable {
    let exceptions = (0..).map(Into::into).zip(exceptions).collect();
    Arc::new(DelayedMessageHandlingException::new(exceptions, None))
}

#[test]
fn testNothingIsDispatchedWhenTheMessageWillBeRetried() {
    let bus = bus();
    let mut event = event(failed(vec![on_failure(second_message())]), it_failed());
    event.set_for_retry();

    on_message_failed(&bus, &mut event);

    assert_eq!(0, bus.dispatched().len());
}

#[test]
fn testNothingIsDispatchedWithoutTheStamp() {
    let bus = bus();

    on_message_failed(&bus, &mut event(failed(vec![]), it_failed()));

    assert_eq!(0, bus.dispatched().len());
}

#[test]
fn testFailureMessageIsDispatchedWithTheErrorDetailsOfTheCurrentFailure() {
    let failed = dummy_message("failed");
    let failure = second_message();
    let exception = it_failed();
    let before = thrown("RuntimeException", "It failed before.");
    let envelope = Envelope::new(
        Arc::clone(&failed),
        vec![
            bus_name("the_bus"),
            on_failure(Arc::clone(&failure)),
            stamp(ErrorDetailsStamp::create(&before)),
        ],
    );

    let dispatched = dispatched_for(envelope, Arc::clone(&exception));

    assert!(Arc::ptr_eq(&failure, dispatched.get_message()));
    assert!(Arc::ptr_eq(&failed, &failed_message(&dispatched)));
    assert_error_details(&exception, &dispatched);
    assert_eq!(Some("the_bus"), last_bus_name(&dispatched).as_deref());
    assert_eq!(0, dispatched.all_of(DispatchOnFailureStamp::CLASS).len());
}

#[test]
fn testErrorDetailsAreCreatedFromTheThrowableWhenTheFailedEnvelopeHasNone() {
    let exception = it_failed();

    let dispatched = dispatched_for(
        failed(vec![on_failure(second_message())]),
        Arc::clone(&exception),
    );

    assert_error_details(&exception, &dispatched);
    assert_eq!(None, last_bus_name(&dispatched));
}

#[test]
fn testEnvelopeItemKeepsItsStamps() {
    let failure = second_message();
    let delay = stamp(DelayStamp::new(1000));
    let own_failure = on_failure(dummy_message("nested"));
    let item = enveloped(
        Arc::clone(&failure),
        vec![
            Arc::clone(&delay),
            bus_name("other_bus"),
            Arc::clone(&own_failure),
        ],
    );

    let dispatched = dispatched_for(
        failed(vec![bus_name("the_bus"), on_failure(item)]),
        it_failed(),
    );

    assert!(Arc::ptr_eq(&failure, dispatched.get_message()));
    assert_only_stamp(&delay, &dispatched);
    assert_eq!(Some("other_bus"), last_bus_name(&dispatched).as_deref());
    assert_eq!(1, dispatched.all_of(BusNameStamp::CLASS).len());
    assert_only_stamp(&own_failure, &dispatched);
}

#[rstest]
#[case::received(vec![received("async")], false)]
#[case::received_and_trusted(vec![received("async"), stamp(TrustStamp::trusted())], true)]
#[case::received_and_untrusted(vec![received("async"), stamp(TrustStamp::untrusted())], false)]
fn testTheFailureMessageIsUntrustedWhenTheFailedMessageIs(
    #[case] mut stamps: Vec<Stamp>,
    #[case] trusted: bool,
) {
    let failure = enveloped(second_message(), vec![stamp(TrustStamp::trusted())]);
    stamps.push(on_failure(failure));

    let dispatched = dispatched_for(failed(stamps), it_failed());

    let expected: &[bool] = if trusted { &[] } else { &[false] };
    assert_eq!(expected, trust(&dispatched));
}

#[test]
fn testTheNonSendableStampsOfTheFailureMessageAreDropped() {
    let delay = stamp(DelayStamp::new(1000));
    let arguments = PhpArray::list([Value::from("forged")]);
    let failure = enveloped(
        second_message(),
        vec![
            stamp(HandlerArgumentsStamp::new(arguments)),
            received("forged"),
            stamp(TrustStamp::trusted()),
            Arc::clone(&delay),
        ],
    );
    // the object without its constructor, with this property
    let mut properties = PhpArray::new();
    properties.insert(
        format!("\0{}\0message", DispatchOnFailureStamp::CLASS),
        Value::Object(failure),
    );
    let forged = stamp(DispatchOnFailureStamp::from_properties(&properties).unwrap());

    let dispatched = dispatched_for(failed(vec![received("async"), forged]), it_failed());

    assert_eq!(0, dispatched.all_of(HandlerArgumentsStamp::CLASS).len());
    assert_eq!(0, dispatched.all_of(ReceivedStamp::CLASS).len());
    assert_eq!(Some(&false), trust(&dispatched).last());
    assert_only_stamp(&delay, &dispatched);
}

#[test]
fn testTheFailureToDispatchTheFailureMessageIsLogged() {
    let (bus, exception) = failing_bus();
    let logger = Arc::new(RecordingLogger::default());
    let mut event = event(failed(vec![on_failure(second_message())]), it_failed());

    DispatchOnFailureListener::new(Arc::clone(&bus) as _, Some(Arc::clone(&logger) as _))
        .on_message_failed(&mut event);

    assert_eq!(1, bus.dispatched().len());
    let errors = logger.at(LogLevel::Error);
    assert_eq!(1, errors.len());
    let (message, context) = &errors[0];
    assert!(message.contains("{failure_class}"));
    assert!(message.contains("{class}"));
    assert_eq!(Some(Value::from(DUMMY_MESSAGE)), logged(context, "class"));
    assert_eq!(
        Some(Value::from(SECOND_MESSAGE)),
        logged(context, "failure_class")
    );
    assert!(Arc::ptr_eq(&exception, &logged_exception(context)));
}

/// `new SendFailedMessageToFailureTransportListener($failureSenders)`.
fn failure_transport_listener(
    transport: &Arc<InMemoryTransport>,
) -> SendFailedMessageToFailureTransportListener {
    let mut senders = ServiceMap::<dyn SenderInterface>::default();
    senders.set(
        "my_receiver",
        Arc::clone(transport) as Arc<dyn SenderInterface>,
    );
    SendFailedMessageToFailureTransportListener::new(Arc::new(senders), None, vec![])
}

/// Dispatches the event to both listeners.
fn dispatch_event(
    bus: &Arc<RecordingBus>,
    failure_transport: &Arc<InMemoryTransport>,
    event: &mut WorkerMessageFailedEvent,
) {
    let dispatcher = EventDispatcher::new();
    subscribe(
        &dispatcher,
        DispatchOnFailureListener::new(Arc::clone(bus) as _, None),
    );
    subscribe(&dispatcher, failure_transport_listener(failure_transport));
    dispatcher.dispatch(event, None).unwrap();
    assert_eq!(1, bus.dispatched().len());
}

#[test]
fn testTheFailedMessageSkipsTheFailureTransportOnceItsFailureMessageIsDispatched() {
    let failure_transport = in_memory(None, None);
    let mut event = event(failed(vec![on_failure(second_message())]), it_failed());

    dispatch_event(&bus(), &failure_transport, &mut event);

    assert_eq!(0, failure_transport.get_sent().unwrap().len());
    assert_eq!(
        Some("my_receiver"),
        original_receiver_name(event.get_envelope()).as_deref()
    );
}

#[test]
fn testTheFailedMessageStillReachesTheFailureTransportWhenTheFailureMessageCannotBeDispatched() {
    let failed = dummy_message("failed");
    let failure_transport = in_memory(None, None);
    let stamps = vec![on_failure(second_message())];
    let mut event = event(Envelope::new(Arc::clone(&failed), stamps), it_failed());

    dispatch_event(&failing_bus().0, &failure_transport, &mut event);

    let sent = failure_transport.get_sent().unwrap();
    assert_eq!(1, sent.len());
    assert!(Arc::ptr_eq(&failed, sent[0].get_message()));
    assert_eq!(
        Some("my_receiver"),
        original_receiver_name(&sent[0]).as_deref()
    );
}

#[test]
fn testTheFailureMessagesOfTheDelayedMessagesThatFailedAreDispatchedFirst() {
    let failed = dummy_message("failed");
    let delayed = dummy_message("delayed");
    let delayed_failure = second_message();
    let failure = dummy_message("failure");
    let delayed_envelope = Envelope::new(
        Arc::clone(&delayed),
        vec![
            bus_name("other_bus"),
            on_failure(Arc::clone(&delayed_failure)),
        ],
    );
    let handler_exception = handler_failed(delayed_envelope, "The delayed message failed.");
    let exception = delayed_failed(vec![
        transport_exception("The transport is unavailable."),
        Arc::clone(&handler_exception),
    ]);
    let envelope = Envelope::new(
        Arc::clone(&failed),
        vec![bus_name("the_bus"), on_failure(Arc::clone(&failure))],
    );
    let bus = bus();
    let mut event = event(envelope, Arc::clone(&exception));

    on_message_failed(&bus, &mut event);

    let dispatched = bus.dispatched();
    let [first, second] = dispatched.as_slice() else {
        panic!("{} envelopes", dispatched.len());
    };
    assert!(Arc::ptr_eq(&delayed_failure, first.get_message()));
    assert!(Arc::ptr_eq(&failure, second.get_message()));
    assert!(Arc::ptr_eq(&delayed, &failed_message(first)));
    assert_error_details(&handler_exception, first);
    assert_eq!(Some("other_bus"), last_bus_name(first).as_deref());
    assert!(Arc::ptr_eq(&failed, &failed_message(second)));
    assert_error_details(&exception, second);
    assert_eq!(Some("the_bus"), last_bus_name(second).as_deref());
    assert_eq!(
        Some("my_receiver"),
        original_receiver_name(event.get_envelope()).as_deref()
    );
}

#[test]
fn testTheFailureMessageOfADelayedMessageIsUntrustedWhenThatMessageIs() {
    let delayed = Envelope::new(
        dummy_message("delayed"),
        vec![stamp(TrustStamp::untrusted()), on_failure(second_message())],
    );
    let exception = delayed_failed(vec![handler_failed(delayed, "The delayed message failed.")]);
    let envelope = failed(vec![received("async"), stamp(TrustStamp::trusted())]);

    let dispatched = dispatched_for(envelope, exception);

    assert_eq!(vec![false], trust(&dispatched));
}

/// A step and its carrier that share one `DispatchOnFailureStamp`: the
/// event of the carrier.
fn shared_failure(step: &Object, failure: &Object) -> WorkerMessageFailedEvent {
    let failure_stamp = on_failure(Arc::clone(failure));
    let step = Envelope::new(Arc::clone(step), vec![Arc::clone(&failure_stamp)]);
    let exception = delayed_failed(vec![handler_failed(step, "The step failed.")]);
    let carrier = Envelope::new(dummy_message("carrier"), vec![failure_stamp]);
    event(carrier, exception)
}

#[test]
fn testAFailureMessageSharedWithADelayedMessageIsDispatchedOnceForTheDelayedMessage() {
    let step = dummy_message("step");
    let failure = second_message();
    let bus = bus();
    let mut event = shared_failure(&step, &failure);

    on_message_failed(&bus, &mut event);

    let dispatched = bus.one();
    assert!(Arc::ptr_eq(&failure, dispatched.get_message()));
    assert!(Arc::ptr_eq(&step, &failed_message(&dispatched)));
    let details = dispatched.last_of::<ErrorDetailsStamp>(ErrorDetailsStamp::CLASS);
    assert_eq!("RuntimeException", details.unwrap().get_exception_class());
    assert_eq!(
        Some("my_receiver"),
        original_receiver_name(event.get_envelope()).as_deref()
    );
}

#[test]
fn testTheFailedMessageReachesTheFailureTransportWhenItsSharedFailureMessageCannotBeDispatched() {
    let (bus, _) = failing_bus();
    let mut event = shared_failure(&dummy_message("step"), &second_message());

    on_message_failed(&bus, &mut event);

    assert_eq!(1, bus.dispatched().len());
    assert_eq!(None, original_receiver_name(event.get_envelope()));
}

#[test]
fn testTheFailureMessagesOfTheDelayedMessagesAreDispatchedWhenTheFailedMessageHasNone() {
    let delayed = dummy_message("delayed");
    let failure = second_message();
    let delayed_envelope =
        Envelope::new(Arc::clone(&delayed), vec![on_failure(Arc::clone(&failure))]);
    let handler_exception = handler_failed(delayed_envelope, "The delayed message failed.");
    let bus = bus();
    let mut event = event(failed(vec![]), delayed_failed(vec![handler_exception]));

    on_message_failed(&bus, &mut event);

    let dispatched = bus.one();
    assert!(Arc::ptr_eq(&failure, dispatched.get_message()));
    assert!(Arc::ptr_eq(&delayed, &failed_message(&dispatched)));
    assert_eq!(None, original_receiver_name(event.get_envelope()));
}

/// The subscription to `WorkerMessageFailedEvent`.
fn subscription(subscriber: &dyn EventSubscriber) -> Subscription {
    subscriber
        .subscribed_events()
        .into_iter()
        .find(|(event, _)| *event == WorkerMessageFailedEvent::CLASS)
        .map(|(_, subscription)| subscription)
        .unwrap()
}

#[test]
fn testTheListenerRunsAfterTheRetryListenerAndBeforeTheFailureTransportListener() {
    let Subscription::Keyed(subscribed) =
        subscription(&DispatchOnFailureListener::new(bus(), None))
    else {
        panic!("a keyed subscription expected");
    };

    assert_eq!(
        vec![SendFailedMessageForRetryListener::CLASS],
        subscribed.after
    );
    assert_eq!(
        vec![SendFailedMessageToFailureTransportListener::CLASS],
        subscribed.before
    );
    let priority = subscribed.priority.unwrap();
    let retry = SendFailedMessageForRetryListener::new(
        Arc::new(ServiceMap::<dyn SenderInterface>::default()),
        Arc::new(ServiceMap::<dyn RetryStrategyInterface>::default()),
    );
    let Subscription::Keyed(retry) = subscription(&retry) else {
        panic!("a keyed subscription expected");
    };
    assert!(priority < retry.priority.unwrap());
    let failure_transport = failure_transport_listener(&in_memory(None, None));
    let Subscription::Prioritized(_, failure_priority) = subscription(&failure_transport) else {
        panic!("a priority expected");
    };
    assert!(priority > failure_priority);
}
