//! Upstream: symfony/messenger Tests/MessageBusTest.php Tests/Middleware/StackMiddlewareTest.php

use std::sync::Arc;

use symfony_messenger::middleware::{Middleware, MiddlewareInterface, StackInterface};
use symfony_messenger::stamp::{BusNameStamp, DelayStamp, ReceivedStamp, stamp};
use symfony_messenger::{Envelope, MessageBus, MessageBusInterface};

use crate::support::{
    CallbackMiddleware, an_envelope_stamp, dummy_message, envelopes_equal, std_class,
};

fn next(
    envelope: Envelope,
    stack: &dyn StackInterface,
) -> symfony_messenger::exception::Result<Envelope> {
    stack.next().handle(envelope, stack)
}

#[test]
fn testItHasTheRightInterface() {
    // MessageBus implements MessageBusInterface by its type.
    let bus: &dyn MessageBusInterface = &MessageBus::default();
    let _ = bus;
}

#[test]
fn testItCallsMiddleware() {
    let message = dummy_message("Hello");
    let envelope = Envelope::new(Arc::clone(&message), vec![]);

    let expected = envelope.clone();
    let first_middleware = CallbackMiddleware::new(move |envelope, stack| {
        assert!(envelopes_equal(&expected, &envelope));
        next(envelope, stack)
    });
    let expected = envelope.clone();
    let returned = envelope;
    let second_middleware = CallbackMiddleware::new(move |envelope, _| {
        assert!(envelopes_equal(&expected, &envelope));
        Ok(returned.clone())
    });

    let bus = MessageBus::new(vec![first_middleware.clone(), second_middleware.clone()]);
    bus.dispatch(message, vec![]).unwrap();
    assert_eq!(1, first_middleware.calls());
    assert_eq!(1, second_middleware.calls());
}

#[test]
fn testThatAMiddlewareCanAddSomeStampsToTheEnvelope() {
    let message = dummy_message("Hello");
    let envelope = Envelope::new(message, vec![stamp(ReceivedStamp::new("transport"))]);
    let envelope_with_another_stamp = envelope.with([an_envelope_stamp()]);

    let expected = envelope.clone();
    let first_middleware = CallbackMiddleware::new(move |envelope, stack| {
        assert!(envelopes_equal(&expected, &envelope));
        next(envelope.with([an_envelope_stamp()]), stack)
    });
    let expected = envelope_with_another_stamp.clone();
    let second_middleware = CallbackMiddleware::new(move |envelope, stack| {
        assert!(envelopes_equal(&expected, &envelope));
        next(envelope, stack)
    });
    let expected = envelope_with_another_stamp;
    let third_middleware = CallbackMiddleware::new(move |envelope, _| {
        assert!(envelopes_equal(&expected, &envelope));
        Ok(expected.clone())
    });

    let bus = MessageBus::new(vec![
        first_middleware.clone(),
        second_middleware.clone(),
        third_middleware.clone(),
    ]);
    bus.dispatch(envelope.into_object(), vec![]).unwrap();
    assert_eq!(1, first_middleware.calls());
    assert_eq!(1, second_middleware.calls());
    assert_eq!(1, third_middleware.calls());
}

#[test]
fn testThatAMiddlewareCanUpdateTheMessageWhileKeepingTheEnvelopeStamps() {
    let message = dummy_message("Hello");
    let stamps = vec![stamp(ReceivedStamp::new("transport"))];
    let envelope = Envelope::new(message, stamps.clone());

    let changed_message = dummy_message("Changed");
    let expected_envelope = Envelope::new(changed_message, stamps);

    let (expected, next_envelope) = (envelope.clone(), expected_envelope.clone());
    let first_middleware = CallbackMiddleware::new(move |envelope, stack| {
        assert!(envelopes_equal(&expected, &envelope));
        next(next_envelope.clone(), stack)
    });
    let (expected, returned) = (expected_envelope, envelope.clone());
    let second_middleware = CallbackMiddleware::new(move |envelope, _| {
        assert!(envelopes_equal(&expected, &envelope));
        Ok(returned.clone())
    });

    let bus = MessageBus::new(vec![first_middleware.clone(), second_middleware.clone()]);
    bus.dispatch(envelope.into_object(), vec![]).unwrap();
    assert_eq!(1, first_middleware.calls());
    assert_eq!(1, second_middleware.calls());
}

#[test]
fn testItAddsTheStamps() {
    let final_envelope = MessageBus::default()
        .dispatch(
            std_class(),
            vec![stamp(DelayStamp::new(5)), stamp(BusNameStamp::new("bar"))],
        )
        .unwrap();
    assert_eq!(2, final_envelope.all().len());
}

#[test]
fn testItAddsTheStampsToEnvelope() {
    let final_envelope = MessageBus::default()
        .dispatch(
            Envelope::new(std_class(), vec![]).into_object(),
            vec![stamp(DelayStamp::new(5)), stamp(BusNameStamp::new("bar"))],
        )
        .unwrap();
    assert_eq!(2, final_envelope.all().len());
}

/// `SimpleMiddleware`.
struct SimpleMiddleware;

impl MiddlewareInterface for SimpleMiddleware {
    fn handle(
        &self,
        envelope: Envelope,
        _stack: &dyn StackInterface,
    ) -> symfony_messenger::exception::Result<Envelope> {
        Ok(envelope)
    }
}

#[test]
fn testConstructDataStructure() {
    let simple =
        || -> Vec<Middleware> { vec![Arc::new(SimpleMiddleware), Arc::new(SimpleMiddleware)] };
    // 'iterator' (an \ArrayObject) and 'array' are both a list here;
    // 'generator' is a lazy iterator.
    for bus in [
        MessageBus::new(simple()),
        MessageBus::new(simple()),
        MessageBus::lazy(simple().into_iter()),
    ] {
        let envelope = Envelope::new(dummy_message("Hello"), vec![]);
        let new_envelope = bus
            .dispatch(envelope.clone().into_object(), vec![])
            .unwrap();
        assert!(Arc::ptr_eq(
            envelope.get_message(),
            new_envelope.get_message()
        ));

        // Test rewindable capacity
        let envelope = Envelope::new(dummy_message("Hello"), vec![]);
        let new_envelope = bus
            .dispatch(envelope.clone().into_object(), vec![])
            .unwrap();
        assert!(Arc::ptr_eq(
            envelope.get_message(),
            new_envelope.get_message()
        ));
    }
}

// StackMiddlewareTest

#[test]
fn testClone() {
    let middleware1 = CallbackMiddleware::new(|envelope, stack| {
        let fork = stack.fork();
        stack.next().handle(envelope.clone(), stack)?;
        fork.next().handle(envelope.clone(), &*fork)?;
        Ok(envelope)
    });
    let middleware2 = CallbackMiddleware::new(|envelope, _| Ok(envelope));

    let bus = MessageBus::new(vec![middleware1.clone(), middleware2.clone()]);
    bus.dispatch(std_class(), vec![]).unwrap();
    assert_eq!(1, middleware1.calls());
    assert_eq!(2, middleware2.calls());
}
