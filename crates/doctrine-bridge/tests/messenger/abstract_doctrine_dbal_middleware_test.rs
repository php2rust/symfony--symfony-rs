//! Port of `AbstractDoctrineDbalMiddlewareTest`.
//!
//! Upstream: symfony/doctrine-bridge Tests/Messenger/AbstractDoctrineDbalMiddlewareTest.php

use std::sync::Arc;

use php2rs_rustfony_doctrine_bridge::messenger::{
    AbstractDoctrineDbalMiddleware, DbalConnections, MessengerConnection,
};
use rstest::rstest;
use symfony_messenger::exception::Result;

use super::messenger_mocks::{MockConnection, MockConnections};

const UNRECOVERABLE: &str =
    "Symfony\\Component\\Messenger\\Exception\\UnrecoverableMessageHandlingException";
const MISSING: &str = "Doctrine default Connection named \"foo\" does not exist.";

/// `DummyDbalMiddleware`.
struct DummyDbalMiddleware(Arc<MockConnections>);

impl AbstractDoctrineDbalMiddleware for DummyDbalMiddleware {
    fn connection_registry(&self) -> &dyn DbalConnections {
        self.0.as_ref()
    }
}

impl DummyDbalMiddleware {
    fn connection(&self, name: Option<&str>) -> Result<Arc<dyn MessengerConnection>> {
        self.get_connection(name)
    }

    fn connections(&self, names: &[&str]) -> Result<Vec<(String, Arc<dyn MessengerConnection>)>> {
        let names: Vec<String> = names.iter().map(ToString::to_string).collect();
        self.get_connections(&names)
    }
}

/// `assertSame($expected, $actual)`.
fn is_same(expected: &Arc<MockConnection>, actual: &Arc<dyn MessengerConnection>) -> bool {
    std::ptr::addr_eq(Arc::as_ptr(expected), Arc::as_ptr(actual))
}

/// The class check and the message of the exception.
fn assert_unrecoverable<T>(expected: &str, result: Result<T>) {
    let Err(error) = result else {
        panic!("an exception");
    };
    assert_eq!(
        (true, expected.to_owned()),
        (error.is_a(UNRECOVERABLE), error.message().to_string())
    );
}

#[rstest]
fn testGetDefaultConnection() {
    let default = Arc::new(MockConnection::default());
    let registry = MockConnections::of(&default);

    let connection = DummyDbalMiddleware(Arc::clone(&registry))
        .connection(None)
        .unwrap();

    assert!(is_same(&default, &connection));
    assert_eq!(vec![None], registry.calls());
}

#[rstest]
fn testGetNamedConnection() {
    let foo = Arc::new(MockConnection::default());
    let registry = MockConnections::of(&foo);

    let connection = DummyDbalMiddleware(Arc::clone(&registry))
        .connection(Some("foo"))
        .unwrap();

    assert!(is_same(&foo, &connection));
    assert_eq!(vec![Some("foo".to_owned())], registry.calls());
}

#[rstest]
fn testGetMissingConnection() {
    let middleware = DummyDbalMiddleware(MockConnections::throwing(MISSING));

    assert_unrecoverable(MISSING, middleware.connection(Some("foo")));
}

/// `getConnection()` gives `new \stdClass()`.
fn invalid() -> DummyDbalMiddleware {
    DummyDbalMiddleware(Arc::new(MockConnections {
        any: Some(None),
        ..MockConnections::default()
    }))
}

#[rstest]
fn testGetInvalidConnection() {
    assert_unrecoverable(
        "Expected \"foo\" to be a DBAL connection, but got a \"stdClass\".",
        invalid().connection(Some("foo")),
    );
}

#[rstest]
fn testGetInvalidDefaultConnection() {
    assert_unrecoverable(
        "Expected \"default\" to be a DBAL connection, but got a \"stdClass\".",
        invalid().connection(None),
    );
}

#[rstest]
fn testGetAllConnectionsSkipsNonDbalOnes() {
    let foo = Arc::new(MockConnection::default());
    let bar = Arc::new(MockConnection::default());
    let registry = MockConnections::map(
        &[
            ("foo", Some(Arc::clone(&foo))),
            ("bar", Some(Arc::clone(&bar))),
            ("baz", None),
        ],
        true,
    );

    let connections = DummyDbalMiddleware(registry).connections(&[]).unwrap();

    let [(first, a), (second, b)] = connections.as_slice() else {
        panic!("two connections");
    };
    assert_eq!(
        ("foo", true, "bar", true),
        (
            first.as_str(),
            is_same(&foo, a),
            second.as_str(),
            is_same(&bar, b)
        )
    );
}

#[rstest]
fn testGetNamedConnections() {
    let foo = Arc::new(MockConnection::default());

    let connections = DummyDbalMiddleware(MockConnections::of(&foo))
        .connections(&["foo"])
        .unwrap();

    let [(name, connection)] = connections.as_slice() else {
        panic!("one connection");
    };
    assert_eq!(("foo", true), (name.as_str(), is_same(&foo, connection)));
}

#[rstest]
fn testGetMissingNamedConnection() {
    let middleware = DummyDbalMiddleware(MockConnections::throwing(MISSING));

    assert_unrecoverable(MISSING, middleware.connections(&["foo"]));
}

#[rstest]
fn testGetInvalidNamedConnection() {
    assert_unrecoverable(
        "Expected \"foo\" to be a DBAL connection, but got a \"stdClass\".",
        invalid().connections(&["foo"]),
    );
}
