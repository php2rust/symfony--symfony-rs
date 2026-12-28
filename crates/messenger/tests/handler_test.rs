//! Upstream: symfony/messenger Tests/Handler/AcknowledgerTest.php Tests/Handler/BatchHandlerTest.php Tests/Handler/HandlerDescriptorTest.php Tests/Handler/HandlersLocatorTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::exception::{Throwable, thrown};
use php2rs_rustfony_messenger::handler::{
    Acknowledger, BatchHandler, BatchHandlerInterface, HandlerDescriptor, HandlerFn,
    HandlersLocator, HandlersLocatorInterface,
};
use php2rs_rustfony_messenger::stamp::{ReceivedStamp, stamp};

use crate::support::{DUMMY_MESSAGE, dummy_message, std_class};

fn options(pairs: &[(&str, &str)]) -> PhpArray {
    let mut options = PhpArray::new();
    for (key, value) in pairs {
        options.insert(*key, Value::from(*value));
    }
    options
}

// AcknowledgerTest

#[test]
fn testNackAfterAckThrowsIsAllowed() {
    #[derive(Default)]
    struct Calls {
        ack: usize,
        nack: usize,
        nack_error: Option<Throwable>,
    }
    let calls = Arc::new(Mutex::new(Calls::default()));
    let seen = Arc::clone(&calls);
    let acknowledger = Acknowledger::new(
        "handler",
        Some(Box::new(move |error: Option<Throwable>, _| {
            let mut calls = seen.lock().unwrap();
            match error {
                None => {
                    calls.ack += 1;
                    Err(thrown("RuntimeException", "Ack failed."))
                }
                Some(error) => {
                    calls.nack += 1;
                    calls.nack_error = Some(error);
                    Ok(())
                }
            }
        })),
        None,
    );

    assert!(acknowledger.ack(Value::Null).is_err());

    let error = thrown("RuntimeException", "Nack failed.");
    acknowledger.nack(Arc::clone(&error)).unwrap();

    let calls = calls.lock().unwrap();
    assert_eq!(1, calls.ack);
    assert_eq!(1, calls.nack);
    assert!(Arc::ptr_eq(&error, calls.nack_error.as_ref().unwrap()));
    assert!(acknowledger.is_acknowledged());
    assert!(Arc::ptr_eq(&error, &acknowledger.get_error().unwrap()));
}

// BatchHandlerTest

/// `BatchHandlerTestHandler($error, $processError, $acksBeforeProcessError)`.
fn batch_handler_test_handler(
    error: Option<Throwable>,
    process_error: Option<Throwable>,
    acks_before_process_error: usize,
) -> BatchHandler {
    batch_handler_of_size(error, process_error, acks_before_process_error, 10)
}

/// The same with `$batchSize`.
fn batch_handler_of_size(
    error: Option<Throwable>,
    process_error: Option<Throwable>,
    acks_before_process_error: usize,
    batch_size: usize,
) -> BatchHandler {
    BatchHandler::new(
        "Symfony\\Component\\Messenger\\Tests\\Handler\\BatchHandlerTestHandler",
        Box::new(move |jobs| {
            for (i, (_, ack)) in jobs.iter().enumerate() {
                if let Some(process_error) = &process_error
                    && i == acks_before_process_error
                {
                    return Err(Arc::clone(process_error));
                }
                match &error {
                    Some(error) => ack.nack(Arc::clone(error))?,
                    None => ack.ack(Value::from("the result"))?,
                }
            }
            Ok(())
        }),
    )
    .with_batch_size(batch_size)
}

#[test]
fn testSynchronousAckReturnsTheResult() {
    let handler = batch_handler_test_handler(None, None, 0);
    assert_eq!(
        Value::from("the result"),
        handler.handle(std_class(), None).unwrap()
    );
}

#[test]
fn testSynchronousNackRethrowsTheError() {
    let handler =
        batch_handler_test_handler(Some(thrown("RuntimeException", "handler failed")), None, 0);
    let error = handler.handle(std_class(), None).unwrap_err();
    assert!(error.is_a("RuntimeException"));
    assert_eq!(error.message(), "handler failed");
}

#[test]
fn testSynchronousProcessFailureIsRethrown() {
    let handler =
        batch_handler_test_handler(None, Some(thrown("RuntimeException", "process failed")), 0);
    let error = handler.handle(std_class(), None).unwrap_err();
    assert!(error.is_a("RuntimeException"));
    assert_eq!(error.message(), "process failed");
}

#[test]
fn testProcessFailureNacksTheJobsLeftInTheBatch() {
    let handler =
        batch_handler_test_handler(None, Some(thrown("RuntimeException", "process failed")), 1);
    let results: Arc<Mutex<Vec<(String, Value)>>> = Arc::default();
    for job in ["first", "second"] {
        let results = Arc::clone(&results);
        let ack = Acknowledger::new(
            "handler",
            Some(Box::new(move |e: Option<Throwable>, result: Value| {
                let value = e.map_or(result, |e| Value::String(e.message()));
                results.lock().unwrap().push((job.to_owned(), value));
                Ok(())
            })),
            None,
        );
        handler.handle(std_class(), Some(Arc::new(ack))).unwrap();
    }

    let error = handler.flush(true).unwrap_err();
    assert_eq!(error.message(), "process failed");
    assert_eq!(
        vec![
            ("first".to_owned(), Value::from("the result")),
            ("second".to_owned(), Value::from("process failed")),
        ],
        *results.lock().unwrap()
    );
}

/// `new Acknowledger('handler', static function () {}, null, $deferFlush)`.
fn deferring(defer_flush: impl Fn() -> bool + Send + Sync + 'static) -> Arc<Acknowledger> {
    Arc::new(
        Acknowledger::new("handler", Some(Box::new(|_, _| Ok(()))), None)
            .with_defer_flush(Box::new(defer_flush)),
    )
}

#[test]
fn testFullBatchIsLeftToTheWorkerWhenTheAcknowledgerDefersTheFlush() {
    let handler = batch_handler_of_size(None, None, 0, 2);
    let deferred = Arc::new(AtomicUsize::new(0));
    let defer_flush = || {
        let deferred = Arc::clone(&deferred);
        deferring(move || {
            deferred.fetch_add(1, Ordering::SeqCst);
            true
        })
    };
    let first = defer_flush();
    let second = defer_flush();
    let handle =
        |ack: &Arc<Acknowledger>| handler.handle(std_class(), Some(Arc::clone(ack))).unwrap();

    assert_eq!(Value::Int(1), handle(&first));
    assert_eq!(Value::Int(2), handle(&second));
    assert_eq!(1, deferred.load(Ordering::SeqCst));
    assert!(!first.is_acknowledged());
    assert!(!second.is_acknowledged());

    handler.flush(false).unwrap();

    assert!(first.is_acknowledged());
    assert!(second.is_acknowledged());
}

#[test]
fn testFullBatchIsFlushedRightAwayWhenTheAcknowledgerCannotDeferTheFlush() {
    let handler = batch_handler_of_size(None, None, 0, 1);
    let first = Arc::new(Acknowledger::new(
        "handler",
        Some(Box::new(|_, _| Ok(()))),
        None,
    ));
    let second = deferring(|| false);

    for ack in [&first, &second] {
        let result = handler.handle(std_class(), Some(Arc::clone(ack))).unwrap();
        assert_eq!(Value::Int(0), result);
    }
    assert!(first.is_acknowledged());
    assert!(second.is_acknowledged());
}

// HandlerDescriptorTest

#[test]
fn testHandlersWithoutStampParameters() {
    let descriptor = HandlerDescriptor::closure(|_| Ok(Value::Null), PhpArray::new());

    assert_eq!(0, descriptor.get_stamp_parameters().len());
}

#[test]
fn testTheAliasIsPartOfTheName() {
    let descriptor = HandlerDescriptor::new(
        "Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyCommandHandler::__invoke",
        Arc::new(|_: &[Value]| Ok(Value::Null)),
        options(&[("alias", "handler_a")]),
    );
    assert_eq!(
        "Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyCommandHandler::__invoke@handler_a",
        descriptor.get_name()
    );
}

#[test]
fn testGetOptions() {
    let options = options(&[("option1", "value1"), ("option2", "value2")]);
    let descriptor = HandlerDescriptor::closure(|_| Ok(Value::Null), options.clone());
    assert_eq!(&options, descriptor.get_options());
}

// HandlersLocatorTest

const CALLABLE: &str =
    "Symfony\\Component\\Messenger\\Tests\\Handler\\HandlersLocatorTestCallable::__invoke";

fn test_callable() -> HandlerFn {
    Arc::new(|_: &[Value]| Ok(Value::Null))
}

#[test]
fn testItYieldsHandlerDescriptors() {
    let handler = test_callable();
    let locator = HandlersLocator::new(vec![(
        DUMMY_MESSAGE.to_owned(),
        vec![HandlerDescriptor::new(
            CALLABLE,
            Arc::clone(&handler),
            PhpArray::new(),
        )],
    )]);
    let descriptor = HandlerDescriptor::new(CALLABLE, Arc::clone(&handler), PhpArray::new());
    let handlers = locator
        .get_handlers(&Envelope::new(dummy_message("a"), vec![]))
        .unwrap();
    assert_eq!(1, handlers.len());
    assert_eq!(descriptor.get_name(), handlers[0].get_name());
    assert!(Arc::ptr_eq(&handler, handlers[0].get_handler()));
}

#[test]
fn testItYieldsHandlersHavingTheSameNameOnlyOnce() {
    let first = HandlerDescriptor::new(CALLABLE, test_callable(), PhpArray::new());
    let locator = HandlersLocator::new(vec![(
        DUMMY_MESSAGE.to_owned(),
        vec![
            first.clone(),
            HandlerDescriptor::new(CALLABLE, test_callable(), PhpArray::new()),
        ],
    )]);
    let handlers = locator
        .get_handlers(&Envelope::new(dummy_message("Body"), vec![]))
        .unwrap();
    assert_eq!(1, handlers.len());
    assert!(Arc::ptr_eq(first.get_handler(), handlers[0].get_handler()));
}

#[test]
fn testItReturnsOnlyHandlersMatchingTransport() {
    let first = HandlerDescriptor::new(CALLABLE, test_callable(), options(&[("alias", "one")]));
    let second = HandlerDescriptor::new(
        CALLABLE,
        test_callable(),
        options(&[("from_transport", "transportName"), ("alias", "three")]),
    );
    let locator = HandlersLocator::new(vec![(
        DUMMY_MESSAGE.to_owned(),
        vec![
            first.clone(),
            HandlerDescriptor::new(
                CALLABLE,
                test_callable(),
                options(&[("from_transport", "ignored"), ("alias", "two")]),
            ),
            second.clone(),
        ],
    )]);
    let handlers = locator
        .get_handlers(&Envelope::new(
            dummy_message("Body"),
            vec![stamp(ReceivedStamp::new("transportName"))],
        ))
        .unwrap();
    let names: Vec<String> = handlers.iter().map(HandlerDescriptor::get_name).collect();
    assert_eq!(vec![first.get_name(), second.get_name()], names);
}

#[test]
fn testItReturnsOnlyHandlersMatchingMessageNamespace() {
    let first = HandlerDescriptor::new(CALLABLE, test_callable(), options(&[("alias", "one")]));
    let second = HandlerDescriptor::new(CALLABLE, test_callable(), options(&[("alias", "two")]));
    let locator = HandlersLocator::new(vec![
        (
            DUMMY_MESSAGE.replace("DummyMessage", "*"),
            vec![first.clone()],
        ),
        (
            DUMMY_MESSAGE.replace("Fixtures\\DummyMessage", "*"),
            vec![second.clone()],
        ),
    ]);
    let handlers = locator
        .get_handlers(&Envelope::new(dummy_message("Body"), vec![]))
        .unwrap();
    let names: Vec<String> = handlers.iter().map(HandlerDescriptor::get_name).collect();
    assert_eq!(vec![first.get_name(), second.get_name()], names);
}
