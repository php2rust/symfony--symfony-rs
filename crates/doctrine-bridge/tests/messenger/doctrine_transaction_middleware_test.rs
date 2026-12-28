//! Port of `DoctrineTransactionMiddlewareTest`.
//!
//! Upstream: symfony/doctrine-bridge Tests/Messenger/DoctrineTransactionMiddlewareTest.php

use std::sync::Arc;
use std::sync::atomic::Ordering;

use php2rs_rustfony_doctrine_bridge::messenger::DoctrineTransactionMiddleware;
use rstest::rstest;
use symfony_messenger::middleware::MiddlewareInterface;

use super::messenger_mocks::{
    MockConnection, MockEntityManager, MockRegistry, NeverStack, envelope, get_stack_mock,
    get_throwing_stack_mock,
};

/// `setUp()` with `connection`: the middleware on the default manager.
fn middleware_with(connection: &Arc<MockConnection>) -> DoctrineTransactionMiddleware {
    let entity_manager = MockEntityManager::with_connection(Arc::clone(connection));
    DoctrineTransactionMiddleware::new(MockRegistry::of(entity_manager), None)
}

/// `$connection->expects(...)` of the transaction methods: `beginTransaction`,
/// `commit`, `isTransactionActive`, `rollBack`.
fn transaction_calls(connection: &MockConnection) -> [usize; 4] {
    [
        connection.begin_transaction_calls.load(Ordering::SeqCst),
        connection.commit_calls.load(Ordering::SeqCst),
        connection
            .is_transaction_active_calls
            .load(Ordering::SeqCst),
        connection.roll_back_calls.load(Ordering::SeqCst),
    ]
}

#[rstest]
fn testMiddlewareWrapsInTransactionAndFlushes() {
    let connection = Arc::new(MockConnection::default());
    let entity_manager = MockEntityManager::with_connection(Arc::clone(&connection));
    let middleware =
        DoctrineTransactionMiddleware::new(MockRegistry::of(Arc::clone(&entity_manager)), None);
    let (stack, next) = get_stack_mock();
    middleware.handle(envelope(), &stack).unwrap();
    assert_eq!(
        (
            transaction_calls(&connection),
            entity_manager.flush_calls.load(Ordering::SeqCst),
            next.calls()
        ),
        ([1, 1, 0, 0], 1, 1)
    );
}

#[rstest]
fn testTransactionIsRolledBackOnException() {
    let connection = Arc::new(MockConnection {
        transaction_active: true,
        ..MockConnection::default()
    });
    let error = middleware_with(&connection)
        .handle(envelope(), &get_throwing_stack_mock())
        .unwrap_err();
    assert_eq!(
        (
            error.is_a("RuntimeException"),
            error.message().to_string(),
            transaction_calls(&connection)
        ),
        (
            true,
            "Thrown from next middleware.".to_owned(),
            [1, 0, 1, 1]
        )
    );
}

#[rstest]
fn testExceptionInRollBackDoesNotHidePreviousException() {
    let connection = Arc::new(MockConnection {
        transaction_active: true,
        roll_back_error: Some("Thrown from rollBack."),
        ..MockConnection::default()
    });
    let exception = middleware_with(&connection)
        .handle(envelope(), &get_throwing_stack_mock())
        .unwrap_err();
    let previous = exception.previous();
    assert_eq!(
        (
            exception.is_a("RuntimeException"),
            exception.message().to_string(),
            previous.as_ref().map(|p| p.is_a("RuntimeException")),
            previous.as_ref().map(|p| p.message().to_string()),
            transaction_calls(&connection)
        ),
        (
            true,
            "Thrown from rollBack.".to_owned(),
            Some(true),
            Some("Thrown from next middleware.".to_owned()),
            [1, 0, 1, 1]
        )
    );
}

#[rstest]
fn testInvalidEntityManagerThrowsException() {
    let registry = MockRegistry::throwing();
    let middleware =
        DoctrineTransactionMiddleware::new(Arc::clone(&registry) as _, Some("unknown_manager"));
    let error = middleware.handle(envelope(), &NeverStack).unwrap_err();
    assert_eq!(
        (
            error.is_a(
                "Symfony\\Component\\Messenger\\Exception\\UnrecoverableMessageHandlingException"
            ),
            registry.get_manager_calls()
        ),
        (true, vec![Some("unknown_manager".to_owned())])
    );
}
