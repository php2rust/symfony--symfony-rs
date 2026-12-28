//! Upstream: symfony/messenger Tests/Middleware/ActivationMiddlewareTest.php Tests/Middleware/AddBusNameStampMiddlewareTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::middleware::{
    Activated, ActivationMiddleware, AddBusNameStampMiddleware, MiddlewareInterface,
};
use php2rs_rustfony_messenger::stamp::BusNameStamp;

use crate::support::{CallbackMiddleware, dummy_message, envelopes_equal, get_stack_mock};

#[test]
fn testExecuteMiddlewareOnActivated() {
    let envelope = Envelope::new(dummy_message("Hello"), vec![]);
    let (stack, _) = get_stack_mock(false);
    let expected = envelope.clone();
    let middleware = CallbackMiddleware::new(move |envelope, _| {
        assert!(envelopes_equal(&expected, &envelope));
        Ok(envelope)
    });

    let decorator = ActivationMiddleware::new(middleware.clone(), Activated::Bool(true));
    decorator.handle(envelope, &*stack).unwrap();
    assert_eq!(1, middleware.calls());
}

#[test]
fn testExecuteMiddlewareOnActivatedWithCallable() {
    let envelope = Envelope::new(dummy_message("Hello"), vec![]);
    let activated_calls = Arc::new(AtomicUsize::new(0));
    let expected = envelope.clone();
    let calls = Arc::clone(&activated_calls);
    let activated = Activated::Callable(Box::new(move |envelope: &Envelope| {
        assert!(envelopes_equal(&expected, envelope));
        calls.fetch_add(1, Ordering::SeqCst);
        true
    }));
    let (stack, _) = get_stack_mock(false);
    let middleware = CallbackMiddleware::new(|envelope, _| Ok(envelope));

    let decorator = ActivationMiddleware::new(middleware.clone(), activated);
    decorator.handle(envelope, &*stack).unwrap();
    assert_eq!(1, activated_calls.load(Ordering::SeqCst));
    assert_eq!(1, middleware.calls());
}

#[test]
fn testExecuteMiddlewareOnDeactivated() {
    let envelope = Envelope::new(dummy_message("Hello"), vec![]);
    let middleware = CallbackMiddleware::new(|envelope, _| Ok(envelope));

    let decorator = ActivationMiddleware::new(middleware.clone(), Activated::Bool(false));
    let (stack, next) = get_stack_mock(true);
    decorator.handle(envelope, &*stack).unwrap();
    assert_eq!(0, middleware.calls());
    assert_eq!(1, next.unwrap().calls.load(Ordering::SeqCst));
}

#[test]
fn testItSendsTheMessageToAssignedSender() {
    let middleware = AddBusNameStampMiddleware::new("the_bus_name");
    let envelope = Envelope::new(dummy_message("the message"), vec![]);

    let (stack, _) = get_stack_mock(true);
    let final_envelope = middleware.handle(envelope, &*stack).unwrap();
    let bus_name_stamp = final_envelope
        .last_of::<BusNameStamp>(BusNameStamp::CLASS)
        .unwrap();
    assert_eq!("the_bus_name", bus_name_stamp.get_bus_name());

    // the stamp should not be added over and over again
    let (stack, _) = get_stack_mock(true);
    let final_envelope = middleware.handle(final_envelope, &*stack).unwrap();
    assert_eq!(1, final_envelope.all_of(BusNameStamp::CLASS).len());
}
