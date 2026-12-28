//! Upstream: symfony/messenger Tests/Middleware/ChainMiddlewareTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, Value};
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::container::ServiceMap;
use php2rs_rustfony_messenger::exception::thrown;
use php2rs_rustfony_messenger::middleware::{
    ChainMiddleware, MiddlewareInterface as _, StackMiddleware,
};
use php2rs_rustfony_messenger::stamp::{
    BusNameStamp, ChainStamp, DelayStamp, DispatchAfterCurrentBusStamp, DispatchOnFailureStamp,
    HandledStamp, HandlerArgumentsStamp, NoAutoAckStamp, ReceivedStamp, SentStamp, Stamp,
    TransportNamesStamp, TrustStamp, stamp, stamp_as,
};
use php2rs_rustfony_messenger::transport::in_memory::InMemoryTransport;
use php2rs_rustfony_messenger::transport::sender::{SenderInterface, SendersLocator};
use rstest::rstest;

use crate::support::{
    CallbackMiddleware, RecordingBus, SECOND_MESSAGE, dummy_message, enveloped, get_stack_mock,
    no_op_handler, same_envelope, same_stamp, second_message, senders_map, third_message,
    throwing_stack,
};

/// The middleware with the senders `senders` and this routing.
fn chain_middleware(
    bus: &Arc<RecordingBus>,
    senders: &[&str],
    routing: &[(&str, &[&str])],
) -> ChainMiddleware {
    let mut locator = ServiceMap::<dyn SenderInterface>::default();
    for name in senders {
        let transport = Arc::new(InMemoryTransport::new(None, None));
        locator.set(*name, transport as Arc<dyn SenderInterface>);
    }
    let locator = SendersLocator::new(senders_map(routing), Arc::new(locator));
    ChainMiddleware::new(Arc::clone(bus) as _, Arc::new(locator))
}

/// The envelope that the middleware gives, with `$this->getStackMock()`,
/// and what it dispatched.
fn handle_with(
    envelope: &Envelope,
    senders: &[&str],
    routing: &[(&str, &[&str])],
) -> (Envelope, Vec<Envelope>) {
    let bus = Arc::new(RecordingBus::default());
    let (stack, _) = get_stack_mock(true);
    let handled = chain_middleware(&bus, senders, routing)
        .handle(envelope.clone(), &*stack)
        .unwrap();
    (handled, bus.dispatched())
}

/// `dispatchNextStep($envelope, $senders, $routing)`.
fn dispatch_next_step(
    envelope: &Envelope,
    senders: &[&str],
    routing: &[(&str, &[&str])],
) -> Envelope {
    let (_, dispatched) = handle_with(envelope, senders, routing);
    assert_eq!(1, dispatched.len());
    dispatched[0].clone()
}

/// `getStackAdding($stamp)`.
fn stack_adding(added: Stamp) -> StackMiddleware {
    StackMiddleware::of(CallbackMiddleware::new(move |envelope: Envelope, _| {
        Ok(envelope.with([Arc::clone(&added)]))
    }))
}

/// The same as [`handle_with`] with `getStackAdding($stamp)`.
fn handle_adding(envelope: &Envelope, added: Stamp) -> (Envelope, Vec<Envelope>) {
    let bus = Arc::new(RecordingBus::default());
    let handled = chain_middleware(&bus, &[], &[])
        .handle(envelope.clone(), &stack_adding(added))
        .unwrap();
    (handled, bus.dispatched())
}

fn first(stamps: Vec<Stamp>) -> Envelope {
    Envelope::new(dummy_message("first"), stamps)
}

fn chain(messages: impl IntoIterator<Item = Object>) -> Stamp {
    stamp(ChainStamp::new(messages).unwrap())
}

fn received(transport: &str) -> Stamp {
    stamp(ReceivedStamp::new(transport))
}

fn sent(alias: &str) -> Stamp {
    stamp(SentStamp::new("Some\\Sender", Some(alias.to_owned())))
}

fn bus_name(name: &str) -> Stamp {
    stamp(BusNameStamp::new(name))
}

fn on_failure(message: Object) -> Stamp {
    stamp(DispatchOnFailureStamp::new(message))
}

/// The bus name of the last `BusNameStamp`.
fn last_bus_name(envelope: &Envelope) -> Option<String> {
    envelope
        .last_of::<BusNameStamp>(BusNameStamp::CLASS)
        .map(|stamp| stamp.get_bus_name().to_owned())
}

/// The messages of each `ChainStamp`.
fn chains(envelope: &Envelope) -> Vec<Vec<Object>> {
    envelope
        .all_of(ChainStamp::CLASS)
        .iter()
        .filter_map(stamp_as::<ChainStamp>)
        .map(|stamp| stamp.get_messages().to_vec())
        .collect()
}

/// `assertSame()` for the messages of the chains.
fn assert_chains(expected: &[&[&Object]], envelope: &Envelope) {
    let actual = chains(envelope);
    assert_eq!(expected.len(), actual.len());
    for (expected, actual) in expected.iter().zip(&actual) {
        assert_eq!(expected.len(), actual.len());
        assert!(expected.iter().zip(actual).all(|(a, b)| Arc::ptr_eq(a, b)));
    }
}

/// `assertSame([$stamp], $envelope->all($stamp::class))`.
fn assert_only_stamp(expected: &Stamp, envelope: &Envelope) {
    let stamps = envelope.all_of(expected.class());
    assert_eq!(1, stamps.len());
    assert!(same_stamp(expected, &stamps[0]));
}

fn count(envelope: &Envelope, class: &str) -> usize {
    envelope.all_of(class).len()
}

#[test]
fn testNextMessageIsDispatchedOnceTheCurrentOneIsHandled() {
    let second = second_message();
    let third = third_message();
    let messages = [Arc::clone(&second), Arc::clone(&third)];
    let envelope = first(vec![bus_name("the_bus"), chain(messages)]);

    let (handled, dispatched) = handle_with(&envelope, &[], &[]);

    assert_eq!(1, dispatched.len());
    let next = &dispatched[0];
    assert!(Arc::ptr_eq(&second, next.get_message()));
    assert_eq!(1, count(next, DispatchAfterCurrentBusStamp::CLASS));
    assert_chains(&[&[&third]], next);
    assert_eq!(Some("the_bus"), last_bus_name(next).as_deref());
    assert!(Arc::ptr_eq(envelope.get_message(), handled.get_message()));
    assert_only_stamp(&envelope.all_of(ChainStamp::CLASS)[0], &handled);
}

#[test]
fn testLastMessageIsDispatchedWithoutChain() {
    let second = second_message();

    let next = dispatch_next_step(&first(vec![chain([Arc::clone(&second)])]), &[], &[]);

    assert!(Arc::ptr_eq(&second, next.get_message()));
    assert_eq!(1, count(&next, DispatchAfterCurrentBusStamp::CLASS));
    assert_eq!(0, count(&next, ChainStamp::CLASS));
    assert_eq!(None, last_bus_name(&next));
}

#[test]
fn testEnvelopeWithoutChainIsPassedThrough() {
    let envelope = first(vec![]);

    let (handled, dispatched) = handle_with(&envelope, &[], &[]);

    assert_eq!(0, dispatched.len());
    assert!(same_envelope(&envelope, &handled));
}

#[test]
fn testEnvelopeInChainKeepsItsStamps() {
    let second = second_message();
    let third = third_message();
    let delay = stamp(DelayStamp::new(1000));
    let step = enveloped(
        Arc::clone(&second),
        vec![Arc::clone(&delay), bus_name("other_bus")],
    );
    let envelope = first(vec![bus_name("the_bus"), chain([step, Arc::clone(&third)])]);

    let next = dispatch_next_step(&envelope, &[], &[]);

    assert!(Arc::ptr_eq(&second, next.get_message()));
    assert_only_stamp(&delay, &next);
    assert_eq!(Some("other_bus"), last_bus_name(&next).as_deref());
    assert_eq!(1, count(&next, BusNameStamp::CLASS));
    assert_eq!(1, count(&next, DispatchAfterCurrentBusStamp::CLASS));
    assert_chains(&[&[&third]], &next);
}

#[test]
fn testChainStampsOfAnEnvelopeFormOneSequence() {
    let second = second_message();
    let third = third_message();
    let fourth = dummy_message("fourth");
    let step = enveloped(Arc::clone(&second), vec![chain([Arc::clone(&third)])]);
    let envelope = first(vec![chain([step]), chain([Arc::clone(&fourth)])]);

    let next = dispatch_next_step(&envelope, &[], &[]);

    assert!(Arc::ptr_eq(&second, next.get_message()));
    assert_chains(&[&[&third], &[&fourth]], &next);
}

#[test]
fn testNothingIsDispatchedWhenTheMessageWasSentToATransport() {
    let envelope = first(vec![chain([second_message()])]);

    let (_, dispatched) = handle_adding(&envelope, sent("async"));

    assert_eq!(0, dispatched.len());
}

#[test]
fn testTheChainContinuesWhenTheMessageWasSentToASynchronousTransport() {
    let envelope = first(vec![
        sent("sync"),
        received("sync"),
        chain([second_message()]),
    ]);

    let handled = stamp(HandledStamp::new(Value::Null, "handler"));
    let (_, dispatched) = handle_adding(&envelope, handled);

    assert_eq!(1, dispatched.len());
}

#[test]
fn testNothingIsDispatchedWhenAReceivedMessageIsSentAgain() {
    let envelope = first(vec![received("outbox"), chain([second_message()])]);

    let (handled, dispatched) = handle_adding(&envelope, sent("async"));

    assert_eq!(0, dispatched.len());
    assert_eq!(1, count(&handled, ChainStamp::CLASS));
}

/// The transport names of the last `TransportNamesStamp`.
fn transport_names(envelope: &Envelope) -> Vec<String> {
    let names = envelope.last_of::<TransportNamesStamp>(TransportNamesStamp::CLASS);
    names.unwrap().get_transport_names().clone()
}

#[test]
fn testANextStepWithoutRouteIsSentToTheTransportThePreviousStepCameFrom() {
    let envelope = first(vec![received("async"), chain([second_message()])]);

    let next = dispatch_next_step(&envelope, &["async", "other"], &[]);

    assert_eq!(vec!["async"], transport_names(&next));
}

#[test]
fn testANextStepOfARetriedFailedMessageIsSentToItsOriginalTransport() {
    let envelope = first(vec![
        received("failed"),
        received("async"),
        chain([second_message()]),
    ]);

    let next = dispatch_next_step(&envelope, &["async", "failed"], &[]);

    assert_eq!(vec!["async"], transport_names(&next));
}

#[test]
fn testANextStepWithARouteOfItsOwnKeepsIt() {
    let envelope = first(vec![received("async"), chain([second_message()])]);

    let routing: &[(&str, &[&str])] = &[(SECOND_MESSAGE, &["other"])];
    let next = dispatch_next_step(&envelope, &["async", "other"], routing);

    assert_eq!(0, count(&next, TransportNamesStamp::CLASS));
}

#[test]
fn testANextStepWithTransportNamesKeepsThem() {
    let names = stamp(TransportNamesStamp::new(Vec::<String>::new()));
    let step = enveloped(second_message(), vec![names]);
    let envelope = first(vec![received("async"), chain([step])]);

    let next = dispatch_next_step(&envelope, &["async"], &[]);

    assert_eq!(1, count(&next, TransportNamesStamp::CLASS));
    assert_eq!(0, transport_names(&next).len());
}

#[test]
fn testANextStepAfterAStepDispatchedInThisProcessKeepsItsRouting() {
    let envelope = first(vec![chain([second_message()])]);

    let next = dispatch_next_step(&envelope, &["async"], &[]);

    assert_eq!(0, count(&next, TransportNamesStamp::CLASS));
}

#[test]
fn testANextStepIsHandledInThisProcessWhenThePreviousTransportCannotSend() {
    let envelope = first(vec![
        received("scheduler_default"),
        chain([second_message()]),
    ]);

    let next = dispatch_next_step(&envelope, &["async"], &[]);

    assert_eq!(0, count(&next, TransportNamesStamp::CLASS));
}

#[rstest]
#[case::dispatched_in_this_process(vec![], true)]
#[case::received(vec![received("async")], false)]
#[case::received_and_trusted(vec![received("async"), stamp(TrustStamp::trusted())], true)]
#[case::received_and_untrusted(vec![received("async"), stamp(TrustStamp::untrusted())], false)]
#[case::untrusted(vec![stamp(TrustStamp::untrusted())], false)]
fn testANextStepIsUntrustedWhenThePreviousStepIs(
    #[case] mut stamps: Vec<Stamp>,
    #[case] trusted: bool,
) {
    stamps.push(chain([second_message()]));

    let next = dispatch_next_step(&first(stamps), &[], &[]);

    let trust = next.last_of::<TrustStamp>(TrustStamp::CLASS);
    let expected = if trusted { (0, None) } else { (1, Some(false)) };
    assert_eq!(
        expected,
        (
            count(&next, TrustStamp::CLASS),
            trust.map(|stamp| stamp.is_trusted())
        )
    );
}

#[test]
fn testTheNonSendableStampsOfANextStepAreDropped() {
    let delay = stamp(DelayStamp::new(1000));
    let arguments = PhpArray::list([Value::from("forged")]);
    let step = enveloped(
        second_message(),
        vec![
            stamp(HandlerArgumentsStamp::new(arguments)),
            received("forged"),
            Arc::clone(&delay),
        ],
    );
    // the object without its constructor, with this property
    let mut properties = PhpArray::new();
    properties.insert(
        format!("\0{}\0messages", ChainStamp::CLASS),
        Value::Array(PhpArray::list([Value::Object(step)])),
    );
    let forged = stamp(ChainStamp::from_properties(&properties).unwrap());

    let next = dispatch_next_step(&first(vec![forged]), &[], &[]);

    assert_eq!(0, count(&next, HandlerArgumentsStamp::CLASS));
    assert_eq!(0, count(&next, ReceivedStamp::CLASS));
    assert_only_stamp(&delay, &next);
}

#[test]
fn testAMessageHandledByABatchHandlerCannotOpenAChain() {
    let bus = Arc::new(RecordingBus::default());
    let no_auto_ack = stamp(NoAutoAckStamp::new(no_op_handler()));

    let error = chain_middleware(&bus, &[], &[])
        .handle(
            first(vec![chain([second_message()])]),
            &stack_adding(no_auto_ack),
        )
        .unwrap_err();

    assert_eq!(0, bus.dispatched().len());
    assert_eq!(
        "Symfony\\Component\\Messenger\\Exception\\LogicException",
        error.class()
    );
    let message = error.message().to_string_lossy().into_owned();
    assert!(
        message.contains("A message handled by the batch handler \"Closure\" cannot carry a \"Symfony\\Component\\Messenger\\Stamp\\ChainStamp\"."),
        "{message}"
    );
}

#[test]
fn testDispatchOnFailureStampIsCopiedToTheNextMessage() {
    let second = second_message();
    let failure = on_failure(third_message());
    let envelope = first(vec![Arc::clone(&failure), chain([Arc::clone(&second)])]);

    let next = dispatch_next_step(&envelope, &[], &[]);

    assert!(Arc::ptr_eq(&second, next.get_message()));
    assert_only_stamp(&failure, &next);
}

#[test]
fn testEnvelopeInChainKeepsItsOwnDispatchOnFailureStamp() {
    let second = second_message();
    let own = on_failure(third_message());
    let step = enveloped(Arc::clone(&second), vec![Arc::clone(&own)]);
    let envelope = first(vec![on_failure(dummy_message("failure")), chain([step])]);

    let next = dispatch_next_step(&envelope, &[], &[]);

    assert!(Arc::ptr_eq(&second, next.get_message()));
    assert_only_stamp(&own, &next);
}

#[test]
fn testTheDispatchOnFailureStampStaysOnTheReturnedEnvelopeOnceTheNextMessageIsDispatched() {
    let failure = on_failure(third_message());
    let envelope = first(vec![Arc::clone(&failure), chain([second_message()])]);

    let (handled, dispatched) = handle_with(&envelope, &[], &[]);

    assert_eq!(1, dispatched.len());
    assert_only_stamp(&failure, &handled);
}

#[test]
fn testTheDispatchOnFailureStampsStayWhenTheMessageWasSentToATransport() {
    let failure = on_failure(third_message());
    let envelope = first(vec![Arc::clone(&failure), chain([second_message()])]);

    let (handled, dispatched) = handle_adding(&envelope, sent("async"));

    assert_eq!(0, dispatched.len());
    assert_only_stamp(&failure, &handled);
}

#[test]
fn testNothingIsDispatchedWhenHandlingFails() {
    let bus = Arc::new(RecordingBus::default());
    let exception = thrown("RuntimeException", "Thrown from next middleware.");

    let error = chain_middleware(&bus, &[], &[])
        .handle(
            first(vec![chain([second_message()])]),
            &throwing_stack(&exception),
        )
        .unwrap_err();

    assert!(Arc::ptr_eq(&exception, &error));
    assert_eq!(0, bus.dispatched().len());
}
