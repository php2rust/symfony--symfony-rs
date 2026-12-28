//! Port of `DoctrineCloseConnectionMiddlewareTest`.
//!
//! Upstream: symfony/doctrine-bridge Tests/Messenger/DoctrineCloseConnectionMiddlewareTest.php

use std::sync::Arc;
use std::sync::atomic::Ordering;

use php2rs_rustfony_doctrine_bridge::messenger::DoctrineCloseConnectionMiddleware;
use rstest::{fixture, rstest};
use symfony_messenger::middleware::MiddlewareInterface;

use super::messenger_mocks::{
    MockConnection, MockEntityManager, MockRegistry, NeverStack, consumed_envelope, envelope,
    get_stack_mock,
};

/// `setUp()`: the connection, and the middleware for manager `default`.
struct SetUp {
    connection: Arc<MockConnection>,
    middleware: DoctrineCloseConnectionMiddleware,
}

#[fixture]
fn set_up() -> SetUp {
    let connection = Arc::new(MockConnection::default());
    let entity_manager = MockEntityManager::with_connection(Arc::clone(&connection));
    let middleware =
        DoctrineCloseConnectionMiddleware::new(MockRegistry::of(entity_manager), Some("default"));
    SetUp {
        connection,
        middleware,
    }
}

#[rstest]
fn testMiddlewareCloseConnection(set_up: SetUp) {
    let (stack, next) = get_stack_mock();
    set_up
        .middleware
        .handle(consumed_envelope(), &stack)
        .unwrap();
    assert_eq!(
        (
            set_up.connection.close_calls.load(Ordering::SeqCst),
            next.calls()
        ),
        (1, 1)
    );
}

#[rstest]
fn testInvalidEntityManagerThrowsException() {
    let registry = MockRegistry::throwing();
    let middleware =
        DoctrineCloseConnectionMiddleware::new(Arc::clone(&registry) as _, Some("unknown_manager"));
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

#[rstest]
fn testMiddlewareNotCloseInNonWorkerContext(set_up: SetUp) {
    let (stack, next) = get_stack_mock();
    set_up.middleware.handle(envelope(), &stack).unwrap();
    assert_eq!(
        (
            set_up.connection.close_calls.load(Ordering::SeqCst),
            next.calls()
        ),
        (0, 1)
    );
}
