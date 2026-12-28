//! Upstream: symfony/messenger Tests/Middleware/FlowContextMiddlewareTest.php

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_messenger::exception::{
    DelayedMessageHandlingException, Result, WrappedExceptions as _, downcast, thrown,
};
use php2rs_rustfony_messenger::handler::HandlerDescriptor;
use php2rs_rustfony_messenger::middleware::{
    DispatchAfterCurrentBusMiddleware, FlowContextMiddleware, Middleware, MiddlewareInterface as _,
    SendMessageMiddleware, StackMiddleware,
};
use php2rs_rustfony_messenger::stamp::{
    CausationStamp, CorrelationStamp, DispatchAfterCurrentBusStamp, MessageIdStamp, Stamp, stamp,
};
use php2rs_rustfony_messenger::transport::sender::SendersLocator;
use php2rs_rustfony_messenger::transport::sync::SyncTransport;
use php2rs_rustfony_messenger::{Envelope, MessageBus, MessageBusInterface};

use crate::harness::{
    LateBus, ValueStamp, causation_id, correlation_id, message_id, message_text, received,
    stamp_values, texts,
};
use crate::support::{
    CallbackMiddleware, DUMMY_MESSAGE, LateSenders, RecordingMiddleware, SECOND_MESSAGE,
    THIRD_MESSAGE, an_envelope_stamp, dummy_message, get_stack_mock, handle_middleware,
    no_op_handler, same_envelope, same_stamp, second_message, senders_map, third_message,
    throwing_stack,
};

const TRACE: &str = "Symfony\\Component\\Messenger\\Tests\\Middleware\\TraceStamp";
const TENANT: &str = "Symfony\\Component\\Messenger\\Tests\\Middleware\\TenantStamp";

fn trace(id: &str) -> Stamp {
    ValueStamp::propagated(TRACE, id)
}

fn tenant(name: &str) -> Stamp {
    ValueStamp::propagated(TENANT, name)
}

fn middleware(identity_stamps: bool) -> Arc<FlowContextMiddleware> {
    Arc::new(FlowContextMiddleware::new(identity_stamps, None))
}

fn hey(stamps: Vec<Stamp>) -> Envelope {
    Envelope::new(dummy_message("Hey"), stamps)
}

fn second(stamps: Vec<Stamp>) -> Envelope {
    Envelope::new(second_message(), stamps)
}

/// `$middleware->handle($envelope, $this->getStackMock())`.
fn handle(middleware: &FlowContextMiddleware, envelope: Envelope) -> Envelope {
    let (stack, _) = get_stack_mock(true);
    middleware.handle(envelope, &*stack).unwrap()
}

/// `$middleware->handle($envelope, $this->getNestingStackMock($nested))`.
fn handle_nesting(
    middleware: &FlowContextMiddleware,
    envelope: Envelope,
    nested: impl Fn() + Send + Sync + 'static,
) -> Envelope {
    let next = CallbackMiddleware::new(move |envelope, _| {
        nested();
        Ok(envelope)
    });
    let stack = StackMiddleware::of(Arc::clone(&next) as Middleware);
    let handled = middleware.handle(envelope, &stack).unwrap();
    assert_eq!(1, next.calls());
    handled
}

/// `handleNested()`: the handled parent and the handled child.
fn handle_nested(
    middleware: &Arc<FlowContextMiddleware>,
    parent: Envelope,
    child: Envelope,
) -> (Envelope, Envelope) {
    let nested: Arc<Mutex<Option<Envelope>>> = Arc::default();
    let slot = Arc::clone(&nested);
    let inner = Arc::clone(middleware);
    let parent = handle_nesting(middleware, parent, move || {
        *slot.lock().unwrap() = Some(handle(&inner, child.clone()));
    });
    let nested = nested.lock().unwrap().take().unwrap();
    (parent, nested)
}

/// `assertSame($expected, $envelope->all($class))`.
#[track_caller]
fn assert_stamps(expected: &[&Stamp], envelope: &Envelope, class: &str) {
    let actual = envelope.all_of(class);
    assert_eq!(expected.len(), actual.len(), "{class}");
    assert!(expected.iter().zip(actual).all(|(a, b)| same_stamp(a, b)));
}

#[test]
fn testNothingIsCopiedOnRootDispatches() {
    let middleware = middleware(false);
    handle(&middleware, hey(vec![trace("abc")]));

    let envelope = second(vec![]);
    assert!(same_envelope(
        &envelope,
        &handle(&middleware, envelope.clone())
    ));
}

#[test]
fn testPropagatedStampsAreCopiedOnNestedDispatches() {
    let abc = trace("abc");
    let parent = hey(vec![Arc::clone(&abc), an_envelope_stamp()]);

    let (_, nested) = handle_nested(&middleware(false), parent, second(vec![]));

    assert_stamps(&[&abc], &nested, TRACE);
    assert_stamps(&[], &nested, an_envelope_stamp().class());
}

#[test]
fn testAllStampsOfAPropagatedClassAreCopiedInOrder() {
    let (one, two) = (trace("first"), trace("second"));
    let parent = hey(vec![Arc::clone(&one), Arc::clone(&two)]);

    let (_, nested) = handle_nested(&middleware(false), parent, second(vec![]));

    assert_stamps(&[&one, &two], &nested, TRACE);
}

#[test]
fn testAnExplicitStampOnTheNestedEnvelopeWins() {
    let acme = tenant("acme");
    let child_trace = trace("child");
    let parent = hey(vec![trace("parent"), Arc::clone(&acme)]);
    let child = second(vec![Arc::clone(&child_trace)]);

    let (_, nested) = handle_nested(&middleware(false), parent, child);

    assert_stamps(&[&child_trace], &nested, TRACE);
    assert_stamps(&[&acme], &nested, TENANT);
}

#[test]
fn testAReceivedEnvelopePropagatesToNestedDispatches() {
    let abc = trace("abc");
    let parent = hey(vec![received("async"), Arc::clone(&abc)]);

    let (_, nested) = handle_nested(&middleware(false), parent, second(vec![]));

    assert_stamps(&[&abc], &nested, TRACE);
}

#[test]
fn testAReceivedEnvelopeIsNeverEnriched() {
    let received = second(vec![received("sync")]);

    let (_, nested) = handle_nested(
        &middleware(false),
        hey(vec![trace("abc")]),
        received.clone(),
    );

    assert!(same_envelope(&received, &nested));
}

/// The first message, the second one that it dispatches, and the third one
/// that the second one dispatches.
fn three_levels(
    middleware: &Arc<FlowContextMiddleware>,
    first: Envelope,
    child: Envelope,
) -> [Envelope; 3] {
    let seen: Arc<Mutex<Vec<Envelope>>> = Arc::default();
    let slot = Arc::clone(&seen);
    let outer = Arc::clone(middleware);
    let first = handle_nesting(middleware, first, move || {
        let nested = handle_nested(
            &outer,
            child.clone(),
            Envelope::new(third_message(), vec![]),
        );
        slot.lock().unwrap().extend(<[Envelope; 2]>::from(nested));
    });
    let mut seen = seen.lock().unwrap();
    let grandchild = seen.pop().unwrap();
    [first, seen.pop().unwrap(), grandchild]
}

#[test]
fn testStampsPropagateAcrossSeveralLevels() {
    let (abc, acme) = (trace("abc"), tenant("acme"));

    let [_, _, grandchild] = three_levels(
        &middleware(false),
        hey(vec![Arc::clone(&abc)]),
        second(vec![Arc::clone(&acme)]),
    );

    assert_stamps(&[&abc], &grandchild, TRACE);
    assert_stamps(&[&acme], &grandchild, TENANT);
}

/// A handler that dispatches `$message()` on `bus`.
fn dispatching(
    bus: impl MessageBusInterface + 'static,
    message: fn() -> php2rs_compatibility_tools::value::Object,
) -> HandlerDescriptor {
    HandlerDescriptor::closure(
        move |_| bus.dispatch(message(), vec![]).map(|_| Value::Null),
        PhpArray::new(),
    )
}

fn recorder() -> Arc<RecordingMiddleware> {
    Arc::new(RecordingMiddleware::default())
}

/// A bus whose `late` handlers can use it.
fn bus_of(late: &LateBus, middleware: Vec<Middleware>) -> Arc<MessageBus> {
    let bus = Arc::new(MessageBus::new(middleware));
    late.set(&bus);
    bus
}

#[test]
fn testStampsPropagateThroughARealBus() {
    let abc = trace("abc");
    let recorder = recorder();
    let late = LateBus::default();
    let bus = bus_of(
        &late,
        vec![
            middleware(false),
            Arc::clone(&recorder) as Middleware,
            handle_middleware(vec![
                (
                    DUMMY_MESSAGE,
                    vec![dispatching(late.clone(), second_message)],
                ),
                (SECOND_MESSAGE, vec![no_op_handler()]),
            ]),
        ],
    );

    bus.dispatch(dummy_message("Hey"), vec![Arc::clone(&abc)])
        .unwrap();

    let envelopes = recorder.envelopes();
    assert_eq!(2, envelopes.len());
    assert_eq!(SECOND_MESSAGE, envelopes[1].message_class());
    assert_stamps(&[&abc], &envelopes[1], TRACE);
}

/// What the event bus receives while the command bus handles a message
/// with a `TraceStamp`.
fn event_bus_envelope(
    command: Arc<FlowContextMiddleware>,
    event: Arc<FlowContextMiddleware>,
    abc: &Stamp,
) -> Envelope {
    let recorder = recorder();
    let event_bus = MessageBus::new(vec![event, Arc::clone(&recorder) as Middleware]);
    let command_bus = MessageBus::new(vec![
        command,
        handle_middleware(vec![(
            DUMMY_MESSAGE,
            vec![dispatching(event_bus, second_message)],
        )]),
    ]);

    command_bus
        .dispatch(dummy_message("Hey"), vec![Arc::clone(abc)])
        .unwrap();

    let envelopes = recorder.envelopes();
    assert_eq!(1, envelopes.len());
    envelopes[0].clone()
}

#[test]
fn testAnInstanceSharedByTwoBusesPropagatesAcrossBuses() {
    let shared = middleware(false);
    let abc = trace("abc");

    let envelope = event_bus_envelope(Arc::clone(&shared), shared, &abc);

    assert_stamps(&[&abc], &envelope, TRACE);
}

#[test]
fn testSeparateInstancesDoNotPropagateAcrossBuses() {
    let envelope = event_bus_envelope(middleware(false), middleware(false), &trace("abc"));

    assert_stamps(&[], &envelope, TRACE);
}

#[test]
fn testTheCorrelationStampIsPropagated() {
    let correlation = stamp(CorrelationStamp::new("the-request-id"));

    let (_, nested) = handle_nested(
        &middleware(false),
        hey(vec![Arc::clone(&correlation)]),
        second(vec![]),
    );

    assert_stamps(&[&correlation], &nested, CorrelationStamp::CLASS);
}

#[test]
fn testIdentityStampsAreOptIn() {
    let generate = Arc::new(|| Ok("the-generated-id".to_owned()));
    let middleware = Arc::new(FlowContextMiddleware::new(false, Some(generate)));

    let (parent, child) = handle_nested(&middleware, hey(vec![]), second(vec![]));

    assert_eq!(0, parent.all().len());
    assert_eq!(0, child.all().len());
}

#[test]
fn testARootDispatchOpensAFlow() {
    let envelope = handle(&middleware(true), hey(vec![]));

    let id = message_id(&envelope).unwrap();
    assert_ne!("", id);
    assert_eq!(Some(id), correlation_id(&envelope));
    assert_eq!(None, causation_id(&envelope));
}

#[test]
fn testANestedDispatchIsCausedByTheMessageBeingHandledAndInheritsItsCorrelation() {
    let (parent, child) = handle_nested(&middleware(true), hey(vec![]), second(vec![]));

    assert_ne!(message_id(&parent), message_id(&child));
    assert!(message_id(&parent).is_some());
    assert_eq!(message_id(&parent), causation_id(&child));
    let correlation = parent.last(CorrelationStamp::CLASS).unwrap();
    assert_stamps(&[&correlation], &child, CorrelationStamp::CLASS);
}

#[test]
fn testAGrandchildIsCausedByItsParent() {
    let [_, child, grandchild] = three_levels(&middleware(true), hey(vec![]), second(vec![]));

    assert!(message_id(&child).is_some());
    assert_eq!(message_id(&child), causation_id(&grandchild));
}

#[test]
fn testAnExistingMessageIdIsKept() {
    let id = stamp(MessageIdStamp::new("the-message-id"));

    let envelope = handle(&middleware(true), hey(vec![Arc::clone(&id)]));

    assert_stamps(&[&id], &envelope, MessageIdStamp::CLASS);
    assert_eq!(Some("the-message-id"), correlation_id(&envelope).as_deref());
}

#[test]
fn testAnExistingCorrelationIsKept() {
    let correlation = stamp(CorrelationStamp::new("the-request-id"));

    let envelope = handle(&middleware(true), hey(vec![Arc::clone(&correlation)]));

    assert_stamps(&[&correlation], &envelope, CorrelationStamp::CLASS);
    assert!(message_id(&envelope).is_some());
}

#[test]
fn testAnExistingCausationIsKept() {
    let causation = stamp(CausationStamp::new("the-causing-id"));

    let (_, child) = handle_nested(
        &middleware(true),
        hey(vec![]),
        second(vec![Arc::clone(&causation)]),
    );

    assert_stamps(&[&causation], &child, CausationStamp::CLASS);
}

#[test]
fn testAReceivedMessageKeepsItsIdentity() {
    let id = stamp(MessageIdStamp::new("the-message-id"));
    let correlation = stamp(CorrelationStamp::new("the-request-id"));
    let causation = stamp(CausationStamp::new("the-causing-id"));
    let stamps = vec![
        received("async"),
        Arc::clone(&id),
        Arc::clone(&correlation),
        Arc::clone(&causation),
    ];

    let envelope = handle(&middleware(true), hey(stamps));

    assert_stamps(&[&id], &envelope, MessageIdStamp::CLASS);
    assert_stamps(&[&correlation], &envelope, CorrelationStamp::CLASS);
    assert_stamps(&[&causation], &envelope, CausationStamp::CLASS);
}

#[test]
fn testAMessageDispatchedAgainWhileItIsHandledIsNotItsOwnCause() {
    let id = || stamp(MessageIdStamp::new("the-message-id"));
    let correlation = stamp(CorrelationStamp::new("the-message-id"));
    let copy = hey(vec![id(), correlation, received("sync")]);

    let (_, copy) = handle_nested(&middleware(true), hey(vec![id()]), copy);

    assert_eq!(None, causation_id(&copy));
    assert_eq!(Some("the-message-id"), message_id(&copy).as_deref());
}

#[test]
fn testAMessageHandledThroughTheSyncTransportIsNotItsOwnCause() {
    let recorder = recorder();
    let late = LateBus::default();
    let senders = LateSenders::default();
    senders.set(
        "sync",
        Arc::new(SyncTransport::new(Arc::new(late.clone()) as _)),
    );
    let locator = SendersLocator::new(
        senders_map(&[(DUMMY_MESSAGE, &["sync"])]),
        Arc::new(senders),
    );
    let bus = bus_of(
        &late,
        vec![
            middleware(true),
            Arc::clone(&recorder) as Middleware,
            Arc::new(SendMessageMiddleware::new(Arc::new(locator), None, true)),
            handle_middleware(vec![
                (
                    DUMMY_MESSAGE,
                    vec![dispatching(late.clone(), second_message)],
                ),
                (SECOND_MESSAGE, vec![no_op_handler()]),
            ]),
        ],
    );

    bus.dispatch(dummy_message("Hey"), vec![]).unwrap();

    let envelopes = recorder.envelopes();
    let [sent, handled, child] = envelopes.as_slice() else {
        panic!("{} envelopes", envelopes.len());
    };
    let id = message_id(sent);
    assert!(id.is_some());
    assert!(handled.last(received("sync").class()).is_some());
    assert_eq!(id, message_id(handled));
    assert_eq!(None, causation_id(handled));
    assert_eq!(id, causation_id(child));
    assert_eq!(id, correlation_id(child));
}

#[test]
fn testTheGivenGeneratorIsUsed() {
    let generate = Arc::new(|| Ok("the-generated-id".to_owned()));
    let middleware = FlowContextMiddleware::new(true, Some(generate));

    let envelope = handle(&middleware, hey(vec![]));

    assert_eq!(Some("the-generated-id"), message_id(&envelope).as_deref());
}

#[test]
fn testTheDefaultGeneratorProducesDistinctIds() {
    let middleware = middleware(true);

    let first = message_id(&handle(&middleware, hey(vec![]))).unwrap();
    let second = message_id(&handle(&middleware, second(vec![]))).unwrap();

    assert_eq!(32, first.len());
    let hexadecimal = |byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f');
    assert!(first.bytes().all(hexadecimal), "{first}");
    assert_ne!(first, second);
}

#[test]
fn testAFlowIsIdentifiedThroughARealBus() {
    let recorder = recorder();
    let late = LateBus::default();
    let bus = bus_of(
        &late,
        vec![
            middleware(true),
            Arc::clone(&recorder) as Middleware,
            handle_middleware(vec![
                (
                    DUMMY_MESSAGE,
                    vec![dispatching(late.clone(), second_message)],
                ),
                (
                    SECOND_MESSAGE,
                    vec![dispatching(late.clone(), third_message)],
                ),
                (THIRD_MESSAGE, vec![no_op_handler()]),
            ]),
        ],
    );

    bus.dispatch(dummy_message("Hey"), vec![]).unwrap();

    let envelopes = recorder.envelopes();
    let [root, child, grandchild] = envelopes.as_slice() else {
        panic!("{} envelopes", envelopes.len());
    };
    let correlation = correlation_id(root);
    assert!(correlation.is_some());
    assert_eq!(message_id(root), correlation);
    assert_eq!(correlation, correlation_id(child));
    assert_eq!(correlation, correlation_id(grandchild));
    assert_eq!(None, causation_id(root));
    assert_eq!(message_id(root), causation_id(child));
    assert_eq!(message_id(child), causation_id(grandchild));
    let ids: HashSet<_> = envelopes.iter().map(message_id).collect();
    assert_eq!(3, ids.len());
}

#[test]
fn testTheStackUnwindsWhenHandlingThrows() {
    let middleware = middleware(true);
    let exception = thrown("RuntimeException", "Thrown from next middleware.");

    let error = middleware
        .handle(hey(vec![trace("abc")]), &throwing_stack(&exception))
        .expect_err("The exception of the next middleware should bubble up.");
    assert_eq!(
        "Thrown from next middleware.",
        error.message().to_string_lossy()
    );

    let envelope = handle(&middleware, second(vec![]));
    assert_eq!(None, causation_id(&envelope));
    assert!(message_id(&envelope).is_some());
    assert_eq!(message_id(&envelope), correlation_id(&envelope));
    assert_stamps(&[], &envelope, TRACE);
}

/// `createDelayingBus($recorder, $handler)`: the handler gets the bus and
/// the text of the message.
fn delaying_bus(
    handler: impl Fn(&LateBus, &str) -> Result<()> + Send + Sync + 'static,
) -> (Arc<MessageBus>, Arc<RecordingMiddleware>) {
    let recorder = recorder();
    let late = LateBus::default();
    let handler_bus = late.clone();
    let handler = HandlerDescriptor::closure(
        move |arguments| {
            let Some(Value::Object(message)) = arguments.first() else {
                panic!("no message");
            };
            handler(&handler_bus, &message_text(message)).map(|()| Value::Null)
        },
        PhpArray::new(),
    );
    let bus = bus_of(
        &late,
        vec![
            middleware(true),
            Arc::new(DispatchAfterCurrentBusMiddleware::new()),
            Arc::clone(&recorder) as Middleware,
            handle_middleware(vec![(DUMMY_MESSAGE, vec![handler])]),
        ],
    );
    (bus, recorder)
}

fn dispatch(bus: &LateBus, message: &str) -> Result<()> {
    bus.dispatch(dummy_message(message), vec![]).map(|_| ())
}

/// Dispatches `message` after the current bus, with these other stamps.
fn delay(bus: &LateBus, message: &str, mut stamps: Vec<Stamp>) -> Result<()> {
    stamps.insert(0, stamp(DispatchAfterCurrentBusStamp::new()));
    bus.dispatch(dummy_message(message), stamps).map(|_| ())
}

#[test]
fn testAMessageHandledAfterTheCurrentBusIsTheContextOfWhatItsHandlerDispatches() {
    let (bus, recorder) = delaying_bus(|bus, message| match message {
        "root" => delay(bus, "delayed", vec![trace("delayed")]),
        "delayed" => dispatch(bus, "child"),
        "child" => Ok(()),
        _ => panic!("unexpected message {message}"),
    });
    let acme = tenant("acme");

    bus.dispatch(
        dummy_message("root"),
        vec![trace("root"), Arc::clone(&acme)],
    )
    .unwrap();

    let envelopes = recorder.envelopes();
    assert_eq!(vec!["root", "delayed", "child"], texts(&envelopes));
    let [root, delayed, child] = envelopes.as_slice() else {
        unreachable!();
    };
    assert!(message_id(root).is_some());
    assert_eq!(message_id(root), causation_id(delayed));
    assert_eq!(message_id(delayed), causation_id(child));
    assert_eq!(correlation_id(root), correlation_id(delayed));
    assert_eq!(correlation_id(root), correlation_id(child));
    assert_eq!(vec!["delayed"], stamp_values(delayed, TRACE));
    assert_stamps(&[&acme], delayed, TENANT);
    assert_eq!(vec!["delayed"], stamp_values(child, TRACE));
    assert_stamps(&[&acme], child, TENANT);
}

#[test]
fn testAMessageHandledAfterTheCurrentBusIsTheContextOfTheMessageItDelays() {
    let (bus, recorder) = delaying_bus(|bus, message| match message {
        "root" => delay(bus, "delayed", vec![trace("delayed")]),
        "delayed" => delay(bus, "delayed again", vec![]),
        "delayed again" => dispatch(bus, "child"),
        "child" => Ok(()),
        _ => panic!("unexpected message {message}"),
    });

    bus.dispatch(dummy_message("root"), vec![trace("root")])
        .unwrap();

    let envelopes = recorder.envelopes();
    assert_eq!(
        vec!["root", "delayed", "delayed again", "child"],
        texts(&envelopes)
    );
    let [root, delayed, delayed_again, child] = envelopes.as_slice() else {
        unreachable!();
    };
    assert_eq!(None, causation_id(root));
    assert!(message_id(root).is_some());
    assert_eq!(message_id(root), causation_id(delayed));
    assert_eq!(message_id(delayed), causation_id(delayed_again));
    assert_eq!(message_id(delayed_again), causation_id(child));
    assert_eq!(vec!["delayed"], stamp_values(delayed_again, TRACE));
    assert_eq!(vec!["delayed"], stamp_values(child, TRACE));
}

#[test]
fn testTheStackUnwindsWhenAMessageHandledAfterTheCurrentBusFails() {
    let (bus, recorder) = delaying_bus(|bus, message| match message {
        "root" => {
            delay(bus, "failing", vec![trace("failing")])?;
            delay(bus, "delayed", vec![trace("delayed")])
        }
        "failing" => Err(thrown("RuntimeException", "Failing delayed handler.")),
        "delayed" => dispatch(bus, "child"),
        "child" | "next root" => Ok(()),
        _ => panic!("unexpected message {message}"),
    });

    let error = bus
        .dispatch(dummy_message("root"), vec![trace("root")])
        .expect_err("The failure of the delayed handler should bubble up.");
    let error = downcast::<DelayedMessageHandlingException>(&error).unwrap();
    let wrapped = error.get_wrapped_exceptions(Some("RuntimeException"), true);
    assert_eq!(
        "Failing delayed handler.",
        wrapped[0].1.message().to_string_lossy()
    );
    bus.dispatch(dummy_message("next root"), vec![]).unwrap();

    let envelopes = recorder.envelopes();
    assert_eq!(
        vec!["root", "failing", "delayed", "child", "next root"],
        texts(&envelopes)
    );
    let [_, _, delayed, child, next_root] = envelopes.as_slice() else {
        unreachable!();
    };
    assert!(message_id(delayed).is_some());
    assert_eq!(message_id(delayed), causation_id(child));
    assert_eq!(vec!["delayed"], stamp_values(child, TRACE));
    assert_eq!(None, causation_id(next_root));
    assert_eq!(message_id(next_root), correlation_id(next_root));
    assert_stamps(&[], next_root, TRACE);
}
