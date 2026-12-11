//! Upstream: symfony/messenger Tests/Middleware/HandleMessageMiddlewareTest.php Test/Middleware/MiddlewareTestCase.php

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use php_value::{Object, PhpArray, Value};
use symfony_messenger::exception::{
    ExceptionClass, HandlerFailedException, Throwable, WrappedExceptions, downcast, thrown,
};
use symfony_messenger::handler::{
    BatchHandler, BatchHandlerInterface, HandlerDescriptor, HandlersLocator, Job,
};
use symfony_messenger::middleware::{
    DispatchAfterCurrentBusMiddleware, HandleMessageMiddleware, MiddlewareInterface,
    StackMiddleware,
};
use symfony_messenger::stamp::{
    AckStamp, DispatchAfterCurrentBusStamp, HandledStamp, HandlerArgumentsStamp, NoAutoAckStamp,
    stamp, stamp_as,
};
use symfony_messenger::{Envelope, MessageBus, MessageBusInterface};

use crate::support::{
    DUMMY_MESSAGE, RecordingHandler, SECOND_MESSAGE, dummy_message, get_stack_mock, same_object,
    second_message,
};

const TEST_CALLABLE: &str = "Symfony\\Component\\Messenger\\Tests\\Middleware\\HandleMessageMiddlewareTestCallable::__invoke";
const BATCH_ANONYMOUS: &str =
    "Symfony\\Component\\Messenger\\Handler\\BatchHandlerInterface@anonymous";

fn locator(handlers: Vec<(&str, Vec<HandlerDescriptor>)>) -> Arc<HandlersLocator> {
    Arc::new(HandlersLocator::new(
        handlers
            .into_iter()
            .map(|(class, list)| (class.to_owned(), list))
            .collect(),
    ))
}

fn alias(alias: &str) -> PhpArray {
    let mut options = PhpArray::new();
    options.insert("alias", Value::from(alias));
    options
}

fn closure(result: &'static str, alias_name: &str) -> HandlerDescriptor {
    HandlerDescriptor::closure(move |_| Ok(Value::from(result)), alias(alias_name))
}

fn handled_names(envelope: &Envelope) -> Vec<String> {
    envelope
        .all_of(HandledStamp::CLASS)
        .iter()
        .filter_map(stamp_as::<HandledStamp>)
        .map(|stamp| stamp.get_handler_name().to_owned())
        .collect()
}

#[test]
fn testItCallsTheHandlerAndNextMiddleware() {
    let message = dummy_message("Hey");
    let envelope = Envelope::new(Arc::clone(&message), vec![]);
    let handler = Arc::new(RecordingHandler::default());
    let middleware = HandleMessageMiddleware::new(
        locator(vec![(
            DUMMY_MESSAGE,
            vec![HandlerDescriptor::new(
                TEST_CALLABLE,
                handler.handler_fn(Value::Null),
                PhpArray::new(),
            )],
        )]),
        false,
        None,
    );

    let (stack, next) = get_stack_mock(true);
    middleware.handle(envelope, &*stack).unwrap();

    let calls = handler.calls();
    assert_eq!(1, calls.len());
    assert!(same_object(&calls[0][0], &message));
    assert_eq!(1, next.unwrap().calls.load(Ordering::SeqCst));
}

#[test]
fn testItKeysTheHandlerFailedNestedExceptionsByHandlerDescription() {
    let message = dummy_message("Hey");
    let envelope = Envelope::new(message, vec![]);
    let handler = HandlerDescriptor::new(
        "class@anonymous::__invoke",
        Arc::new(|_: &[Value]| Err(thrown("Exception", "failed"))),
        PhpArray::new(),
    );
    let key = handler.get_name();
    let middleware =
        HandleMessageMiddleware::new(locator(vec![(DUMMY_MESSAGE, vec![handler])]), false, None);

    let (stack, _) = get_stack_mock(false);
    let error = middleware.handle(envelope, &*stack).unwrap_err();
    let e = downcast::<HandlerFailedException>(&error).expect("Exception not thrown.");
    let wrapped = e.get_wrapped_exceptions(None, false);
    assert_eq!(1, wrapped.len());
    let (wrapped_key, exception) = &wrapped[0];
    assert_eq!(key.as_bytes(), &*wrapped_key.bytes());
    assert_eq!(exception.message(), "failed");
}

#[test]
fn testItAddsHandledStamps() {
    let first = |options: PhpArray| {
        HandlerDescriptor::new(
            "class@anonymous/first::__invoke",
            Arc::new(|_: &[Value]| Ok(Value::from("first result"))),
            options,
        )
    };
    let second = |options: PhpArray| {
        HandlerDescriptor::new(
            "class@anonymous/second::__invoke",
            Arc::new(|_: &[Value]| Ok(Value::Null)),
            options,
        )
    };
    let failing = |options: PhpArray| {
        HandlerDescriptor::new(
            "class@anonymous/failing::__invoke",
            Arc::new(|_: &[Value]| Err(thrown("Exception", "handler failed."))),
            options,
        )
    };
    let cases: Vec<(&str, Vec<HandlerDescriptor>, Vec<HandledStamp>, bool)> = vec![
        (
            "A stamp is added",
            vec![first(PhpArray::new())],
            vec![HandledStamp::new(
                Value::from("first result"),
                "class@anonymous/first::__invoke",
            )],
            true,
        ),
        (
            "A stamp is added per handler",
            vec![first(alias("first")), second(alias("second"))],
            vec![
                HandledStamp::new(
                    Value::from("first result"),
                    "class@anonymous/first::__invoke@first",
                ),
                HandledStamp::new(Value::Null, "class@anonymous/second::__invoke@second"),
            ],
            true,
        ),
        (
            "It tries all handlers",
            vec![
                first(alias("first")),
                failing(alias("failing")),
                second(alias("second")),
            ],
            vec![
                HandledStamp::new(
                    Value::from("first result"),
                    "class@anonymous/first::__invoke@first",
                ),
                HandledStamp::new(Value::Null, "class@anonymous/second::__invoke@second"),
            ],
            false,
        ),
        (
            "It ignores duplicated handler",
            vec![first(PhpArray::new()), first(PhpArray::new())],
            vec![HandledStamp::new(
                Value::from("first result"),
                "class@anonymous/first::__invoke",
            )],
            true,
        ),
    ];
    for (name, handlers, expected_stamps, next_is_called) in cases {
        let envelope = Envelope::new(dummy_message("Hey"), vec![]);
        let middleware =
            HandleMessageMiddleware::new(locator(vec![(DUMMY_MESSAGE, handlers)]), false, None);
        let (stack, _) = get_stack_mock(next_is_called);
        let envelope = match middleware.handle(envelope, &*stack) {
            Ok(envelope) => envelope,
            Err(e) => downcast::<HandlerFailedException>(&e)
                .expect(name)
                .get_envelope()
                .clone(),
        };
        let stamps: Vec<HandledStamp> = envelope
            .all_of(HandledStamp::CLASS)
            .iter()
            .filter_map(stamp_as::<HandledStamp>)
            .cloned()
            .collect();
        assert_eq!(expected_stamps, stamps, "{name}");
    }
}

#[test]
fn testThrowsNoHandlerException() {
    let middleware = HandleMessageMiddleware::new(locator(vec![]), false, None);
    let error = middleware
        .handle(
            Envelope::new(dummy_message("Hey"), vec![]),
            &StackMiddleware::default(),
        )
        .unwrap_err();
    assert!(error.is_a(&ExceptionClass::NoHandlerForMessage.class()));
    assert!(error.message().to_string_lossy().contains(
        "No handler for message \"Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyMessage\""
    ));
}

#[test]
fn testMessageAlreadyHandled() {
    let middleware = HandleMessageMiddleware::new(
        locator(vec![(
            DUMMY_MESSAGE,
            vec![HandlerDescriptor::new(
                TEST_CALLABLE,
                Arc::new(|_: &[Value]| Ok(Value::Null)),
                PhpArray::new(),
            )],
        )]),
        false,
        None,
    );
    let envelope = Envelope::new(dummy_message("Hey"), vec![]);
    let (stack, _) = get_stack_mock(true);
    let envelope = middleware.handle(envelope, &*stack).unwrap();
    let handled_stamp = envelope.all_of(HandledStamp::CLASS).to_vec();
    let (stack, _) = get_stack_mock(true);
    let envelope = middleware.handle(envelope, &*stack).unwrap();

    let again = envelope.all_of(HandledStamp::CLASS);
    assert_eq!(handled_stamp.len(), again.len());
    assert!(
        handled_stamp
            .iter()
            .zip(again)
            .all(|(a, b)| Arc::ptr_eq(a, b))
    );
}

#[test]
fn testAllowNoHandlers() {
    let middleware = HandleMessageMiddleware::new(locator(vec![]), true, None);
    assert!(
        middleware
            .handle(
                Envelope::new(dummy_message("Hey"), vec![]),
                &StackMiddleware::default()
            )
            .is_ok()
    );
}

/// A batch handler whose `process()` records the messages, then acks each
/// with the message.
fn recording_batch_handler(processed: &Arc<Mutex<Vec<Object>>>) -> BatchHandler {
    let processed = Arc::clone(processed);
    BatchHandler::new(
        BATCH_ANONYMOUS,
        Box::new(move |jobs: &[Job]| {
            *processed.lock().unwrap() = jobs
                .iter()
                .map(|(message, _)| Arc::clone(message))
                .collect();
            for (job, ack) in jobs {
                ack.ack(Value::Object(Arc::clone(job)))?;
            }
            Ok(())
        }),
    )
}

fn same_objects(expected: &[&Object], actual: &[Object]) -> bool {
    expected.len() == actual.len() && expected.iter().zip(actual).all(|(a, b)| Arc::ptr_eq(a, b))
}

#[test]
fn testBatchHandler() {
    let processed: Arc<Mutex<Vec<Object>>> = Arc::default();
    let handler = Arc::new(recording_batch_handler(&processed).with_batch_size(2));
    let middleware = HandleMessageMiddleware::new(
        locator(vec![(
            DUMMY_MESSAGE,
            vec![handler.descriptor(PhpArray::new())],
        )]),
        false,
        None,
    );

    let acked_messages: Arc<Mutex<Vec<Value>>> = Arc::default();
    let acked = Arc::clone(&acked_messages);
    let ack = AckStamp::new(move |envelope: Envelope, e: Option<Throwable>| {
        if let Some(e) = e {
            return Err(e);
        }
        let last = envelope
            .last_of::<HandledStamp>(HandledStamp::CLASS)
            .unwrap();
        acked.lock().unwrap().push(last.get_result().clone());
        Ok(())
    });

    let expected_messages = [dummy_message("Hey"), dummy_message("Bob")];
    let mut envelopes = Vec::new();
    for message in &expected_messages {
        envelopes.push(
            middleware
                .handle(
                    Envelope::new(Arc::clone(message), vec![stamp(ack.clone())]),
                    &StackMiddleware::default(),
                )
                .unwrap(),
        );
    }

    assert!(same_objects(
        &[&expected_messages[0], &expected_messages[1]],
        &processed.lock().unwrap()
    ));
    let acked = acked_messages.lock().unwrap();
    assert_eq!(2, acked.len());
    assert!(same_object(&acked[0], &expected_messages[0]));
    assert!(same_object(&acked[1], &expected_messages[1]));
    assert!(envelopes[0].last(NoAutoAckStamp::CLASS).is_some());
    assert!(envelopes[1].last(NoAutoAckStamp::CLASS).is_none());
}

/// `createBatchHandlerNackingTheFirstBatch($batchSize)`.
fn create_batch_handler_nacking_the_first_batch(batch_size: usize) -> Arc<BatchHandler> {
    let failed = AtomicBool::new(false);
    Arc::new(
        BatchHandler::new(
            BATCH_ANONYMOUS,
            Box::new(move |jobs: &[Job]| {
                for (_, ack) in jobs {
                    if failed.load(Ordering::SeqCst) {
                        ack.ack(Value::Null)?;
                    } else {
                        ack.nack(thrown("RuntimeException", "Batch failed."))?;
                    }
                }
                failed.store(true, Ordering::SeqCst);
                Ok(())
            }),
        )
        .with_batch_size(batch_size),
    )
}

/// One call of the `AckStamp` closure.
type Ack = (Envelope, Option<Throwable>);

#[test]
fn testBatchHandlerNackOnFlushKeepsTheHandledStampsOfTheOtherHandlers() {
    let batch_handler = create_batch_handler_nacking_the_first_batch(2);
    let middleware = HandleMessageMiddleware::new(
        locator(vec![(
            DUMMY_MESSAGE,
            vec![
                closure("handled", "before"),
                batch_handler.descriptor(alias("batch")),
                closure("handled", "after"),
                closure("handled", "last"),
            ],
        )]),
        false,
        None,
    );

    let acks: Arc<Mutex<Vec<Ack>>> = Arc::default();
    let seen = Arc::clone(&acks);
    let ack = AckStamp::new(move |envelope, e| {
        seen.lock().unwrap().push((envelope, e));
        Ok(())
    });
    middleware
        .handle(
            Envelope::new(dummy_message("Hey"), vec![stamp(ack)]),
            &StackMiddleware::default(),
        )
        .unwrap();
    assert!(acks.lock().unwrap().is_empty());

    batch_handler.flush(true).unwrap();
    let acks = acks.lock().unwrap();
    assert_eq!(1, acks.len());
    let (envelope, e) = &acks[0];
    let e = e.as_ref().unwrap();
    let failed = downcast::<HandlerFailedException>(e).expect("HandlerFailedException");
    assert_eq!(
        handled_names(envelope),
        handled_names(failed.get_envelope())
    );
    assert_eq!(
        vec!["Closure@before", "Closure@after", "Closure@last"],
        handled_names(envelope)
    );
}

#[test]
fn testBatchHandlerNackWhileHandlingTheMessageRunsTheNextHandlersAgainOnRetry() {
    let dispatched: Arc<Mutex<Vec<Object>>> = Arc::default();
    let bus_slot: Arc<Mutex<Option<Arc<MessageBus>>>> = Arc::default();
    let after = {
        let slot = Arc::clone(&bus_slot);
        HandlerDescriptor::closure(
            move |_| {
                let bus = slot.lock().unwrap().clone().unwrap();
                bus.dispatch(
                    second_message(),
                    vec![stamp(DispatchAfterCurrentBusStamp::new())],
                )?;
                Ok(Value::Null)
            },
            alias("after"),
        )
    };
    let on_second = {
        let dispatched = Arc::clone(&dispatched);
        HandlerDescriptor::closure(
            move |arguments| {
                if let Some(Value::Object(message)) = arguments.first() {
                    dispatched.lock().unwrap().push(Arc::clone(message));
                }
                Ok(Value::Null)
            },
            PhpArray::new(),
        )
    };
    let bus = Arc::new(MessageBus::new(vec![
        Arc::new(DispatchAfterCurrentBusMiddleware::new()),
        Arc::new(HandleMessageMiddleware::new(
            locator(vec![
                (
                    DUMMY_MESSAGE,
                    vec![
                        create_batch_handler_nacking_the_first_batch(1).descriptor(alias("batch")),
                        after,
                    ],
                ),
                (SECOND_MESSAGE, vec![on_second]),
            ]),
            false,
            None,
        )),
    ]));
    *bus_slot.lock().unwrap() = Some(Arc::clone(&bus));

    let acks: Arc<Mutex<Vec<Envelope>>> = Arc::default();
    let seen = Arc::clone(&acks);
    let ack = AckStamp::new(move |envelope, _| {
        seen.lock().unwrap().push(envelope);
        Ok(())
    });
    let error = bus
        .dispatch(dummy_message("Hey"), vec![stamp(ack)])
        .expect_err("The batch handler should fail.");
    assert!(error.is_a(HandlerFailedException::CLASS));

    assert!(dispatched.lock().unwrap().is_empty());
    let retry = {
        let acks = acks.lock().unwrap();
        assert_eq!(1, acks.len());
        acks[0].without_all(AckStamp::CLASS)
    };
    bus.dispatch(retry.into_object(), vec![]).unwrap();
    assert_eq!(1, dispatched.lock().unwrap().len());
    *bus_slot.lock().unwrap() = None;
}

#[test]
fn testBatchHandlerNoAck() {
    let handler = Arc::new(
        BatchHandler::new(BATCH_ANONYMOUS, Box::new(|_| Ok(()))).with_should_flush(|| true),
    );
    let middleware = HandleMessageMiddleware::new(
        locator(vec![(
            DUMMY_MESSAGE,
            vec![handler.descriptor(PhpArray::new())],
        )]),
        false,
        None,
    );

    let error: Arc<Mutex<Option<Throwable>>> = Arc::default();
    let seen = Arc::clone(&error);
    let ack = AckStamp::new(move |_, e| {
        *seen.lock().unwrap() = e;
        Ok(())
    });

    let e = middleware
        .handle(
            Envelope::new(dummy_message("Hey"), vec![stamp(ack)]),
            &StackMiddleware::default(),
        )
        .unwrap_err();
    assert!(e.is_a(&ExceptionClass::Logic.class()));
    assert!(e.message().to_string_lossy().contains(
        "The acknowledger was not called by the \"Symfony\\Component\\Messenger\\Handler\\BatchHandlerInterface@anonymous\" batch handler."
    ));
}

#[test]
fn testBatchHandlerNoBatch() {
    let processed: Arc<Mutex<Vec<Object>>> = Arc::default();
    let recorded = Arc::clone(&processed);
    let handler = Arc::new(
        BatchHandler::new(
            BATCH_ANONYMOUS,
            Box::new(move |jobs: &[Job]| {
                *recorded.lock().unwrap() = jobs
                    .iter()
                    .map(|(message, _)| Arc::clone(message))
                    .collect();
                let (job, ack) = &jobs[0];
                ack.ack(Value::Object(Arc::clone(job)))
            }),
        )
        .with_should_flush(|| false),
    );
    let middleware = HandleMessageMiddleware::new(
        locator(vec![(
            DUMMY_MESSAGE,
            vec![handler.descriptor(PhpArray::new())],
        )]),
        false,
        None,
    );

    let message = dummy_message("Hey");
    middleware
        .handle(
            Envelope::new(Arc::clone(&message), vec![]),
            &StackMiddleware::default(),
        )
        .unwrap();
    assert!(same_objects(&[&message], &processed.lock().unwrap()));
}

#[test]
fn testBatchHandlerFlushFalseDoesNotFlushPartialBatch() {
    let processed: Arc<Mutex<Vec<Object>>> = Arc::default();
    let handler = Arc::new(recording_batch_handler(&processed).with_batch_size(3));
    let middleware = HandleMessageMiddleware::new(
        locator(vec![(
            DUMMY_MESSAGE,
            vec![handler.descriptor(PhpArray::new())],
        )]),
        false,
        None,
    );

    let ack = AckStamp::new(|_, _| Ok(()));
    let message = dummy_message("Hey");
    let envelope = middleware
        .handle(
            Envelope::new(Arc::clone(&message), vec![stamp(ack)]),
            &StackMiddleware::default(),
        )
        .unwrap();

    assert!(processed.lock().unwrap().is_empty());
    assert_eq!(1, envelope.all_of(NoAutoAckStamp::CLASS).len());

    handler.flush(false).unwrap();
    assert!(processed.lock().unwrap().is_empty());

    handler.flush(true).unwrap();
    assert!(same_objects(&[&message], &processed.lock().unwrap()));
}

#[test]
fn testHandlerArgumentsStamp() {
    let message = dummy_message("Hey");
    let envelope = Envelope::new(Arc::clone(&message), vec![]).with_stamp(
        HandlerArgumentsStamp::new(PhpArray::list([Value::from("additional argument")])),
    );
    let handler = Arc::new(RecordingHandler::default());
    let middleware = HandleMessageMiddleware::new(
        locator(vec![(
            DUMMY_MESSAGE,
            vec![HandlerDescriptor::new(
                TEST_CALLABLE,
                handler.handler_fn(Value::Null),
                PhpArray::new(),
            )],
        )]),
        false,
        None,
    );

    let (stack, _) = get_stack_mock(true);
    middleware.handle(envelope, &*stack).unwrap();
    let calls = handler.calls();
    assert_eq!(1, calls.len());
    assert!(same_object(&calls[0][0], &message));
    assert_eq!(Value::from("additional argument"), calls[0][1]);
}

#[test]
fn testHandlerArgumentsStampNamedArgument() {
    let message = dummy_message("Hey");
    let mut arguments = PhpArray::new();
    arguments.insert("namedArgument", Value::from("additional named argument"));
    let envelope = Envelope::new(Arc::clone(&message), vec![])
        .with_stamp(HandlerArgumentsStamp::new(arguments));
    let handler = Arc::new(RecordingHandler::default());
    let middleware = HandleMessageMiddleware::new(
        locator(vec![(
            DUMMY_MESSAGE,
            vec![HandlerDescriptor::new(
                "Symfony\\Component\\Messenger\\Tests\\Middleware\\HandleMessageMiddlewareNamedArgumentTestCallable::__invoke",
                handler.handler_fn(Value::Null),
                PhpArray::new(),
            )],
        )]),
        false,
        None,
    );

    let (stack, _) = get_stack_mock(true);
    middleware.handle(envelope, &*stack).unwrap();
    let calls = handler.calls();
    assert_eq!(1, calls.len());
    assert!(same_object(&calls[0][0], &message));
    assert_eq!(Value::from("additional named argument"), calls[0][1]);
}
