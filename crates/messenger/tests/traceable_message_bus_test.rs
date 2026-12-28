//! Upstream: symfony/messenger Tests/TraceableMessageBusTest.php Tests/Fixtures/TestTracesWithHandleTraitAction.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Object, Value};
use php2rs_rustfony_messenger::exception::{Result, thrown};
use php2rs_rustfony_messenger::stamp::{DelayStamp, HandledStamp, Stamp};
use php2rs_rustfony_messenger::traceable_message_bus::{Caller, DispatchedMessage};
use php2rs_rustfony_messenger::{
    BatchDispatcher, Envelope, HandleTrait, MessageBus, MessageBusInterface, TraceableMessageBus,
};

use crate::support::{MockBus, an_envelope_stamp, dummy_message, same_stamp};

/// `['name' => 'TraceableMessageBusTest.php', 'file' => __FILE__, 'line'
/// => $line]`.
fn here(line: u32) -> Caller {
    Caller {
        name: "traceable_message_bus_test.rs".to_owned(),
        file: Some(file!().to_owned()),
        line: Some(line),
    }
}

fn same_stamps(expected: &[Stamp], actual: &[Stamp]) -> bool {
    expected.len() == actual.len() && expected.iter().zip(actual).all(|(a, b)| same_stamp(a, b))
}

/// `assertEquals([...], $actualTracedMessage)` without `callTime`.
fn assert_traced(
    traced: &DispatchedMessage,
    message: &Object,
    stamps: &[Stamp],
    stamps_after_dispatch: &[Stamp],
    caller: &Caller,
) {
    assert!(Arc::ptr_eq(message, &traced.message));
    assert!(same_stamps(stamps, &traced.stamps));
    assert!(same_stamps(
        stamps_after_dispatch,
        &traced.stamps_after_dispatch
    ));
    assert_eq!(caller, &traced.caller);
}

/// The calls of a `MockBus`: one, with this message.
fn called_once_with(bus: &MockBus, message: &Object) -> Vec<Stamp> {
    let calls = bus.calls.lock().unwrap();
    assert_eq!(1, calls.len());
    assert!(Arc::ptr_eq(message, &calls[0].0));
    calls[0].1.clone()
}

#[test]
fn testItTracesDispatch() {
    let message = dummy_message("Hello");

    let stamp: Stamp = Arc::new(DelayStamp::new(5));
    let bus = MockBus::returning(Envelope::new(
        Arc::clone(&message),
        vec![Arc::clone(&stamp)],
    ));

    let traceable_bus =
        TraceableMessageBus::new(Arc::clone(&bus) as Arc<dyn MessageBusInterface>, None);
    let line = line!() + 2; // the line of `.dispatch(`
    traceable_bus
        .dispatch(Arc::clone(&message), vec![Arc::clone(&stamp)])
        .unwrap();
    let traced_messages = traceable_bus.get_dispatched_messages();
    assert_eq!(1, traced_messages.len());
    assert!(traced_messages[0].exception.is_none());
    assert_traced(
        &traced_messages[0],
        &message,
        &[Arc::clone(&stamp)],
        &[Arc::clone(&stamp)],
        &here(line),
    );
    assert!(same_stamps(&[stamp], &called_once_with(&bus, &message)));
}

/// `TestTracesWithHandleTraitAction`.
struct TestTracesWithHandleTraitAction(HandleTrait);

impl TestTracesWithHandleTraitAction {
    /// The line of the `handle()` call in `invoke()`.
    const HANDLE_LINE: u32 = line!() + 4;

    /// `__invoke($message)`.
    fn invoke(&self, message: Object) -> Result<Value> {
        self.0.handle(message, Vec::new())
    }
}

#[test]
fn testItTracesDispatchWhenHandleTraitIsUsed() {
    let message = dummy_message("Hello");

    let stamp: Stamp = Arc::new(HandledStamp::new(Value::from("result"), "handlerName"));
    let bus = MockBus::returning(
        Envelope::new(Arc::clone(&message), Vec::new()).with([Arc::clone(&stamp)]),
    );

    let traceable_bus = Arc::new(TraceableMessageBus::new(
        Arc::clone(&bus) as Arc<dyn MessageBusInterface>,
        None,
    ));
    TestTracesWithHandleTraitAction(HandleTrait::new(
        "Symfony\\Component\\Messenger\\Tests\\Fixtures\\TestTracesWithHandleTraitAction",
        Some(Arc::clone(&traceable_bus) as Arc<dyn MessageBusInterface>),
    ))
    .invoke(Arc::clone(&message))
    .unwrap();
    let traced_messages = traceable_bus.get_dispatched_messages();
    assert_eq!(1, traced_messages.len());
    assert_traced(
        &traced_messages[0],
        &message,
        &[],
        &[stamp],
        &here(TestTracesWithHandleTraitAction::HANDLE_LINE),
    );
    called_once_with(&bus, &message);
}

#[test]
fn testItTracesDispatchWithEnvelope() {
    let message = dummy_message("Hello");
    let stamp = an_envelope_stamp();
    let envelope = Envelope::new(Arc::clone(&message), Vec::new()).with([Arc::clone(&stamp)]);

    let bus = MockBus::returning(envelope.clone());

    let traceable_bus =
        TraceableMessageBus::new(Arc::clone(&bus) as Arc<dyn MessageBusInterface>, None);
    let line = line!() + 2; // the line of `.dispatch(`
    traceable_bus
        .dispatch(envelope.into_object(), Vec::new())
        .unwrap();
    let traced_messages = traceable_bus.get_dispatched_messages();
    assert_eq!(1, traced_messages.len());
    assert_traced(
        &traced_messages[0],
        &message,
        &[Arc::clone(&stamp)],
        &[stamp],
        &here(line),
    );
    assert_eq!(1, bus.calls());
}

#[test]
fn testItCollectsStampsAddedDuringDispatch() {
    let message = dummy_message("Hello");
    let stamp = an_envelope_stamp();
    let envelope = Envelope::new(Arc::clone(&message), Vec::new()).with([Arc::clone(&stamp)]);

    let another_stamp = an_envelope_stamp();
    let bus = MockBus::returning(envelope.with([Arc::clone(&another_stamp)]));

    let traceable_bus =
        TraceableMessageBus::new(Arc::clone(&bus) as Arc<dyn MessageBusInterface>, None);
    let line = line!() + 2; // the line of `.dispatch(`
    traceable_bus
        .dispatch(envelope.into_object(), Vec::new())
        .unwrap();
    let traced_messages = traceable_bus.get_dispatched_messages();
    assert_eq!(1, traced_messages.len());
    assert_traced(
        &traced_messages[0],
        &message,
        &[Arc::clone(&stamp)],
        &[stamp, another_stamp],
        &here(line),
    );
    assert_eq!(1, bus.calls());
}

/// `createMock(MessageBusInterface::class)` that throws.
fn throwing_bus(exception: &php2rs_rustfony_messenger::exception::Throwable) -> Arc<MockBus> {
    let exception = Arc::clone(exception);
    Arc::new(MockBus {
        calls: Mutex::default(),
        answer: Box::new(move || Err(Arc::clone(&exception))),
    })
}

#[test]
fn testItTracesExceptions() {
    let message = dummy_message("Hello");

    let exception = thrown("RuntimeException", "Meh.");
    let bus = throwing_bus(&exception);

    let traceable_bus =
        TraceableMessageBus::new(Arc::clone(&bus) as Arc<dyn MessageBusInterface>, None);

    let line = line!() + 2; // the line of `.dispatch(`
    let e = traceable_bus
        .dispatch(Arc::clone(&message), Vec::new())
        .unwrap_err();
    assert!(Arc::ptr_eq(&exception, &e));

    let traced_messages = traceable_bus.get_dispatched_messages();
    assert_eq!(1, traced_messages.len());
    assert!(Arc::ptr_eq(
        &exception,
        traced_messages[0].exception.as_ref().unwrap()
    ));
    assert_traced(&traced_messages[0], &message, &[], &[], &here(line));
    called_once_with(&bus, &message);
}

#[test]
fn testItTracesExceptionsWhenMessageBusIsFiredFromArrayCallback() {
    let message = dummy_message("Hello");
    let exception = thrown("RuntimeException", "");

    let bus = throwing_bus(&exception);

    let traceable_bus =
        TraceableMessageBus::new(Arc::clone(&bus) as Arc<dyn MessageBusInterface>, None);

    // array_map($traceableBus->dispatch(...), [$message])
    let result: Result<Vec<Envelope>> = std::iter::once(Arc::clone(&message))
        .map(|message| traceable_bus.dispatch(message, Vec::new()))
        .collect();

    assert!(Arc::ptr_eq(&exception, &result.unwrap_err()));
    called_once_with(&bus, &message);
}

#[test]
fn testItTracesTheCallerWhenDispatchIsCalledFromAnInternalFunction() {
    let traceable_bus = TraceableMessageBus::new(Arc::new(MessageBus::new(Vec::new())), None);

    let line = line!() + 2; // the line of the dispatch() call in the closure
    let _: Vec<Result<Envelope>> = std::iter::once(dummy_message("Hello"))
        .map(|message| traceable_bus.dispatch(message, Vec::new()))
        .collect();

    assert_eq!(
        here(line),
        traceable_bus.get_dispatched_messages()[0].caller
    );
}

/// The anonymous bus that decorates the traceable bus.
struct DecoratingBus(Arc<dyn MessageBusInterface>);

impl MessageBusInterface for DecoratingBus {
    fn dispatch(&self, message: Object, stamps: Vec<Stamp>) -> Result<Envelope> {
        self.0.dispatch(message, stamps)
    }
}

#[test]
fn testItTracesTheCallerWhenADecoratingBusIsCalledFromAnInternalFunction() {
    let traceable_bus = Arc::new(TraceableMessageBus::new(
        Arc::new(MessageBus::new(Vec::new())),
        None,
    ));
    let bus = DecoratingBus(Arc::clone(&traceable_bus) as Arc<dyn MessageBusInterface>);

    let line = line!() + 2; // the line of the dispatch() call in the closure
    let _: Vec<Result<Envelope>> = std::iter::once(dummy_message("Hello"))
        .map(|message| bus.dispatch(message, Vec::new()))
        .collect();

    assert_eq!(
        here(line),
        traceable_bus.get_dispatched_messages()[0].caller
    );
}

/// `new TraceableMessageBus($bus)`, whose bus gives an envelope of
/// `message`.
fn traceable(message: &Object) -> Arc<TraceableMessageBus> {
    let bus = MockBus::returning(Envelope::new(Arc::clone(message), vec![]));
    Arc::new(TraceableMessageBus::new(bus, None))
}

#[test]
fn testItTracesTheCallerOfTheBatchDispatcher() {
    let message = dummy_message("Hello");
    let traceable_bus = traceable(&message);

    let dispatcher = BatchDispatcher::new(Arc::clone(&traceable_bus) as _);
    let line = line!() + 1;
    dispatcher.dispatch([message], &[]).unwrap();

    let messages = traceable_bus.get_dispatched_messages();
    assert_eq!(1, messages.len());
    assert_eq!(here(line), messages[0].caller);
}

#[test]
fn testItTracesTheCallerOfTheBatchDispatcherBus() {
    let message = dummy_message("Hello");
    let traceable_bus = traceable(&message);

    let dispatcher = BatchDispatcher::new(Arc::clone(&traceable_bus) as _);
    let line = line!() + 2; // the line of the dispatch() call in the closure
    dispatcher
        .run(|bus| bus.dispatch(message, vec![]).map(drop))
        .unwrap();

    let messages = traceable_bus.get_dispatched_messages();
    assert_eq!(1, messages.len());
    assert_eq!(here(line), messages[0].caller);
}
