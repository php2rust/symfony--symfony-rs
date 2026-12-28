//! Port of `DoctrineDbalTransactionMiddlewareTest`.
//!
//! Upstream: symfony/doctrine-bridge Tests/Messenger/DoctrineDbalTransactionMiddlewareTest.php

use std::sync::Arc;
use std::sync::atomic::Ordering;

use php2rs_compatibility_tools::value::{Key, Value};
use php2rs_rustfony_doctrine_bridge::messenger::DoctrineDbalTransactionMiddleware;
use rstest::rstest;
use symfony_messenger::exception::{HandlerFailedException, WrappedExceptions, downcast, thrown};
use symfony_messenger::middleware::MiddlewareInterface;
use symfony_messenger::stamp::HandledStamp;

use super::messenger_mocks::{
    MockConnection, MockConnections, NeverStack, envelope, get_stack_mock, get_throwing_stack_mock,
    get_throwing_stack_mock_of,
};

/// `setUp()`: the middleware on `connection`.
fn middleware_with(connection: &Arc<MockConnection>) -> DoctrineDbalTransactionMiddleware {
    DoctrineDbalTransactionMiddleware::new(MockConnections::of(connection), None)
}

/// `isTransactionActive()` gives `true`.
fn active_connection(roll_back_error: Option<&'static str>) -> Arc<MockConnection> {
    Arc::new(MockConnection {
        transaction_active: true,
        roll_back_error,
        ..MockConnection::default()
    })
}

/// The calls of `beginTransaction()`, `commit()`, `isTransactionActive()`
/// and `rollBack()`.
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
fn testMiddlewareWrapsInTransaction() {
    let connection = Arc::new(MockConnection::default());
    let (stack, next) = get_stack_mock();

    middleware_with(&connection)
        .handle(envelope(), &stack)
        .unwrap();

    assert_eq!(
        ([1, 1, 0, 0], 1),
        (transaction_calls(&connection), next.calls())
    );
}

#[rstest]
fn testTransactionIsRolledBackOnException() {
    let connection = active_connection(None);

    let error = middleware_with(&connection)
        .handle(envelope(), &get_throwing_stack_mock())
        .unwrap_err();

    assert_eq!(
        (
            true,
            "Thrown from next middleware.".to_owned(),
            [1, 0, 1, 1]
        ),
        (
            error.is_a("RuntimeException"),
            error.message().to_string(),
            transaction_calls(&connection)
        )
    );
}

#[rstest]
fn testExceptionInRollBackDoesNotHidePreviousException() {
    let connection = active_connection(Some("Thrown from rollBack."));

    let exception = middleware_with(&connection)
        .handle(envelope(), &get_throwing_stack_mock())
        .unwrap_err();

    let previous = exception.previous().expect("a previous exception");
    assert_eq!(
        (
            true,
            "Thrown from rollBack.".to_owned(),
            true,
            "Thrown from next middleware.".to_owned(),
            [1, 0, 1, 1]
        ),
        (
            exception.is_a("RuntimeException"),
            exception.message().to_string(),
            previous.is_a("RuntimeException"),
            previous.message().to_string(),
            transaction_calls(&connection)
        )
    );
}

#[rstest]
fn testHandledStampsAreRemovedOnHandlerFailure() {
    let connection = active_connection(None);
    let stamp = HandledStamp::new(Value::from("done"), "first_handler");
    let envelope = envelope().with_stamp(stamp);
    let wrapped = thrown("RuntimeException", "Thrown from a handler.");
    let failure = HandlerFailedException::new(
        envelope.clone(),
        vec![(Key::from("second_handler"), Arc::clone(&wrapped))],
    );

    let error = middleware_with(&connection)
        .handle(
            envelope,
            &get_throwing_stack_mock_of(failure.into_throwable()),
        )
        .unwrap_err();

    let exception = downcast::<HandlerFailedException>(&error).expect("HandlerFailedException");
    let [(name, inner)] = exception.exceptions() else {
        panic!("one wrapped exception");
    };
    assert_eq!(
        (0, &Key::from("second_handler"), true, [1, 0, 1, 1]),
        (
            exception.get_envelope().all_of(HandledStamp::CLASS).len(),
            name,
            Arc::ptr_eq(&wrapped, inner),
            transaction_calls(&connection)
        )
    );
}

#[rstest]
fn testUnknownConnectionThrowsUnrecoverableException() {
    let registry = MockConnections::throwing("");

    let error = DoctrineDbalTransactionMiddleware::new(
        Arc::clone(&registry) as _,
        Some("unknown_connection"),
    )
    .handle(envelope(), &NeverStack)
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
