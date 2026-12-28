//! Port of `DoctrineDbalOpenTransactionLoggerMiddlewareTest`.
//!
//! Upstream: symfony/doctrine-bridge Tests/Messenger/DoctrineDbalOpenTransactionLoggerMiddlewareTest.php

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_doctrine_bridge::messenger::DoctrineDbalOpenTransactionLoggerMiddleware;
use psr_log::{Context, ContextValue, LogLevel, LoggerInterface};
use rstest::rstest;
use symfony_messenger::Envelope;
use symfony_messenger::exception::Result;
use symfony_messenger::middleware::{
    Middleware, MiddlewareInterface, StackInterface, StackMiddleware,
};

use super::messenger_mocks::{MockConnection, MockConnections, envelope, get_stack_mock};

/// The `AbstractLogger` of `setUp()`: the messages, with level and context.
#[derive(Default)]
struct ArrayLogger {
    logs: Mutex<Vec<(LogLevel, String, Context)>>,
}

impl LoggerInterface for ArrayLogger {
    fn log(&self, level: LogLevel, message: &str, context: Context) {
        self.logs
            .lock()
            .unwrap()
            .push((level, message.to_owned(), context));
    }
}

/// `getTransactionNestingLevel()` gives `before`, then `after`.
fn connection(before: i64, after: i64) -> Arc<MockConnection> {
    Arc::new(MockConnection {
        nesting_levels: Mutex::new(VecDeque::from([before, after])),
        ..MockConnection::default()
    })
}

fn level_calls(connection: &MockConnection) -> usize {
    connection.nesting_level_calls.load(Ordering::SeqCst)
}

fn middleware(
    registry: Arc<MockConnections>,
    logger: &Arc<ArrayLogger>,
    names: &[&str],
) -> DoctrineDbalOpenTransactionLoggerMiddleware {
    DoctrineDbalOpenTransactionLoggerMiddleware::new(
        registry,
        Some(Arc::clone(logger) as Arc<dyn LoggerInterface>),
        names,
    )
}

#[rstest]
fn testMiddlewareLogsUnclosedTransactions() {
    let logger = Arc::new(ArrayLogger::default());
    let registry = MockConnections::map(
        &[
            ("foo", Some(connection(0, 1))),
            ("bar", Some(connection(0, 2))),
            ("baz", Some(connection(0, 0))),
        ],
        false,
    );
    let envelope = envelope();
    let message = Value::Object(Arc::clone(envelope.get_message()));
    let (stack, _next) = get_stack_mock();

    middleware(registry, &logger, &["foo", "bar", "baz"])
        .handle(envelope, &stack)
        .unwrap();

    let logs = logger.logs.lock().unwrap();
    let [(level, text, context)] = logs.as_slice() else {
        panic!("one log");
    };
    assert_eq!(
        (
            LogLevel::Error,
            "A handler opened a transaction but did not close it."
        ),
        (*level, text.as_str())
    );
    let context: PhpArray = context
        .iter()
        .map(|(name, value)| {
            let ContextValue::Value(value) = value else {
                panic!("a value");
            };
            (Key::from(name.as_str()), value.clone())
        })
        .collect();
    let expected = php_array!["connections" => php_array!["foo", "bar"], "message" => message];
    assert!(Value::Array(context).identical(&Value::Array(expected)));
}

#[rstest]
fn testMiddlewareChecksEveryConnectionWhenPassedNoName() {
    let logger = Arc::new(ArrayLogger::default());
    let (foo, bar) = (connection(0, 0), connection(0, 0));
    let registry = MockConnections::map(
        &[
            ("foo", Some(Arc::clone(&foo))),
            ("bar", Some(Arc::clone(&bar))),
        ],
        true,
    );
    let (stack, next) = get_stack_mock();

    middleware(registry, &logger, &[])
        .handle(envelope(), &stack)
        .unwrap();

    assert_eq!(
        (2, 2, 1),
        (level_calls(&foo), level_calls(&bar), next.calls())
    );
}

#[rstest]
fn testMiddlewareLogsNothingIfNoTransactionIsLeftOpen() {
    let logger = Arc::new(ArrayLogger::default());
    let registry = MockConnections::of(&connection(0, 0));
    let (stack, _next) = get_stack_mock();

    middleware(registry, &logger, &["default"])
        .handle(envelope(), &stack)
        .unwrap();

    assert_eq!(0, logger.logs.lock().unwrap().len());
}

/// The handler: dispatches the message through the middleware again.
struct NestedHandler {
    middleware: Arc<DoctrineDbalOpenTransactionLoggerMiddleware>,
    calls: AtomicUsize,
}

impl MiddlewareInterface for NestedHandler {
    fn handle(&self, envelope: Envelope, _stack: &dyn StackInterface) -> Result<Envelope> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.middleware
            .handle(envelope, &StackMiddleware::new(None))
    }
}

#[rstest]
fn testMiddlewareLogsOnceWhenAMessageIsDispatchedFromAHandler() {
    let logger = Arc::new(ArrayLogger::default());
    let connection = connection(0, 1);
    let registry = MockConnections::of(&connection);
    let middleware = Arc::new(middleware(registry, &logger, &["default"]));
    let handler = Arc::new(NestedHandler {
        middleware: Arc::clone(&middleware),
        calls: AtomicUsize::new(0),
    });

    middleware
        .handle(
            envelope(),
            &StackMiddleware::of(Arc::clone(&handler) as Middleware),
        )
        .unwrap();

    assert_eq!(
        (1, 2, 1),
        (
            logger.logs.lock().unwrap().len(),
            level_calls(&connection),
            handler.calls.load(Ordering::SeqCst)
        )
    );
}
