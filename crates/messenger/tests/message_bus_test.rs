//! Upstream: symfony/messenger Tests/MessageBusTest.php Tests/Middleware/StackMiddlewareTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_messenger::exception::{
    HandlerFailedException, MessengerException, Throwable, thrown,
};
use php2rs_rustfony_messenger::failure::FailedMessageRepository;
use php2rs_rustfony_messenger::handler::{HandlerDescriptor, HandlersLocator};
use php2rs_rustfony_messenger::middleware::{
    HandleMessageMiddleware, Middleware, MiddlewareInterface, StackInterface,
};
use php2rs_rustfony_messenger::stamp::{BusNameStamp, DelayStamp, ReceivedStamp, stamp};
use php2rs_rustfony_messenger::{Envelope, MessageBus, MessageBusInterface};
use rstest::rstest;

use crate::support::{
    CallbackMiddleware, DUMMY_MESSAGE, DUMMY_MESSAGE_INTERFACE, Plain, an_envelope_stamp,
    child_dummy_message, dummy_message, envelopes_equal, std_class,
};

fn next(
    envelope: Envelope,
    stack: &dyn StackInterface,
) -> php2rs_rustfony_messenger::exception::Result<Envelope> {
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
    ) -> php2rs_rustfony_messenger::exception::Result<Envelope> {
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

/// `new MessageBus([], $messageTypes)`.
fn bus_of_types(message_types: &[&str]) -> MessageBus {
    MessageBus::default().with_message_types(message_types.iter().map(|&t| t.to_owned()).collect())
}

const DUMMY_COMMAND: &str = "Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyCommand";

#[test]
fn testItDispatchesTheMessagesOfItsTypes() {
    let bus = bus_of_types(&[DUMMY_MESSAGE_INTERFACE]);
    let message = child_dummy_message("Hello");

    let envelope = bus.dispatch(Arc::clone(&message), vec![]).unwrap();

    assert!(Arc::ptr_eq(&message, envelope.get_message()));
}

#[test]
fn testItRejectsTheMessagesOfOtherTypes() {
    let error = bus_of_types(&[DUMMY_MESSAGE_INTERFACE, DUMMY_COMMAND])
        .dispatch(std_class(), vec![])
        .unwrap_err();

    assert_eq!(
        "Symfony\\Component\\Messenger\\Exception\\InvalidArgumentException",
        error.class()
    );
    assert_eq!(
        format!(
            "This bus only dispatches messages of type \"{DUMMY_MESSAGE_INTERFACE}\" or \"{DUMMY_COMMAND}\", \"stdClass\" given."
        ),
        error.message().to_string_lossy()
    );
}

/// The bus of `DummyMessageInterface` dispatches `envelope`.
fn assert_dispatched(envelope: &Envelope) {
    let dispatched = bus_of_types(&[DUMMY_MESSAGE_INTERFACE])
        .dispatch(envelope.clone().into_object(), vec![])
        .unwrap();

    assert!(Arc::ptr_eq(
        envelope.get_message(),
        dispatched.get_message()
    ));
}

#[test]
fn testItDispatchesReceivedMessagesOfAnyType() {
    let received = stamp(ReceivedStamp::new("transport"));
    assert_dispatched(&Envelope::new(std_class(), vec![received]));
}

#[test]
fn testItDispatchesRedispatchedDecodingFailuresOfAnyType() {
    let encoded = php_array!["body" => "body", "headers" => php_array![]];
    let failure = MessengerException::wrap_decoding_failure(encoded, "Could not decode.");
    assert_dispatched(&FailedMessageRepository::prepare_for_redispatch(&failure));
}

/// The bus of one message class, whose handlers are `handlers`.
fn handling_bus(class: &str, handlers: Vec<HandlerDescriptor>) -> MessageBus {
    let locator = HandlersLocator::new(vec![(class.to_owned(), handlers)]);
    MessageBus::new(vec![Arc::new(HandleMessageMiddleware::new(
        Arc::new(locator),
        false,
        None,
    ))])
}

/// `static fn () => throw $exception`.
fn throwing_handler(exception: &Throwable, options: PhpArray) -> HandlerDescriptor {
    let exception = Arc::clone(exception);
    HandlerDescriptor::closure(move |_| Err(Arc::clone(&exception)), options)
}

fn not_found() -> Throwable {
    thrown("DomainException", "Not found.")
}

#[test]
fn testItThrowsTheExceptionOfTheFailingHandler() {
    let exception = not_found();
    let bus = handling_bus(
        DUMMY_MESSAGE,
        vec![throwing_handler(&exception, PhpArray::new())],
    )
    .with_unwrap_exceptions(true);

    let error = bus
        .dispatch(dummy_message("Hello"), vec![])
        .expect_err("The exception of the handler is thrown.");

    assert!(Arc::ptr_eq(&exception, &error));
}

#[test]
fn testANestedDispatchThrowsTheExceptionOfTheInnerHandler() {
    let exception = not_found();
    let inner_bus = handling_bus(
        DUMMY_COMMAND,
        vec![throwing_handler(&exception, PhpArray::new())],
    )
    .with_unwrap_exceptions(true);
    let handler = HandlerDescriptor::closure(
        move |_| {
            inner_bus
                .dispatch(Arc::new(Plain(DUMMY_COMMAND)), vec![])
                .map(|_| Value::Null)
        },
        PhpArray::new(),
    );
    let bus = handling_bus(DUMMY_MESSAGE, vec![handler]).with_unwrap_exceptions(true);

    let error = bus
        .dispatch(dummy_message("Hello"), vec![])
        .expect_err("The exception of the inner handler is thrown.");

    assert!(Arc::ptr_eq(&exception, &error));
}

#[rstest]
#[case::unwrapping_disabled(false, &["first"], false)]
#[case::several_failing_handlers(true, &["first", "second"], false)]
#[case::received_message(true, &["first"], true)]
fn testHandlerFailedExceptionIsKept(
    #[case] unwrap_exceptions: bool,
    #[case] handler_names: &[&str],
    #[case] received: bool,
) {
    let handlers = handler_names
        .iter()
        .map(|&name| throwing_handler(&not_found(), php_array!["alias" => name]))
        .collect();
    let stamps = if received {
        vec![stamp(ReceivedStamp::new("transport"))]
    } else {
        vec![]
    };

    let error = handling_bus(DUMMY_MESSAGE, handlers)
        .with_unwrap_exceptions(unwrap_exceptions)
        .dispatch(dummy_message("Hello"), stamps)
        .unwrap_err();

    assert_eq!(HandlerFailedException::CLASS, error.class());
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
