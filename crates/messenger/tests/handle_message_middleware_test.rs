//! Upstream: symfony/messenger Tests/Middleware/HandleMessageMiddlewareTest.php Test/Middleware/MiddlewareTestCase.php

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Object, PhpArray, Value, php_array};
use php2rs_rustfony_messenger::event::{
    HandlerFailureEvent, HandlerStartingEvent, HandlerSuccessEvent,
};
use php2rs_rustfony_messenger::exception::{
    ExceptionClass, HandlerFailedException, Result, Throwable, WrappedExceptions, downcast, thrown,
};
use php2rs_rustfony_messenger::handler::{
    BatchHandler, BatchHandlerInterface, HandlerDescriptor, HandlersLocator, Job, StampParameter,
};
use php2rs_rustfony_messenger::middleware::{
    DispatchAfterCurrentBusMiddleware, HandleMessageMiddleware, MiddlewareInterface,
    StackMiddleware,
};
use php2rs_rustfony_messenger::retry::RetryDecider;
use php2rs_rustfony_messenger::stamp::{
    AckStamp, DispatchAfterCurrentBusStamp, FlushBatchHandlersStamp, HandledStamp,
    HandlerArgumentsStamp, NoAutoAckStamp, ReceivedStamp, Stamp, TrustStamp, stamp, stamp_as,
};
use php2rs_rustfony_messenger::{Envelope, MessageBus, MessageBusInterface};
use symfony_event_dispatcher_contracts::{
    EventDispatcherInterface, EventObject, Throwable as DispatcherError,
};

use crate::support::{
    DUMMY_MESSAGE, RecordingHandler, SECOND_MESSAGE, an_envelope_stamp, dummy_message,
    get_stack_mock, same_envelope, same_object, second_message,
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

/// The middleware of these handlers of `DummyMessage`.
fn middleware_of(handlers: Vec<HandlerDescriptor>) -> HandleMessageMiddleware {
    HandleMessageMiddleware::new(locator(vec![(DUMMY_MESSAGE, handlers)]), false, None)
}

/// `new AckStamp(static function () {})`.
fn ack() -> Stamp {
    stamp(AckStamp::new(|_, _| Ok(())))
}

fn hey(stamps: Vec<Stamp>) -> Envelope {
    Envelope::new(dummy_message("Hey"), stamps)
}

/// `$middleware->handle($envelope, new StackMiddleware())`.
fn handle(middleware: &HandleMessageMiddleware, envelope: Envelope) -> Result<Envelope> {
    middleware.handle(envelope, &StackMiddleware::default())
}

/// The same with `getStackMock()`.
fn handle_with_next(middleware: &HandleMessageMiddleware, envelope: Envelope) -> Envelope {
    let (stack, next) = get_stack_mock(true);
    let envelope = middleware.handle(envelope, &*stack).unwrap();
    assert_eq!(1, next.unwrap().calls.load(Ordering::SeqCst));
    envelope
}

/// `assertSame($a, $b)` for two descriptors.
fn same_descriptor(a: &HandlerDescriptor, b: &HandlerDescriptor) -> bool {
    Arc::ptr_eq(a.get_handler(), b.get_handler())
}

#[test]
fn testBatchHandlerCanBeUsedWithAckStamp() {
    let processed: Arc<Mutex<Vec<Object>>> = Arc::default();
    let handler = Arc::new(recording_batch_handler(&processed).with_should_flush(|| true));
    let middleware = middleware_of(vec![handler.descriptor(PhpArray::new())]);

    let envelope = handle(&middleware, hey(vec![ack()])).unwrap();

    assert!(envelope.last(NoAutoAckStamp::CLASS).is_none());
    assert_eq!(1, processed.lock().unwrap().len());
}

#[test]
fn testBatchHandlerLeavesAFullBatchToTheWorkerWhenTheAckStampAllowsIt() {
    let processed: Arc<Mutex<Vec<Object>>> = Arc::default();
    let handler = recording_batch_handler(&processed)
        .with_batch_size(2)
        .with_idle_timeout(None);
    let descriptor = Arc::new(handler).descriptor(PhpArray::new());
    let middleware = middleware_of(vec![descriptor.clone()]);

    let acked_messages: Arc<Mutex<Vec<Value>>> = Arc::default();
    let deferred_flushes: Arc<Mutex<Vec<HandlerDescriptor>>> = Arc::default();
    let acked = Arc::clone(&acked_messages);
    let deferred = Arc::clone(&deferred_flushes);
    let ack_stamp = stamp(
        AckStamp::new(move |envelope: Envelope, _| {
            let last = envelope.last_of::<HandledStamp>(HandledStamp::CLASS);
            acked
                .lock()
                .unwrap()
                .push(last.unwrap().get_result().clone());
            Ok(())
        })
        .with_defer_flush(move |descriptor| deferred.lock().unwrap().push(descriptor.clone())),
    );
    let messages = [dummy_message("Hey"), dummy_message("Bob")];
    let dispatch = |message: &Object| {
        let stamps = vec![Arc::clone(&ack_stamp)];
        handle(&middleware, Envelope::new(Arc::clone(message), stamps)).unwrap()
    };

    dispatch(&messages[0]);
    let envelope = dispatch(&messages[1]);

    assert_eq!(0, processed.lock().unwrap().len());
    {
        let deferred = deferred_flushes.lock().unwrap();
        assert_eq!(1, deferred.len());
        assert!(same_descriptor(&descriptor, &deferred[0]));
    }
    let no_auto_ack = envelope.last_of::<NoAutoAckStamp>(NoAutoAckStamp::CLASS);
    let no_auto_ack = no_auto_ack.unwrap();
    assert!(same_descriptor(
        &descriptor,
        no_auto_ack.get_handler_descriptor()
    ));

    handle(
        &middleware,
        envelope.with_stamp(FlushBatchHandlersStamp::new(true)),
    )
    .unwrap();

    let expected = [&messages[0], &messages[1]];
    assert!(same_objects(&expected, &processed.lock().unwrap()));
    let acked = acked_messages.lock().unwrap();
    assert_eq!(2, acked.len());
    assert!(same_object(&acked[0], &messages[0]));
    assert!(same_object(&acked[1], &messages[1]));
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

const AN_ENVELOPE_STAMP: &str = "Symfony\\Component\\Messenger\\Tests\\Fixtures\\AnEnvelopeStamp";

/// `$name`, a parameter of the class `class`.
fn parameter(name: &str, class: &str, position: usize) -> StampParameter {
    StampParameter {
        name: name.to_owned(),
        class: class.to_owned(),
        allows_null: false,
        has_default: false,
        position,
    }
}

/// `AnEnvelopeStamp $name`.
fn required(name: &str, position: usize) -> StampParameter {
    parameter(name, AN_ENVELOPE_STAMP, position)
}

/// `?AnEnvelopeStamp $name`.
fn nullable(name: &str, position: usize) -> StampParameter {
    StampParameter {
        allows_null: true,
        ..required(name, position)
    }
}

/// `?AnEnvelopeStamp $name = null`.
fn optional(name: &str, position: usize) -> StampParameter {
    StampParameter {
        has_default: true,
        ..nullable(name, position)
    }
}

/// A handler with these parameters after the message, and its calls.
fn stamp_handler(
    parameters: Vec<StampParameter>,
) -> (HandleMessageMiddleware, Arc<RecordingHandler>) {
    let handler = Arc::new(RecordingHandler::default());
    let descriptor =
        HandlerDescriptor::new("Closure", handler.handler_fn(Value::Null), PhpArray::new())
            .with_stamp_parameters(parameters);
    (middleware_of(vec![descriptor]), handler)
}

/// The arguments after the message of the only call.
fn extra_arguments(handler: &RecordingHandler) -> Vec<Value> {
    let calls = handler.calls();
    assert_eq!(1, calls.len());
    calls[0][1..].to_vec()
}

/// `assertSame()` for the arguments.
fn assert_same_arguments(expected: &[Value], actual: &[Value]) {
    assert_eq!(expected.len(), actual.len(), "{actual:?}");
    for (expected, actual) in expected.iter().zip(actual) {
        assert!(expected.identical(actual), "{expected:?} !== {actual:?}");
    }
}

/// `new AnEnvelopeStamp()`, as a stamp and as a value.
fn a_stamp() -> (Stamp, Value) {
    let stamp = an_envelope_stamp();
    let value = Value::Object(Arc::clone(&stamp) as Object);
    (stamp, value)
}

#[test]
fn testEnvelopeArgument() {
    let envelope = hey(vec![]);
    let (middleware, handler) = stamp_handler(vec![parameter("envelope", Envelope::CLASS, 1)]);

    handle_with_next(&middleware, envelope.clone());

    let arguments = extra_arguments(&handler);
    assert_eq!(1, arguments.len());
    let received = arguments[0].as_object().unwrap();
    assert!(same_envelope(&envelope, received.downcast_ref().unwrap()));
}

#[test]
fn testStampArgument() {
    let (stamp, value) = a_stamp();
    let (middleware, handler) = stamp_handler(vec![required("stamp", 1)]);

    handle_with_next(&middleware, hey(vec![an_envelope_stamp(), stamp]));

    assert_same_arguments(&[value], &extra_arguments(&handler));
}

#[test]
fn testNullableStampArgumentIsNullWhenTheStampIsMissing() {
    let (middleware, handler) = stamp_handler(vec![nullable("stamp", 1)]);

    handle_with_next(&middleware, hey(vec![]));

    assert_same_arguments(&[Value::Null], &extra_arguments(&handler));
}

#[test]
fn testTheDefaultValueOfAStampArgumentAppliesWhenTheStampIsMissing() {
    let (middleware, handler) = stamp_handler(vec![StampParameter {
        has_default: true,
        ..required("stamp", 1)
    }]);

    handle_with_next(&middleware, hey(vec![]));

    // no argument is given: the handler uses its default value
    assert_same_arguments(&[], &extra_arguments(&handler));
}

/// The wrapped exceptions of a `HandlerFailedException`, by handler name.
fn wrapped_exceptions(result: Result<Envelope>) -> Vec<(String, Throwable)> {
    let error = result.expect_err("Exception not thrown.");
    downcast::<HandlerFailedException>(&error)
        .expect("a HandlerFailedException")
        .get_wrapped_exceptions(None, false)
        .into_iter()
        .map(|(key, e)| (String::from_utf8_lossy(&key.bytes()).into_owned(), e))
        .collect()
}

fn handle_failing(middleware: &HandleMessageMiddleware, envelope: Envelope) -> Result<Envelope> {
    let (stack, _) = get_stack_mock(false);
    middleware.handle(envelope, &*stack)
}

#[test]
fn testAMissingRequiredStampArgumentThrows() {
    let (middleware, _) = stamp_handler(vec![required("stamp", 1)]);

    let wrapped = wrapped_exceptions(handle_failing(&middleware, hey(vec![])));

    let [(name, exception)] = wrapped.as_slice() else {
        panic!("one exception expected");
    };
    assert_eq!("Closure", name);
    assert_eq!(
        "Symfony\\Component\\Messenger\\Exception\\LogicException",
        exception.class()
    );
    assert_eq!(
        "Handler \"Closure\" requires a \"Symfony\\Component\\Messenger\\Tests\\Fixtures\\AnEnvelopeStamp\" stamp for argument \"$stamp\", but the envelope carries none.",
        exception.message().to_string_lossy()
    );
}

/// A batch handler that acks each message with it, and flushes at once.
fn acking_batch_handler() -> BatchHandler {
    recording_batch_handler(&Arc::default()).with_should_flush(|| true)
}

/// A batch handler with `?AnEnvelopeStamp $stamp = null` after `$ack`, and
/// the stamps it got.
fn batch_handler_with_stamp() -> (HandleMessageMiddleware, Arc<Mutex<Vec<Value>>>) {
    let stamps: Arc<Mutex<Vec<Value>>> = Arc::default();
    let handler = Arc::new(acking_batch_handler());
    let handle = handler.handler_fn();
    let received = Arc::clone(&stamps);
    let descriptor = HandlerDescriptor::batch(
        handler,
        Arc::new(move |arguments: &[Value]| {
            let stamp = arguments.get(2).cloned().unwrap_or(Value::Null);
            received.lock().unwrap().push(stamp);
            handle(arguments)
        }),
        PhpArray::new(),
    )
    .with_stamp_parameters([optional("stamp", 2)]);
    (middleware_of(vec![descriptor]), stamps)
}

#[test]
fn testBatchHandlerStampArgument() {
    let (middleware, stamps) = batch_handler_with_stamp();
    let (stamp, value) = a_stamp();

    handle(&middleware, hey(vec![ack(), stamp])).unwrap();
    handle(&middleware, Envelope::new(dummy_message("Bob"), vec![])).unwrap();

    assert_same_arguments(&[value, Value::Null], &stamps.lock().unwrap());
}

#[test]
fn testHandlerArgumentsStampCombinesWithStampArguments() {
    let (stamp, value) = a_stamp();
    // `string $additional` is the first parameter after the message
    let (middleware, handler) = stamp_handler(vec![required("stamp", 2)]);
    let additional = arguments(php_array!["additional argument"]);

    handle_with_next(&middleware, hey(vec![additional, stamp]));

    assert_same_arguments(
        &[Value::from("additional argument"), value],
        &extra_arguments(&handler),
    );
}

/// `new HandlerArgumentsStamp($arguments)`.
fn arguments(arguments: PhpArray) -> Stamp {
    stamp(HandlerArgumentsStamp::new(arguments))
}

/// The name, the parameters of the handler, the stamps and the expected
/// arguments.
type StampParameterCase = (&'static str, Vec<StampParameter>, Vec<Stamp>, Vec<Value>);

#[test]
fn testHandlerArgumentsStampTakesPrecedenceOverStampArguments() {
    let (from_envelope, from_envelope_value) = a_stamp();
    let from_envelope = || Arc::clone(&from_envelope);
    let from_arguments = a_stamp().1;
    let positional = || arguments(PhpArray::list([from_arguments.clone()]));
    let named = || {
        let mut named = PhpArray::new();
        named.insert("stamp", from_arguments.clone());
        arguments(named)
    };
    let envelope = Value::Object(Envelope::new(dummy_message("Bob"), vec![]).into_object());
    let expected = || vec![from_arguments.clone()];

    let cases: Vec<StampParameterCase> = vec![
        (
            "positional",
            vec![optional("stamp", 1)],
            vec![from_envelope(), positional()],
            expected(),
        ),
        (
            "positional, nullable",
            vec![nullable("stamp", 1)],
            vec![positional()],
            expected(),
        ),
        (
            "positional, required",
            vec![required("stamp", 1)],
            vec![positional()],
            expected(),
        ),
        (
            "positional, envelope",
            vec![parameter("envelope", Envelope::CLASS, 1)],
            vec![arguments(PhpArray::list([envelope.clone()]))],
            vec![envelope],
        ),
        (
            "named",
            vec![optional("stamp", 1)],
            vec![from_envelope(), named()],
            expected(),
        ),
        (
            "named, nullable",
            vec![nullable("stamp", 1)],
            vec![named()],
            expected(),
        ),
        (
            "fewer arguments than stamp parameters",
            vec![optional("first", 1), optional("second", 2)],
            vec![from_envelope(), positional()],
            vec![from_arguments.clone(), from_envelope_value],
        ),
        (
            "more arguments than stamp parameters",
            vec![optional("stamp", 1)],
            vec![
                from_envelope(),
                arguments(PhpArray::list([
                    from_arguments.clone(),
                    Value::from("extra"),
                ])),
            ],
            vec![from_arguments.clone(), Value::from("extra")],
        ),
        // a variadic parameter is not a stamp parameter
        ("variadic", vec![], vec![from_envelope()], vec![]),
        (
            "variadic, missing from the envelope",
            vec![],
            vec![],
            vec![],
        ),
        (
            "variadic, positional",
            vec![],
            vec![from_envelope(), positional()],
            expected(),
        ),
    ];
    for (name, parameters, stamps, expected) in cases {
        let (middleware, handler) = stamp_handler(parameters);

        handle_with_next(&middleware, hey(stamps));

        println!("{name}");
        assert_same_arguments(&expected, &extra_arguments(&handler));
    }
}

#[test]
fn testHandlerArgumentsStampTakesPrecedenceOverStampArgumentsOfABatchHandler() {
    let (middleware, stamps) = batch_handler_with_stamp();
    let value = a_stamp().1;
    let arguments = arguments(PhpArray::list([value.clone()]));

    handle(
        &middleware,
        hey(vec![ack(), an_envelope_stamp(), arguments]),
    )
    .unwrap();

    assert_same_arguments(&[value], &stamps.lock().unwrap());
}

/// An event of `RecordingHandlerEventDispatcher`.
#[derive(Clone)]
enum HandlerEvent {
    Starting(HandlerDescriptor),
    Success(HandlerDescriptor, Envelope),
    Failure(HandlerDescriptor, Throwable),
}

impl HandlerEvent {
    fn assert_starting(&self, descriptor: &HandlerDescriptor) {
        assert!(matches!(self, Self::Starting(d) if same_descriptor(d, descriptor)));
    }

    fn is_success(&self, descriptor: &HandlerDescriptor) -> bool {
        matches!(self, Self::Success(d, _) if same_descriptor(d, descriptor))
    }

    fn success_envelope(&self) -> &Envelope {
        match self {
            Self::Success(_, envelope) => envelope,
            _ => panic!("a HandlerSuccessEvent expected"),
        }
    }

    fn failure(&self) -> (&HandlerDescriptor, &Throwable) {
        match self {
            Self::Failure(descriptor, exception) => (descriptor, exception),
            _ => panic!("a HandlerFailureEvent expected"),
        }
    }
}

/// `RecordingHandlerEventDispatcher`.
#[derive(Default)]
struct RecordingHandlerEventDispatcher(Mutex<Vec<HandlerEvent>>);

impl RecordingHandlerEventDispatcher {
    fn events(&self) -> Vec<HandlerEvent> {
        self.0.lock().unwrap().clone()
    }
}

impl EventDispatcherInterface for RecordingHandlerEventDispatcher {
    fn dispatch(
        &self,
        event: &mut dyn EventObject,
        _event_name: Option<&str>,
    ) -> std::result::Result<(), DispatcherError> {
        let event = if let Some(event) = event.downcast_ref::<HandlerStartingEvent>() {
            HandlerEvent::Starting(event.handler_descriptor.clone())
        } else if let Some(event) = event.downcast_ref::<HandlerSuccessEvent>() {
            HandlerEvent::Success(event.handler_descriptor.clone(), event.envelope.clone())
        } else if let Some(event) = event.downcast_ref::<HandlerFailureEvent>() {
            HandlerEvent::Failure(event.handler_descriptor.clone(), event.exception.clone())
        } else {
            panic!("unexpected event {}", event.class());
        };
        self.0.lock().unwrap().push(event);
        Ok(())
    }
}

/// The middleware with a recording dispatcher.
fn dispatching_middleware(
    handlers: Vec<HandlerDescriptor>,
) -> (
    HandleMessageMiddleware,
    Arc<RecordingHandlerEventDispatcher>,
) {
    let dispatcher = Arc::new(RecordingHandlerEventDispatcher::default());
    let middleware =
        middleware_of(handlers).with_event_dispatcher(Some(Arc::clone(&dispatcher) as _));
    (middleware, dispatcher)
}

#[test]
fn testDispatchHandlerEvents() {
    let success_descriptor = HandlerDescriptor::new(
        TEST_CALLABLE,
        Arc::new(|_: &[Value]| Ok(Value::Null)),
        alias("successHandler"),
    );
    let exception = thrown("RuntimeException", "Handler failed");
    let throwing = Arc::clone(&exception);
    let failure_descriptor = HandlerDescriptor::new(
        TEST_CALLABLE,
        Arc::new(move |_: &[Value]| Err(Arc::clone(&throwing))),
        alias("failureHandler"),
    );
    let (middleware, dispatcher) =
        dispatching_middleware(vec![success_descriptor.clone(), failure_descriptor.clone()]);

    let error = handle(&middleware, hey(vec![]))
        .expect_err("The failing handler should bubble up as a HandlerFailedException.");
    assert_eq!(HandlerFailedException::CLASS, error.class());

    let events = dispatcher.events();
    assert_eq!(4, events.len());
    events[0].assert_starting(&success_descriptor);
    assert!(events[1].is_success(&success_descriptor));
    assert_eq!(
        vec![success_descriptor.get_name()],
        handled_names(events[1].success_envelope())
    );
    events[2].assert_starting(&failure_descriptor);
    let (descriptor, thrown) = events[3].failure();
    assert!(same_descriptor(&failure_descriptor, descriptor));
    assert!(Arc::ptr_eq(&exception, thrown));
}

/// A batch handler of `batch_size` messages that acks each with it.
fn batch_of(batch_size: usize) -> Arc<BatchHandler> {
    Arc::new(
        recording_batch_handler(&Arc::default())
            .with_batch_size(batch_size)
            .with_idle_timeout(None),
    )
}

#[test]
fn testBatchHandlerOutcomeEventsAreDispatchedWhenTheBatchIsFlushed() {
    let descriptor = batch_of(2).descriptor(PhpArray::new());
    let (middleware, dispatcher) = dispatching_middleware(vec![descriptor.clone()]);
    let first = dummy_message("Hey");
    let second = dummy_message("Bob");

    handle(&middleware, Envelope::new(Arc::clone(&first), vec![ack()])).unwrap();

    // the message is only queued at this point: no outcome yet
    let events = dispatcher.events();
    assert_eq!(1, events.len());
    events[0].assert_starting(&descriptor);

    // the second message fills the batch, which flushes both
    handle(&middleware, Envelope::new(Arc::clone(&second), vec![ack()])).unwrap();

    let events = dispatcher.events();
    assert_eq!(4, events.len());
    events[1].assert_starting(&descriptor);
    let envelope = events[2].success_envelope();
    assert!(Arc::ptr_eq(&first, envelope.get_message()));
    let handled = envelope.last_of::<HandledStamp>(HandledStamp::CLASS);
    assert!(same_object(handled.unwrap().get_result(), &first));
    let envelope = events[3].success_envelope();
    assert!(Arc::ptr_eq(&second, envelope.get_message()));
}

#[test]
fn testAPendingBatchDoesNotSwallowTheOutcomeOfTheNextHandler() {
    let batch_descriptor = batch_of(2).descriptor(alias("batchHandler"));
    let sync_handler = Arc::new(RecordingHandler::default());
    let sync_descriptor = HandlerDescriptor::new(
        TEST_CALLABLE,
        sync_handler.handler_fn(Value::Null),
        alias("syncHandler"),
    );
    let (middleware, dispatcher) =
        dispatching_middleware(vec![batch_descriptor.clone(), sync_descriptor.clone()]);

    handle(&middleware, hey(vec![ack()])).unwrap();

    // the batch is still pending, but the second handler ran and must report its own outcome
    let events = dispatcher.events();
    assert_eq!(3, events.len());
    events[0].assert_starting(&batch_descriptor);
    events[1].assert_starting(&sync_descriptor);
    assert!(events[2].is_success(&sync_descriptor));

    // the second message fills the batch: both pending batch outcomes are dispatched
    handle(
        &middleware,
        Envelope::new(dummy_message("Bob"), vec![ack()]),
    )
    .unwrap();

    let events = dispatcher.events();
    let outcomes = events.iter().filter(|e| e.is_success(&batch_descriptor));
    assert_eq!(2, outcomes.count());
    assert_eq!(2, sync_handler.calls().len());
}

#[test]
fn testBatchHandlerFailureIsDispatchedOnceWithTheHandlerException() {
    let handler = BatchHandler::new(
        BATCH_ANONYMOUS,
        Box::new(|jobs: &[Job]| {
            for (_, ack) in jobs {
                ack.nack(thrown("RuntimeException", "nacked"))?;
            }
            Ok(())
        }),
    )
    .with_batch_size(1)
    .with_idle_timeout(None);
    let descriptor = Arc::new(handler).descriptor(PhpArray::new());
    let (middleware, dispatcher) = dispatching_middleware(vec![descriptor.clone()]);

    let error = handle(&middleware, hey(vec![ack()]))
        .expect_err("The nacked batch should bubble up as a HandlerFailedException.");
    assert_eq!(HandlerFailedException::CLASS, error.class());

    let events = dispatcher.events();
    assert_eq!(2, events.len());
    events[0].assert_starting(&descriptor);
    assert_eq!("nacked", events[1].failure().1.message().to_string_lossy());
}

#[test]
fn testHandlerOutcomeEventIsDispatchedWhenAPreviousBatchIsFlushedMeanwhile() {
    let batch_handler = batch_of(2);
    let batch_descriptor = batch_handler.descriptor(alias("batchHandler"));
    let flushing_descriptor = HandlerDescriptor::closure(
        move |_| batch_handler.flush(true).map(|()| Value::Null),
        alias("flushingHandler"),
    );
    let (middleware, dispatcher) =
        dispatching_middleware(vec![batch_descriptor.clone(), flushing_descriptor.clone()]);

    handle(&middleware, hey(vec![ack()])).unwrap();

    let events = dispatcher.events();
    assert_eq!(4, events.len());
    events[0].assert_starting(&batch_descriptor);
    events[1].assert_starting(&flushing_descriptor);
    assert!(events[2].is_success(&batch_descriptor));
    assert!(events[3].is_success(&flushing_descriptor));
}

fn trusted() -> Stamp {
    stamp(TrustStamp::trusted())
}

fn untrusted() -> Stamp {
    stamp(TrustStamp::untrusted())
}

fn received() -> Stamp {
    stamp(ReceivedStamp::new("async"))
}

/// A handler with the option `sign`, and its calls.
fn signed_handler() -> (HandleMessageMiddleware, Arc<RecordingHandler>) {
    let handler = Arc::new(RecordingHandler::default());
    let descriptor = HandlerDescriptor::new(
        "Closure",
        handler.handler_fn(Value::Null),
        php_array!["sign" => true],
    );
    (middleware_of(vec![descriptor]), handler)
}

const INVALID_MESSAGE_SIGNATURE: &str =
    "Symfony\\Component\\Messenger\\Exception\\InvalidMessageSignatureException";

#[test]
fn testAHandlerThatRequiresASignatureRefusesAnEnvelopeMarkedUntrusted() {
    let (middleware, handler) = signed_handler();

    for stamps in [
        vec![untrusted()],
        vec![received(), untrusted()],
        vec![trusted(), untrusted()],
    ] {
        let error = handle_failing(&middleware, hey(stamps)).expect_err("Exception not thrown.");

        assert_eq!(Some(false), RetryDecider::decide_from_exception(&error));
        let wrapped = wrapped_exceptions(Err(error));
        let [(name, exception)] = wrapped.as_slice() else {
            panic!("one exception expected");
        };
        assert_eq!("Closure", name);
        assert_eq!(INVALID_MESSAGE_SIGNATURE, exception.class());
        assert_eq!(
            "Handler \"Closure\" requires a verified signature, but message \"Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyMessage\" comes from data that was not verified.",
            exception.message().to_string_lossy()
        );
    }
    assert_eq!(0, handler.calls().len());
}

#[test]
fn testOtherHandlersRunWhenAHandlerThatRequiresASignatureRefusesAnEnvelope() {
    let signed = HandlerDescriptor::closure(
        |_| Ok(Value::from("signed")),
        php_array!["sign" => true, "alias" => "signed"],
    );
    let middleware = middleware_of(vec![signed, closure("other", "other")]);

    let error =
        handle_failing(&middleware, hey(vec![untrusted()])).expect_err("Exception not thrown.");

    let failed = downcast::<HandlerFailedException>(&error).unwrap();
    let handled = failed.get_envelope().all_of(HandledStamp::CLASS);
    let handled: Vec<(&Value, &str)> = handled
        .iter()
        .filter_map(stamp_as::<HandledStamp>)
        .map(|stamp| (stamp.get_result(), stamp.get_handler_name()))
        .collect();
    assert_eq!(vec![(&Value::from("other"), "Closure@other")], handled);
    let wrapped = wrapped_exceptions(Err(error));
    assert_eq!(1, wrapped.len());
    assert_eq!("Closure@signed", wrapped[0].0);
    assert_eq!(INVALID_MESSAGE_SIGNATURE, wrapped[0].1.class());
}

#[test]
fn testAHandlerThatRequiresASignatureHandlesEnvelopesNotMarkedUntrusted() {
    let (middleware, handler) = signed_handler();

    for stamps in [
        vec![],
        vec![received(), trusted()],
        vec![trusted()],
        vec![untrusted(), trusted()],
    ] {
        handle(&middleware, hey(stamps)).unwrap();
    }

    assert_eq!(4, handler.calls().len());
}

#[test]
fn testAHandlerThatRequiresASignatureHandlingAnEnvelopeReceivedWithoutTrustStampIsDeprecated() {
    let (middleware, handler) = signed_handler();

    let (result, deprecations) =
        symfony_deprecation_contracts::collect(|| handle(&middleware, hey(vec![received()])));

    result.unwrap();
    let messages: Vec<_> = deprecations
        .iter()
        .map(|d| String::from_utf8_lossy(&d.message).into_owned())
        .collect();
    assert_eq!(
        vec![format!(
            "Since symfony/messenger 8.2: Handler \"Closure\" requires a signature, but message \"{DUMMY_MESSAGE}\" comes from a transport that did not verify it. Handling such a message is deprecated, and the handler will refuse it in 9.0. Set the \"sign\" option of the transport to sign every message, or make the transport add \"{}::trusted()\" to the messages it creates in this process.",
            TrustStamp::CLASS
        )],
        messages
    );
    assert_eq!(1, handler.calls().len());
}

#[test]
fn testABatchHandlerThatRequiresASignatureRefusesAnEnvelopeMarkedUntrusted() {
    let processed: Arc<Mutex<Vec<Object>>> = Arc::default();
    let handler = Arc::new(recording_batch_handler(&processed).with_should_flush(|| true));
    let descriptor = handler.descriptor(php_array!["sign" => true]);
    let (middleware, dispatcher) = dispatching_middleware(vec![descriptor.clone()]);
    let acked = Arc::new(AtomicBool::new(false));
    let ack = Arc::clone(&acked);
    let ack = stamp(AckStamp::new(move |_, _| {
        ack.store(true, Ordering::SeqCst);
        Ok(())
    }));

    let error =
        handle(&middleware, hey(vec![ack, untrusted()])).expect_err("Exception not thrown.");

    let failed = downcast::<HandlerFailedException>(&error).unwrap();
    assert!(failed.get_envelope().last(NoAutoAckStamp::CLASS).is_none());
    let wrapped = wrapped_exceptions(Err(error));
    assert_eq!(descriptor.get_name(), wrapped[0].0);
    assert_eq!(INVALID_MESSAGE_SIGNATURE, wrapped[0].1.class());
    assert_eq!(0, processed.lock().unwrap().len());
    assert!(!acked.load(Ordering::SeqCst));
    let events = dispatcher.events();
    assert_eq!(2, events.len());
    events[0].assert_starting(&descriptor);
    assert_eq!(INVALID_MESSAGE_SIGNATURE, events[1].failure().1.class());
}
