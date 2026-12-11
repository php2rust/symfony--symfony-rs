//! Upstream: symfony/messenger Tests/Middleware/DispatchAfterCurrentBusMiddlewareTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php_value::{Object, PhpArray, PhpObject, Value};
use symfony_messenger::exception::{
    DelayedMessageHandlingException, Result, WrappedExceptions, downcast, thrown,
};
use symfony_messenger::middleware::{
    DispatchAfterCurrentBusMiddleware, Middleware, MiddlewareInterface, StackInterface,
};
use symfony_messenger::stamp::{DispatchAfterCurrentBusStamp, stamp};
use symfony_messenger::{Envelope, MessageBus, MessageBusInterface};

use crate::support::{CallbackMiddleware, dummy_message};

const DUMMY_EVENT: &str = "Symfony\\Component\\Messenger\\Tests\\Middleware\\DummyEvent";

/// `DummyEvent`.
#[derive(Debug)]
struct DummyEvent(&'static str);

impl PhpObject for DummyEvent {
    fn class(&self) -> &str {
        DUMMY_EVENT
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(format!("\0{DUMMY_EVENT}\0message"), Value::from(self.0));
        properties
    }
}

fn event(message: &'static str) -> Object {
    Arc::new(DummyEvent(message))
}

/// `new Envelope($message, [new DispatchAfterCurrentBusStamp()])`.
fn after_current_bus(message: &Object) -> Object {
    Envelope::new(
        Arc::clone(message),
        vec![stamp(DispatchAfterCurrentBusStamp::new())],
    )
    .into_object()
}

/// `DispatchingMiddleware`.
struct DispatchingMiddleware {
    bus: Arc<MessageBus>,
    messages: Vec<Object>,
}

impl MiddlewareInterface for DispatchingMiddleware {
    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        for event in &self.messages {
            self.bus.dispatch(Arc::clone(event), vec![])?;
        }
        stack.next().handle(envelope, stack)
    }
}

/// `FailingDispatchingMiddleware`.
struct FailingDispatchingMiddleware {
    bus: Arc<MessageBus>,
    message: Object,
}

impl MiddlewareInterface for FailingDispatchingMiddleware {
    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        match self.bus.dispatch(Arc::clone(&self.message), vec![]) {
            Err(e) if !e.is_a("RuntimeException") => return Err(e),
            _ => {}
        }
        stack.next().handle(envelope, stack)
    }
}

/// The messages a handling middleware saw, in order.
type Seen = Arc<Mutex<Vec<Object>>>;

fn same_series(expected: &[&Object], seen: &Seen) -> bool {
    let seen = seen.lock().unwrap();
    expected.len() == seen.len()
        && expected
            .iter()
            .zip(seen.iter())
            .all(|(a, b)| Arc::ptr_eq(a, b))
}

/// A handling middleware that records the messages, then runs `callback`.
fn handling_middleware(
    seen: &Seen,
    callback: impl Fn(usize, Envelope, &dyn StackInterface) -> Result<Envelope> + Send + Sync + 'static,
) -> Arc<CallbackMiddleware> {
    let seen = Arc::clone(seen);
    let call = AtomicUsize::new(0);
    CallbackMiddleware::new(move |envelope, stack| {
        seen.lock()
            .unwrap()
            .push(Arc::clone(envelope.get_message()));
        callback(call.fetch_add(1, Ordering::SeqCst) + 1, envelope, stack)
    })
}

fn next(envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
    stack.next().handle(envelope, stack)
}

fn bus(middleware: Vec<Middleware>) -> Arc<MessageBus> {
    Arc::new(MessageBus::new(middleware))
}

#[test]
fn testEventsInNewTransactionAreHandledAfterMainMessage() {
    let message = dummy_message("Hello");
    let first_event = event("First event");
    let second_event = event("Second event");
    let third_event = event("Third event");

    let middleware: Middleware = Arc::new(DispatchAfterCurrentBusMiddleware::new());
    let seen = Seen::default();
    let handling = handling_middleware(&seen, |_, envelope, stack| next(envelope, stack));
    let event_bus = bus(vec![Arc::clone(&middleware), handling.clone()]);
    let message_bus = bus(vec![
        middleware,
        Arc::new(DispatchingMiddleware {
            bus: event_bus,
            messages: vec![
                after_current_bus(&first_event),
                after_current_bus(&second_event),
                Arc::clone(&third_event), // Not in a new transaction
            ],
        }),
        handling.clone(),
    ]);

    message_bus.dispatch(Arc::clone(&message), vec![]).unwrap();

    assert_eq!(4, handling.calls());
    // Third event is dispatch within main dispatch, but before its handling;
    // then the main message; then the events in new transaction, in dispatched order.
    assert!(same_series(
        &[&third_event, &message, &first_event, &second_event],
        &seen
    ));
}

#[test]
fn testThrowingEventsHandlingWontStopExecution() {
    let message = dummy_message("Hello");
    let first_event = event("First event");
    let second_event = event("Second event");

    let middleware: Middleware = Arc::new(DispatchAfterCurrentBusMiddleware::new());
    let seen = Seen::default();
    let handling = handling_middleware(&seen, |call, envelope, stack| {
        if call == 2 {
            return Err(thrown(
                "RuntimeException",
                "Some exception while handling first event",
            ));
        }
        next(envelope, stack)
    });
    let event_bus = bus(vec![Arc::clone(&middleware), handling.clone()]);
    let message_bus = bus(vec![
        middleware,
        Arc::new(DispatchingMiddleware {
            bus: event_bus,
            messages: vec![
                after_current_bus(&first_event),
                after_current_bus(&second_event),
            ],
        }),
        handling.clone(),
    ]);

    let error = message_bus
        .dispatch(Arc::clone(&message), vec![])
        .unwrap_err();
    assert!(error.is_a(DelayedMessageHandlingException::CLASS));
    assert!(
        error
            .message()
            .to_string_lossy()
            .contains("RuntimeException: Some exception while handling first event")
    );
    assert_eq!(3, handling.calls());
    assert!(same_series(&[&message, &first_event, &second_event], &seen));
}

#[test]
#[expect(clippy::similar_names, reason = "upstream's variable names")]
fn testLongChainWithExceptions() {
    let command = dummy_message("Level 0");
    let event_l1a = event("Event level 1A");
    let event_l1b = event("Event level 1B"); // will dispatch 2 more events
    let event_l1c = event("Event level 1C");
    let event_l2a = event("Event level 2A"); // Will dispatch 1 event and throw exception
    let event_l2b = event("Event level 2B"); // Will dispatch 1 event
    let event_l3a = event("Event level 3A"); // This should never get handled.
    let event_l3b = event("Event level 3B");

    let middleware: Middleware = Arc::new(DispatchAfterCurrentBusMiddleware::new());
    let seen = Seen::default();
    // The handling middleware dispatches on the event bus, which holds it:
    // it reaches the bus through this slot.
    let event_bus_slot: Arc<Mutex<Option<Arc<MessageBus>>>> = Arc::default();
    let handling = {
        let slot = Arc::clone(&event_bus_slot);
        let (l2a, l2b, l3a, l3b) = (
            event_l2a.clone(),
            event_l2b.clone(),
            event_l3a.clone(),
            event_l3b.clone(),
        );
        handling_middleware(&seen, move |call, envelope, stack| {
            let event_bus = slot.lock().unwrap().clone().unwrap();
            match call {
                1 | 2 | 4 | 7 => next(envelope, stack),
                3 => {
                    event_bus.dispatch(after_current_bus(&l2a), vec![])?;
                    event_bus.dispatch(after_current_bus(&l2b), vec![])?;
                    next(envelope, stack)
                }
                5 => {
                    event_bus.dispatch(after_current_bus(&l3a), vec![])?;
                    Err(thrown(
                        "RuntimeException",
                        "Some exception while handling Event level 2a",
                    ))
                }
                6 => {
                    event_bus.dispatch(after_current_bus(&l3b), vec![])?;
                    next(envelope, stack)
                }
                _ => panic!("Unexpected call to handle"),
            }
        })
    };
    let event_bus = bus(vec![Arc::clone(&middleware), handling.clone()]);
    *event_bus_slot.lock().unwrap() = Some(Arc::clone(&event_bus));
    // The command bus will dispatch 3 events.
    let command_bus = bus(vec![
        middleware,
        Arc::new(DispatchingMiddleware {
            bus: event_bus,
            messages: vec![
                after_current_bus(&event_l1a),
                after_current_bus(&event_l1b),
                after_current_bus(&event_l1c),
            ],
        }),
        handling.clone(),
    ]);

    let error = command_bus
        .dispatch(Arc::clone(&command), vec![])
        .unwrap_err();
    *event_bus_slot.lock().unwrap() = None;
    assert!(error.is_a(DelayedMessageHandlingException::CLASS));
    assert!(
        error
            .message()
            .to_string_lossy()
            .contains("RuntimeException: Some exception while handling Event level 2a")
    );
    assert_eq!(7, handling.calls());
    // $eventL3a is never handled: $eventL2a threw an exception.
    assert!(same_series(
        &[
            &command, &event_l1a, &event_l1b, &event_l1c, &event_l2a, &event_l2b, &event_l3b
        ],
        &seen
    ));
}

#[test]
fn testHandleDelayedEventFromQueue() {
    let message = dummy_message("Hello");
    let event = event("Event on queue");

    let middleware: Middleware = Arc::new(DispatchAfterCurrentBusMiddleware::new());
    let command_seen = Seen::default();
    let command_handling =
        handling_middleware(&command_seen, |_, envelope, stack| next(envelope, stack));
    let event_seen = Seen::default();
    let event_handling =
        handling_middleware(&event_seen, |_, envelope, stack| next(envelope, stack));

    // This bus simulates the bus that are used when messages come back form the queue
    let message_bus_after_queue = bus(vec![
        // Create a new middleware
        Arc::new(DispatchAfterCurrentBusMiddleware::new()),
        event_handling.clone(),
    ]);
    let fake_put_message_on_queue = CallbackMiddleware::new(move |envelope, _| {
        // Fake putting the message on the queue
        // Fake reading the queue
        // Now, we add the message back to a new bus.
        message_bus_after_queue.dispatch(envelope.clone().into_object(), vec![])?;
        Ok(envelope)
    });
    let event_bus = bus(vec![
        Arc::clone(&middleware),
        fake_put_message_on_queue.clone(),
    ]);
    let message_bus = bus(vec![
        middleware,
        Arc::new(DispatchingMiddleware {
            bus: event_bus,
            messages: vec![after_current_bus(&event)],
        }),
        command_handling.clone(),
    ]);

    message_bus.dispatch(Arc::clone(&message), vec![]).unwrap();

    assert_eq!(1, fake_put_message_on_queue.calls());
    assert_eq!(1, command_handling.calls());
    assert!(same_series(&[&message], &command_seen));
    assert_eq!(1, event_handling.calls());
    assert!(same_series(&[&event], &event_seen));
}

#[test]
fn testDispatchOutOfAnotherHandlerDispatchesAndRemoveStamp() {
    let event = event("First event");
    let middleware: Middleware = Arc::new(DispatchAfterCurrentBusMiddleware::new());
    let seen = Seen::default();
    let handling = handling_middleware(&seen, |_, envelope, stack| next(envelope, stack));
    let event_bus = bus(vec![middleware, handling.clone()]);

    let envelope = event_bus
        .dispatch(
            Arc::clone(&event),
            vec![stamp(DispatchAfterCurrentBusStamp::new())],
        )
        .unwrap();
    assert_eq!(1, handling.calls());
    assert!(same_series(&[&event], &seen));
    assert!(envelope.last(DispatchAfterCurrentBusStamp::CLASS).is_none());
}

#[test]
fn testMessagesQueuedByAFailedNestedDispatchAreDropped() {
    let message = dummy_message("Hello");
    let nested_message = dummy_message("Nested");
    let event = event("Event queued by the failed nested dispatch");

    let middleware: Middleware = Arc::new(DispatchAfterCurrentBusMiddleware::new());
    let seen = Seen::default();
    let nested = Arc::clone(&nested_message);
    let handling = handling_middleware(&seen, move |_, envelope, stack| {
        if Arc::ptr_eq(envelope.get_message(), &nested) {
            return Err(thrown(
                "RuntimeException",
                "Some exception while handling the nested message",
            ));
        }
        next(envelope, stack)
    });
    let event_bus = bus(vec![Arc::clone(&middleware), handling.clone()]);
    let nested_bus = bus(vec![
        Arc::clone(&middleware),
        Arc::new(DispatchingMiddleware {
            bus: event_bus,
            messages: vec![after_current_bus(&event)],
        }),
        handling.clone(),
    ]);
    let message_bus = bus(vec![
        middleware,
        Arc::new(FailingDispatchingMiddleware {
            bus: nested_bus,
            message: Arc::clone(&nested_message),
        }),
        handling.clone(),
    ]);

    // the nested message fails after queueing the event, then the main message is
    // handled: the event queued by the failed dispatch must not be handled
    message_bus.dispatch(Arc::clone(&message), vec![]).unwrap();
    assert_eq!(2, handling.calls());
    assert!(same_series(&[&nested_message, &message], &seen));
}

#[test]
fn testErrorWhileHandlingAQueuedMessageDoesNotBreakNextDispatches() {
    let message = dummy_message("Hello");
    let event = event("Event");

    let middleware: Middleware = Arc::new(DispatchAfterCurrentBusMiddleware::new());
    let seen = Seen::default();
    let handling = handling_middleware(&seen, |call, envelope, stack| {
        if call == 2 {
            return Err(thrown("TypeError", "Some error while handling the event"));
        }
        next(envelope, stack)
    });
    let event_bus = bus(vec![Arc::clone(&middleware), handling.clone()]);
    let message_bus = bus(vec![
        middleware,
        Arc::new(DispatchingMiddleware {
            bus: event_bus,
            messages: vec![after_current_bus(&event)],
        }),
        handling.clone(),
    ]);

    let error = message_bus
        .dispatch(Arc::clone(&message), vec![])
        .unwrap_err();
    let delayed = downcast::<DelayedMessageHandlingException>(&error)
        .expect("DelayedMessageHandlingException");
    assert!(
        delayed.get_wrapped_exceptions(None, false)[0]
            .1
            .is_a("TypeError")
    );

    message_bus.dispatch(Arc::clone(&message), vec![]).unwrap();
    assert_eq!(4, handling.calls());
    assert!(same_series(&[&message, &event, &message, &event], &seen));
}
