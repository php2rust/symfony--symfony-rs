//! Port of `DoctrinePingConnectionMiddlewareTest`.
//!
//! Upstream: symfony/doctrine-bridge Tests/Messenger/DoctrinePingConnectionMiddlewareTest.php

use std::collections::VecDeque;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use php2rs_rustfony_doctrine_bridge::messenger::DoctrinePingConnectionMiddleware;
use rstest::rstest;
use symfony_messenger::middleware::MiddlewareInterface;

use super::messenger_mocks::{
    MockConnection, MockEntityManager, MockRegistry, NeverStack, consumed_envelope, envelope,
    get_stack_mock,
};

/// `$this->entityManagerName`.
const ENTITY_MANAGER_NAME: &str = "default";

fn calls(connection: &MockConnection) -> (usize, usize) {
    (
        connection.execute_query_calls.load(Ordering::SeqCst),
        connection.close_calls.load(Ordering::SeqCst),
    )
}

#[rstest]
fn testMiddlewarePingOk() {
    let connection = Arc::new(MockConnection {
        query_results: Mutex::new(VecDeque::from([false])),
        ..MockConnection::connected()
    });
    let entity_manager = MockEntityManager::with_connection(Arc::clone(&connection));
    let middleware = DoctrinePingConnectionMiddleware::new(
        MockRegistry::of(entity_manager),
        Some(ENTITY_MANAGER_NAME),
    );

    let (stack, next) = get_stack_mock();
    middleware.handle(consumed_envelope(), &stack).unwrap();
    assert_eq!((calls(&connection), next.calls()), ((2, 1), 1));
}

#[rstest]
fn testMiddlewarePingResetEntityManager() {
    let connection = Arc::new(MockConnection::connected());
    let entity_manager = MockEntityManager::with_connection_open(Arc::clone(&connection), false);
    let registry = MockRegistry::of(Arc::clone(&entity_manager));
    let middleware = DoctrinePingConnectionMiddleware::new(
        Arc::clone(&registry) as _,
        Some(ENTITY_MANAGER_NAME),
    );

    let (stack, _next) = get_stack_mock();
    middleware.handle(consumed_envelope(), &stack).unwrap();
    assert_eq!(
        (
            entity_manager.is_open_calls.load(Ordering::SeqCst),
            registry.reset_manager_calls()
        ),
        (1, vec![Some(ENTITY_MANAGER_NAME.to_owned())])
    );
}

#[rstest]
fn testInvalidEntityManagerThrowsException() {
    let registry = MockRegistry::throwing();
    let middleware =
        DoctrinePingConnectionMiddleware::new(Arc::clone(&registry) as _, Some("unknown_manager"));
    let error = middleware.handle(envelope(), &NeverStack).unwrap_err();
    assert_eq!(
        (
            error.is_a(
                "Symfony\\Component\\Messenger\\Exception\\UnrecoverableMessageHandlingException"
            ),
            registry.get_manager_calls().len()
        ),
        (true, 1)
    );
}

#[rstest]
fn testMiddlewareNoPingInNonWorkerContext() {
    let connection = Arc::new(MockConnection::default());
    let entity_manager = MockEntityManager::with_connection(Arc::clone(&connection));
    let middleware = DoctrinePingConnectionMiddleware::new(
        MockRegistry::of(entity_manager),
        Some(ENTITY_MANAGER_NAME),
    );

    let (stack, next) = get_stack_mock();
    middleware.handle(envelope(), &stack).unwrap();
    assert_eq!((calls(&connection).1, next.calls()), (0, 1));
}

#[rstest]
fn testMiddlewarePingsAllConnectionsWhenEntityManagerNameIsNull() {
    let first_connection = MockConnection::expecting_one_ping();
    let second_connection = MockConnection::expecting_one_ping();
    let registry = MockRegistry::for_managers(vec![
        (
            "first",
            MockEntityManager::with_connection(Arc::clone(&first_connection)),
        ),
        (
            "second",
            MockEntityManager::with_connection(Arc::clone(&second_connection)),
        ),
    ]);
    let middleware = DoctrinePingConnectionMiddleware::new(registry, None);

    let (stack, next) = get_stack_mock();
    middleware.handle(consumed_envelope(), &stack).unwrap();
    assert_eq!(
        (
            calls(&first_connection).0,
            calls(&second_connection).0,
            next.calls()
        ),
        (1, 1, 1)
    );
}

#[rstest]
fn testMiddlewarePingsHealthyManagersWhenOneFailsInMultiEntityManagerMode() {
    let healthy = MockConnection::expecting_one_ping();
    let failing = Arc::new(MockConnection {
        query_always_fails: true,
        ..MockConnection::connected()
    });
    let registry = MockRegistry::for_managers(vec![
        (
            "broken",
            MockEntityManager::with_connection(Arc::clone(&failing)),
        ),
        (
            "healthy",
            MockEntityManager::with_connection(Arc::clone(&healthy)),
        ),
    ]);
    let middleware = DoctrinePingConnectionMiddleware::new(registry, None);

    let error = middleware
        .handle(consumed_envelope(), &NeverStack)
        .unwrap_err();
    assert_eq!(
        (
            error.is_a("Doctrine\\DBAL\\Exception"),
            calls(&failing),
            calls(&healthy).0
        ),
        (true, (2, 1), 1)
    );
}

#[rstest]
fn testMiddlewareSkipsPingWhenConnectionIsNotConnected() {
    let connection = Arc::new(MockConnection::default());
    let entity_manager = MockEntityManager::with_connection(Arc::clone(&connection));
    let middleware = DoctrinePingConnectionMiddleware::new(
        MockRegistry::of(entity_manager),
        Some(ENTITY_MANAGER_NAME),
    );

    let (stack, next) = get_stack_mock();
    middleware.handle(consumed_envelope(), &stack).unwrap();
    assert_eq!((calls(&connection), next.calls()), ((0, 0), 1));
}

#[rstest]
fn testMiddlewareResetsClosedManagersWhenEntityManagerNameIsNull() {
    let open = MockEntityManager::with_connection_open(MockConnection::expecting_one_ping(), true);
    let closed =
        MockEntityManager::with_connection_open(MockConnection::expecting_one_ping(), false);
    let registry = MockRegistry::for_managers(vec![
        ("open", Arc::clone(&open)),
        ("closed", Arc::clone(&closed)),
    ]);
    let middleware = DoctrinePingConnectionMiddleware::new(Arc::clone(&registry) as _, None);

    let (stack, _next) = get_stack_mock();
    middleware.handle(consumed_envelope(), &stack).unwrap();
    assert_eq!(
        (
            open.is_open_calls.load(Ordering::SeqCst),
            closed.is_open_calls.load(Ordering::SeqCst),
            calls(&open.connection).0,
            calls(&closed.connection).0,
            registry.reset_manager_calls()
        ),
        (1, 1, 1, 1, vec![Some("closed".to_owned())])
    );
}
