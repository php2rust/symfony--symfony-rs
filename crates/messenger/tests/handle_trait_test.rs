//! Upstream: symfony/messenger Tests/HandleTraitTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_messenger::exception::ExceptionClass;
use php2rs_rustfony_messenger::stamp::{HandledStamp, stamp};
use php2rs_rustfony_messenger::{Envelope, HandleTrait, MessageBusInterface};

use crate::support::{MockBus, an_envelope_stamp, dummy_message, same_stamp};

const TEST_QUERY_BUS: &str = "Symfony\\Component\\Messenger\\Tests\\TestQueryBus";

/// `new TestQueryBus($messageBus)`.
fn query_bus(bus: Option<Arc<MockBus>>) -> HandleTrait {
    HandleTrait::new(
        TEST_QUERY_BUS,
        bus.map(|bus| bus as Arc<dyn MessageBusInterface>),
    )
}

fn handled(result: &str, handler: &str) -> php2rs_rustfony_messenger::stamp::Stamp {
    stamp(HandledStamp::new(Value::from(result), handler))
}

#[test]
fn testItThrowsOnNoMessageBusInstance() {
    let error = query_bus(None)
        .handle(dummy_message("Hello"), vec![])
        .unwrap_err();
    assert!(error.is_a(&ExceptionClass::Logic.class()));
    assert_eq!(
        error.message(),
        "You must provide a \"Symfony\\Component\\Messenger\\MessageBusInterface\" instance in the \"Symfony\\Component\\Messenger\\Tests\\TestQueryBus::$messageBus\" property, but that property has not been initialized yet."
    );
}

#[test]
fn testHandleReturnsHandledStampResult() {
    let query = dummy_message("Hello");
    let bus = MockBus::returning(Envelope::new(
        Arc::clone(&query),
        vec![handled("result", "DummyHandler::__invoke")],
    ));
    assert_eq!(
        Value::from("result"),
        query_bus(Some(Arc::clone(&bus)))
            .handle(query, vec![])
            .unwrap()
    );
    assert_eq!(1, bus.calls());
}

#[test]
fn testHandleAcceptsEnvelopes() {
    let envelope = Envelope::new(
        dummy_message("Hello"),
        vec![handled("result", "DummyHandler::__invoke")],
    );
    let bus = MockBus::returning(envelope.clone());
    assert_eq!(
        Value::from("result"),
        query_bus(Some(Arc::clone(&bus)))
            .handle(envelope.into_object(), vec![])
            .unwrap()
    );
    assert_eq!(1, bus.calls());
}

#[test]
fn testHandleWithStamps() {
    let query = dummy_message("Hello");
    let bus = MockBus::returning(Envelope::new(
        Arc::clone(&query),
        vec![handled("result", "DummyHandler::__invoke")],
    ));
    let stamp = an_envelope_stamp();
    query_bus(Some(Arc::clone(&bus)))
        .handle(Arc::clone(&query), vec![Arc::clone(&stamp)])
        .unwrap();

    let calls = bus.calls.lock().unwrap();
    assert_eq!(1, calls.len());
    assert!(Arc::ptr_eq(&query, &calls[0].0));
    assert_eq!(1, calls[0].1.len());
    assert!(same_stamp(&stamp, &calls[0].1[0]));
}

#[test]
fn testHandleThrowsOnNoHandledStamp() {
    let query = dummy_message("Hello");
    let bus = MockBus::returning(Envelope::new(Arc::clone(&query), vec![]));
    let error = query_bus(Some(bus)).handle(query, vec![]).unwrap_err();
    assert!(error.is_a(&ExceptionClass::Logic.class()));
    assert_eq!(
        error.message(),
        "Message of type \"Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyMessage\" was handled zero times. Exactly one handler is expected when using \"Symfony\\Component\\Messenger\\Tests\\TestQueryBus::handle()\"."
    );
}

#[test]
fn testHandleThrowsOnMultipleHandledStamps() {
    let query = dummy_message("Hello");
    let bus = MockBus::returning(Envelope::new(
        Arc::clone(&query),
        vec![
            handled("first_result", "FirstDummyHandler::__invoke"),
            handled("second_result", "SecondDummyHandler::__invoke"),
        ],
    ));
    let error = query_bus(Some(bus)).handle(query, vec![]).unwrap_err();
    assert!(error.is_a(&ExceptionClass::Logic.class()));
    assert_eq!(
        error.message(),
        "Message of type \"Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyMessage\" was handled multiple times. Only one handler is expected when using \"Symfony\\Component\\Messenger\\Tests\\TestQueryBus::handle()\", got 2: \"FirstDummyHandler::__invoke\", \"SecondDummyHandler::__invoke\"."
    );
}
