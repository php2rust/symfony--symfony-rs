//! Port of `DoctrineOpenTransactionLoggerMiddlewareTest`.
//!
//! Upstream: symfony/doctrine-bridge Tests/Messenger/DoctrineOpenTransactionLoggerMiddlewareTest.php

use std::collections::VecDeque;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use php2rs_rustfony_doctrine_bridge::messenger::DoctrineOpenTransactionLoggerMiddleware;
use psr_log::{Context, LogLevel, LoggerInterface};
use rstest::rstest;
use symfony_messenger::middleware::MiddlewareInterface;

use super::messenger_mocks::{
    MockConnection, MockEntityManager, MockRegistry, envelope, get_stack_mock,
};

/// The `AbstractLogger` of `setUp()`: the messages by level.
#[derive(Default)]
struct ArrayLogger {
    logs: Mutex<Vec<(LogLevel, String)>>,
}

impl LoggerInterface for ArrayLogger {
    fn log(&self, level: LogLevel, message: &str, _context: Context) {
        self.logs.lock().unwrap().push((level, message.to_owned()));
    }
}

#[rstest]
fn testMiddlewareLogsUnclosedTransaction() {
    let logger = Arc::new(ArrayLogger::default());
    let connection = Arc::new(MockConnection {
        nesting_levels: Mutex::new(VecDeque::from([0, 1])),
        ..MockConnection::default()
    });
    let entity_manager = MockEntityManager::with_connection(Arc::clone(&connection));
    let middleware = DoctrineOpenTransactionLoggerMiddleware::new(
        MockRegistry::of(entity_manager),
        None,
        Some(Arc::clone(&logger) as Arc<dyn LoggerInterface>),
    );

    let (stack, _next) = get_stack_mock();
    middleware.handle(envelope(), &stack).unwrap();

    assert_eq!(
        (
            logger.logs.lock().unwrap().clone(),
            connection.nesting_level_calls.load(Ordering::SeqCst)
        ),
        (
            vec![(
                LogLevel::Error,
                "A handler opened a transaction but did not close it.".to_owned()
            )],
            2
        )
    );
}
