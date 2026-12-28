//! Port of `DoctrineDbalPingConnectionMiddlewareTest`.
//!
//! Upstream: symfony/doctrine-bridge Tests/Messenger/DoctrineDbalPingConnectionMiddlewareTest.php

use std::collections::VecDeque;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use php2rs_rustfony_doctrine_bridge::messenger::DoctrineDbalPingConnectionMiddleware;
use rstest::rstest;
use symfony_messenger::middleware::MiddlewareInterface;

use super::messenger_mocks::{
    MockConnection, MockConnections, NeverStack, consumed_envelope, envelope, get_stack_mock,
};

/// The calls of `executeQuery()` and `close()`.
fn calls(connection: &MockConnection) -> (usize, usize) {
    (
        connection.execute_query_calls.load(Ordering::SeqCst),
        connection.close_calls.load(Ordering::SeqCst),
    )
}

#[rstest]
fn testMiddlewareReconnectsWhenPingFails() {
    let connection = Arc::new(MockConnection {
        query_results: Mutex::new(VecDeque::from([false])),
        ..MockConnection::connected()
    });
    let (stack, next) = get_stack_mock();

    DoctrineDbalPingConnectionMiddleware::new(MockConnections::of(&connection), &["default"])
        .handle(consumed_envelope(), &stack)
        .unwrap();

    assert_eq!(((2, 1), 1), (calls(&connection), next.calls()));
}

#[rstest]
fn testMiddlewarePingsEveryConnectionWhenPassedNoName() {
    let foo = MockConnection::expecting_one_ping();
    let bar = MockConnection::expecting_one_ping();
    let registry = MockConnections::map(
        &[
            ("foo", Some(Arc::clone(&foo))),
            ("bar", Some(Arc::clone(&bar))),
        ],
        true,
    );
    let (stack, next) = get_stack_mock();

    DoctrineDbalPingConnectionMiddleware::new(registry, &[])
        .handle(consumed_envelope(), &stack)
        .unwrap();

    assert_eq!((1, 1, 1), (calls(&foo).0, calls(&bar).0, next.calls()));
}

#[rstest]
fn testMiddlewarePingsHealthyConnectionsWhenAnotherOneFails() {
    let failing = Arc::new(MockConnection {
        query_always_fails: true,
        ..MockConnection::connected()
    });
    let healthy = MockConnection::expecting_one_ping();
    let registry = MockConnections::map(
        &[
            ("broken", Some(Arc::clone(&failing))),
            ("healthy", Some(Arc::clone(&healthy))),
        ],
        false,
    );

    let error = DoctrineDbalPingConnectionMiddleware::new(registry, &["broken", "healthy"])
        .handle(consumed_envelope(), &NeverStack)
        .unwrap_err();

    assert_eq!(
        (true, (2, 1), 1),
        (
            error.is_a("Doctrine\\DBAL\\Exception"),
            calls(&failing),
            calls(&healthy).0
        )
    );
}

#[rstest]
fn testMiddlewareSkipsPingWhenConnectionIsNotConnected() {
    let connection = Arc::new(MockConnection::default());
    let (stack, next) = get_stack_mock();

    DoctrineDbalPingConnectionMiddleware::new(MockConnections::of(&connection), &["default"])
        .handle(consumed_envelope(), &stack)
        .unwrap();

    assert_eq!(((0, 0), 1), (calls(&connection), next.calls()));
}

#[rstest]
fn testMiddlewareDoesntPingInNonWorkerContext() {
    let connection = Arc::new(MockConnection::connected());
    let (stack, next) = get_stack_mock();

    DoctrineDbalPingConnectionMiddleware::new(MockConnections::of(&connection), &["default"])
        .handle(envelope(), &stack)
        .unwrap();

    assert_eq!(((0, 0), 1), (calls(&connection), next.calls()));
}

#[rstest]
fn testUnknownConnectionThrowsUnrecoverableException() {
    let registry = MockConnections::throwing("");

    let error = DoctrineDbalPingConnectionMiddleware::new(
        Arc::clone(&registry) as _,
        &["unknown_connection"],
    )
    .handle(consumed_envelope(), &NeverStack)
    .unwrap_err();

    assert_eq!(
        (true, vec![Some("unknown_connection".to_owned())]),
        (
            error.is_a(
                "Symfony\\Component\\Messenger\\Exception\\UnrecoverableMessageHandlingException"
            ),
            registry.calls()
        )
    );
}
