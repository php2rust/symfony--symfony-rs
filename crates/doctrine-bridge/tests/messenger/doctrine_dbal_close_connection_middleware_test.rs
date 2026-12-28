//! Port of `DoctrineDbalCloseConnectionMiddlewareTest`.
//!
//! Upstream: symfony/doctrine-bridge Tests/Messenger/DoctrineDbalCloseConnectionMiddlewareTest.php

use std::sync::Arc;
use std::sync::atomic::Ordering;

use php2rs_rustfony_doctrine_bridge::messenger::DoctrineDbalCloseConnectionMiddleware;
use rstest::rstest;
use symfony_messenger::middleware::{AddBusNameStampMiddleware, Middleware, MiddlewareInterface};
use symfony_messenger::{MessageBus, MessageBusInterface};

use super::messenger_mocks::{
    MockConnection, MockConnections, consumed_envelope, envelope, get_stack_mock,
};

fn closes(connection: &MockConnection) -> usize {
    connection.close_calls.load(Ordering::SeqCst)
}

#[rstest]
fn testMiddlewareClosesConnections() {
    let foo = Arc::new(MockConnection::default());
    let bar = Arc::new(MockConnection::default());
    let registry = MockConnections::map(
        &[
            ("foo", Some(Arc::clone(&foo))),
            ("bar", Some(Arc::clone(&bar))),
        ],
        false,
    );
    let (stack, next) = get_stack_mock();

    DoctrineDbalCloseConnectionMiddleware::new(registry, &["foo", "bar"])
        .handle(consumed_envelope(), &stack)
        .unwrap();

    assert_eq!((1, 1, 1), (closes(&foo), closes(&bar), next.calls()));
}

/// The string and the list of one name are the same in Rust.
#[rstest]
#[case("foo")]
#[case("foo")]
fn testMiddlewareDoesntCloseConnectionsInNonWorkerContext(#[case] name: &str) {
    let connection = Arc::new(MockConnection::default());
    let (stack, next) = get_stack_mock();

    DoctrineDbalCloseConnectionMiddleware::new(MockConnections::of(&connection), &[name])
        .handle(envelope(), &stack)
        .unwrap();

    assert_eq!((0, 1), (closes(&connection), next.calls()));
}

#[rstest]
fn testMiddlewareClosesAllConnectionsWhenUsedInABus() {
    let connection = Arc::new(MockConnection::default());
    let registry = MockConnections::map(&[("default", Some(Arc::clone(&connection)))], true);
    let bus = MessageBus::new(vec![
        Arc::new(AddBusNameStampMiddleware::new("bus")) as Middleware,
        Arc::new(DoctrineDbalCloseConnectionMiddleware::new(registry, &[])) as Middleware,
    ]);

    bus.dispatch(Arc::new(consumed_envelope()), Vec::new())
        .unwrap();

    assert_eq!(1, closes(&connection));
}
