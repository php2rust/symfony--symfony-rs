//! Upstream: symfony/messenger Tests/Middleware/LoggingMiddlewareTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{Value, clock};
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::exception::{Result, thrown};
use php2rs_rustfony_messenger::middleware::{
    LoggingMiddleware, MemoryResolver, Middleware, MiddlewareInterface as _, SendMessageMiddleware,
    StackInterface, StackMiddleware,
};
use php2rs_rustfony_messenger::transport::sender::{SenderInterface, SendersLocatorInterface};
use psr_log::{ContextValue, LogLevel};
use rstest::rstest;
use symfony_clock::MockClock;

use crate::support::{
    CallbackMiddleware, DUMMY_MESSAGE, MockSender, RecordingLogger, dummy_message,
    logged_exception, throwing_stack,
};

/// `createMemoryResolver($memoryUsageDelta)`.
fn memory_resolver(memory_usage_delta: i64) -> MemoryResolver {
    let index = AtomicUsize::new(0);
    Arc::new(move || [0, memory_usage_delta][index.fetch_add(1, Ordering::SeqCst)])
}

/// `new StackMiddleware(new \ArrayIterator([null, ...$middlewares]))`.
fn stack(middlewares: Vec<Middleware>) -> StackMiddleware {
    // `new StackMiddleware(new \ArrayIterator([null, ...$middlewares]))`
    StackMiddleware::new(Some(Box::new(middlewares.into_iter())))
}

fn hello() -> Envelope {
    Envelope::new(dummy_message("Hello"), vec![])
}

/// Checks that the only record is `message`, with this duration and memory.
fn assert_logged(
    logger: &RecordingLogger,
    level: LogLevel,
    message: &str,
    duration: i64,
    memory: i64,
) {
    let records = logger.records();
    assert_eq!(1, records.len());
    let (logged_level, logged_message, context) = &records[0];
    assert_eq!((level, message), (*logged_level, logged_message.as_str()));
    let values: Vec<(&str, Value)> = context
        .iter()
        .filter_map(|(key, value)| match value {
            ContextValue::Exception(_) => None,
            ContextValue::Value(value) => Some((key.as_str(), value.clone())),
            ContextValue::String(value) => Some((key.as_str(), Value::from(value.as_str()))),
        })
        .collect();
    assert_eq!(
        vec![
            ("class", Value::from(DUMMY_MESSAGE)),
            ("duration_ms", Value::Int(duration)),
            ("memory_usage", Value::Int(memory)),
        ],
        values
    );
}

#[rstest]
#[case::stack_is_empty(&[], 0, 0)]
#[case::one_middleware_in_stack(&[1.0], 1000, 1024)]
#[case::more_than_one_middleware_in_stack(&[1.0, 2.0], 3000, 2048)]
fn testHandle(
    #[case] durations_in_seconds: &[f64],
    #[case] duration_in_milliseconds: i64,
    #[case] memory_usage_delta: i64,
) {
    let mock_clock = Arc::new(MockClock::new("now", None).unwrap());
    let logger = Arc::new(RecordingLogger::default());
    let next_middlewares = durations_in_seconds
        .iter()
        .map(|&seconds| {
            let mock_clock = Arc::clone(&mock_clock);
            CallbackMiddleware::new(move |envelope, stack| {
                mock_clock.sleep(seconds).unwrap();
                stack.next().handle(envelope, stack)
            }) as Middleware
        })
        .collect();

    LoggingMiddleware::new(
        Arc::clone(&logger) as _,
        Some(mock_clock),
        Some(memory_resolver(memory_usage_delta)),
    )
    .handle(hello(), &stack(next_middlewares))
    .unwrap();

    assert_logged(
        &logger,
        LogLevel::Info,
        "\"{class}\" message successfully handled.",
        duration_in_milliseconds,
        memory_usage_delta,
    );
}

#[test]
fn testHandleMeasuresTheDurationWithoutAClock() {
    let _clock = clock::mock(1_577_836_800);
    let logger = Arc::new(RecordingLogger::default());
    let next_middleware = CallbackMiddleware::new(|envelope, stack: &dyn StackInterface| {
        clock::sleep(2);
        stack.next().handle(envelope, stack)
    });

    LoggingMiddleware::new(Arc::clone(&logger) as _, None, Some(memory_resolver(0)))
        .handle(hello(), &stack(vec![next_middleware]))
        .unwrap();

    assert_logged(
        &logger,
        LogLevel::Info,
        "\"{class}\" message successfully handled.",
        2000,
        0,
    );
}

/// A locator that gives `async`.
struct AsyncLocator(Arc<MockSender>);

impl SendersLocatorInterface for AsyncLocator {
    fn get_senders(&self, _envelope: &Envelope) -> Result<Vec<(String, Arc<dyn SenderInterface>)>> {
        Ok(vec![("async".to_owned(), Arc::clone(&self.0) as _)])
    }
}

#[test]
fn testHandleWhenTheMessageIsOnlySentToATransport() {
    let mock_clock = Arc::new(MockClock::new("now", None).unwrap());
    let sender = Arc::new(MockSender::default());
    let logger = Arc::new(RecordingLogger::default());
    let locator = Arc::new(AsyncLocator(Arc::clone(&sender)));

    LoggingMiddleware::new(
        Arc::clone(&logger) as _,
        Some(mock_clock),
        Some(memory_resolver(0)),
    )
    .handle(
        hello(),
        &stack(vec![Arc::new(SendMessageMiddleware::new(
            locator, None, true,
        ))]),
    )
    .unwrap();

    assert_eq!(1, sender.sent().len());
    assert_logged(
        &logger,
        LogLevel::Info,
        "\"{class}\" message sent to transport.",
        0,
        0,
    );
}

#[test]
fn testHandleWithException() {
    let mock_clock = Arc::new(MockClock::new("now", None).unwrap());
    let exception = thrown("RuntimeException", "Thrown from next middleware.");
    let logger = Arc::new(RecordingLogger::default());

    let error = LoggingMiddleware::new(
        Arc::clone(&logger) as _,
        Some(mock_clock),
        Some(memory_resolver(0)),
    )
    .handle(hello(), &throwing_stack(&exception))
    .unwrap_err();

    assert!(Arc::ptr_eq(&exception, &error));
    assert_logged(
        &logger,
        LogLevel::Error,
        "Unable to handle \"{class}\" message.",
        0,
        0,
    );
    let (_, _, context) = &logger.records()[0];
    assert!(Arc::ptr_eq(&exception, &logged_exception(context)));
}
