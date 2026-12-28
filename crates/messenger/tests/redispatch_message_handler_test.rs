//! Upstream: symfony/messenger Tests/Handler/RedispatchMessageHandlerTest.php

use std::sync::{Arc, Mutex, OnceLock, Weak};

use php2rs_compatibility_tools::value::{Object, PhpArray, Value};
use php2rs_rustfony_messenger::container::ServiceMap;
use php2rs_rustfony_messenger::handler::redispatch_message_handler::RedispatchMessageHandler;
use php2rs_rustfony_messenger::handler::{HandlerDescriptor, HandlersLocator};
use php2rs_rustfony_messenger::middleware::{HandleMessageMiddleware, SendMessageMiddleware};
use php2rs_rustfony_messenger::redispatch_message::{RedispatchMessage, TransportNames};
use php2rs_rustfony_messenger::stamp::{HandledStamp, TransportNamesStamp};
use php2rs_rustfony_messenger::transport::sender::{SenderInterface, SendersLocator};
use php2rs_rustfony_messenger::{Envelope, MessageBus, MessageBusInterface};
use rstest::rstest;

use crate::support::{DUMMY_MESSAGE, MockBus, MockSender, dummy_message, enveloped};

fn one(name: &str) -> TransportNames {
    TransportNames::Name(name.to_owned())
}

fn list(names: &[&str]) -> TransportNames {
    TransportNames::List(names.iter().map(|&name| name.to_owned()).collect())
}

/// `new RedispatchMessage($message, $transportNames)`.
fn redispatch(message: Object, transport_names: TransportNames) -> Object {
    RedispatchMessage::new(message, transport_names).into_object()
}

/// `createBus($sendersMap, $senders, $handled)`: handles the redispatched
/// messages with the handler under test, and the others in process.
fn create_bus(
    senders_map: &[(&str, &[&str])],
    senders: &[(&str, &Arc<MockSender>)],
    handled: &Arc<Mutex<Vec<Value>>>,
) -> Arc<MessageBus> {
    let mut senders_locator = ServiceMap::<dyn SenderInterface>::default();
    for (alias, sender) in senders {
        senders_locator.set(*alias, Arc::clone(sender) as Arc<dyn SenderInterface>);
    }
    let bus: Arc<OnceLock<Weak<MessageBus>>> = Arc::default();
    let redispatching = Arc::clone(&bus);
    let handled = Arc::clone(handled);
    let handlers = HandlersLocator::new(vec![
        (
            RedispatchMessage::CLASS.to_owned(),
            vec![HandlerDescriptor::closure(
                move |arguments| {
                    let bus = redispatching.get().and_then(Weak::upgrade).unwrap();
                    let message = arguments[0].as_object().unwrap();
                    RedispatchMessageHandler::new(bus)
                        .invoke(RedispatchMessage::of(message).unwrap())
                },
                PhpArray::new(),
            )],
        ),
        (
            DUMMY_MESSAGE.to_owned(),
            vec![HandlerDescriptor::closure(
                move |arguments| {
                    handled.lock().unwrap().push(arguments[0].clone());
                    Ok(Value::from("handled in process"))
                },
                PhpArray::new(),
            )],
        ),
    ]);
    let senders_map = senders_map
        .iter()
        .map(|(class, aliases)| {
            let aliases = aliases.iter().map(|&alias| alias.to_owned()).collect();
            ((*class).to_owned(), aliases)
        })
        .collect();
    let senders = SendersLocator::new(senders_map, Arc::new(senders_locator));

    let message_bus = Arc::new(MessageBus::new(vec![
        Arc::new(SendMessageMiddleware::new(Arc::new(senders), None, true)),
        Arc::new(HandleMessageMiddleware::new(
            Arc::new(handlers),
            false,
            None,
        )),
    ]));
    bus.set(Arc::downgrade(&message_bus)).unwrap();
    message_bus
}

/// `$envelope->last(HandledStamp::class)->getResult()`.
fn result(envelope: &Envelope) -> Value {
    let stamp = envelope.last_of::<HandledStamp>(HandledStamp::CLASS);
    stamp.unwrap().get_result().clone()
}

const TO_ASYNC: &[(&str, &[&str])] = &[(DUMMY_MESSAGE, &["async"])];

#[test]
fn testHandlingARedispatchMessageIsDeprecated() {
    let message = dummy_message("hello");
    let bus = MockBus::returning(Envelope::new(Arc::clone(&message), vec![]));

    let ((), deprecations) = symfony_deprecation_contracts::collect(|| {
        RedispatchMessageHandler::new(Arc::clone(&bus) as _)
            .invoke(&RedispatchMessage::new(message, one("async")))
            .unwrap();
    });

    assert_eq!(1, bus.calls());
    let messages: Vec<_> = deprecations
        .iter()
        .map(|deprecation| String::from_utf8_lossy(&deprecation.message))
        .collect();
    assert_eq!(
        [
            "Since symfony/messenger 8.2: Dispatching a \"Symfony\\Component\\Messenger\\Message\\RedispatchMessage\" to a bus is deprecated, dispatch the message it wraps with a \"Symfony\\Component\\Messenger\\Stamp\\TransportNamesStamp\" instead."
        ],
        *messages
    );
}

#[test]
fn testRedispatchWithTransportNamesAddsTransportNamesStamp() {
    let message = dummy_message("hello");
    let outcomes = Arc::new(HandledStamp::new(Value::from("result"), "handler"));
    let bus = MockBus::returning(Envelope::new(Arc::clone(&message), vec![outcomes]));

    let handler = RedispatchMessageHandler::new(Arc::clone(&bus) as _);

    assert_eq!(
        Value::from("result"),
        handler
            .invoke(&RedispatchMessage::new(
                Arc::clone(&message),
                list(&["async"])
            ))
            .unwrap()
    );
    let calls = bus.calls.lock().unwrap();
    let [(dispatched, stamps)] = calls.as_slice() else {
        panic!("one call expected");
    };
    assert!(Arc::ptr_eq(&message, dispatched));
    assert_eq!(1, stamps.len());
    let stamp = (&*stamps[0] as &dyn php2rs_compatibility_tools::value::PhpObject)
        .downcast_ref::<TransportNamesStamp>()
        .unwrap();
    assert_eq!(["async"], stamp.get_transport_names().as_slice());
}

#[test]
fn testRedispatchWithoutTransportNamesAddsNoTransportNamesStamp() {
    let message = dummy_message("hello");
    let bus = MockBus::returning(Envelope::new(Arc::clone(&message), vec![]));

    RedispatchMessageHandler::new(Arc::clone(&bus) as _)
        .invoke(&RedispatchMessage::new(Arc::clone(&message), list(&[])))
        .unwrap();

    let calls = bus.calls.lock().unwrap();
    let [(dispatched, stamps)] = calls.as_slice() else {
        panic!("one call expected");
    };
    assert!(Arc::ptr_eq(&message, dispatched));
    assert_eq!(0, stamps.len());
}

#[rstest]
#[case(list(&[]))]
#[case(one(""))]
#[case(list(&[""]))]
fn testRedispatchWithoutTransportNamesSendsToTheConfiguredSender(
    #[case] transport_names: TransportNames,
) {
    let sender = Arc::new(MockSender::default());
    let handled = Arc::default();
    let bus = create_bus(TO_ASYNC, &[("async", &sender)], &handled);

    let envelope = bus
        .dispatch(redispatch(dummy_message("hello"), transport_names), vec![])
        .unwrap();

    assert_eq!(1, sender.sent().len());
    assert_eq!(0, handled.lock().unwrap().len());
    assert_eq!(Value::Null, result(&envelope));
}

#[test]
fn testRedispatchWithoutTransportNamesIsHandledInProcessWhenNoSenderIsConfigured() {
    let sender = Arc::new(MockSender::default());
    let handled = Arc::default();
    let bus = create_bus(&[], &[("async", &sender)], &handled);

    let envelope = bus
        .dispatch(redispatch(dummy_message("hello"), list(&[])), vec![])
        .unwrap();

    assert_eq!(0, sender.sent().len());
    assert_eq!(1, handled.lock().unwrap().len());
    assert_eq!(Value::from("handled in process"), result(&envelope));
}

#[rstest]
#[case(one("0"))]
#[case(list(&["0"]))]
fn testRedispatchUsesATransportNamedZero(#[case] transport_names: TransportNames) {
    let zero = Arc::new(MockSender::default());
    let sender = Arc::new(MockSender::default());
    let senders = [("0", &zero), ("async", &sender)];
    let bus = create_bus(TO_ASYNC, &senders, &Arc::default());

    bus.dispatch(redispatch(dummy_message("hello"), transport_names), vec![])
        .unwrap();

    assert_eq!(1, zero.sent().len());
    assert_eq!(0, sender.sent().len());
}

/// `new Envelope(new DummyMessage('hello'), [new TransportNamesStamp($names)])`.
fn with_transport_names(names: &[&str]) -> Object {
    let names: Vec<String> = names.iter().map(|&name| name.to_owned()).collect();
    enveloped(
        dummy_message("hello"),
        vec![Arc::new(TransportNamesStamp::new(names))],
    )
}

#[test]
fn testRedispatchKeepsTheTransportNamesStampOfTheInnerEnvelope() {
    let inner = Arc::new(MockSender::default());
    let sender = Arc::new(MockSender::default());
    let senders = [("inner", &inner), ("async", &sender)];
    let bus = create_bus(TO_ASYNC, &senders, &Arc::default());

    bus.dispatch(
        redispatch(with_transport_names(&["inner"]), list(&[])),
        vec![],
    )
    .unwrap();

    assert_eq!(1, inner.sent().len());
    assert_eq!(0, sender.sent().len());
}

#[test]
fn testRedispatchWithAnEmptyTransportNamesStampIsHandledInProcess() {
    let sender = Arc::new(MockSender::default());
    let handled = Arc::default();
    let bus = create_bus(TO_ASYNC, &[("async", &sender)], &handled);

    bus.dispatch(redispatch(with_transport_names(&[]), list(&[])), vec![])
        .unwrap();

    assert_eq!(0, sender.sent().len());
    assert_eq!(1, handled.lock().unwrap().len());
}
