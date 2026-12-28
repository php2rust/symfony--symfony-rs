//! Port of Symfony\Component\Messenger\Bridge\Doctrine\Tests\Transport\DoctrineTransportFactoryTest.php.
//!
//! `assertEquals()` of two transports compares their connections: the
//! class, the configuration and the DBAL connection. The DBAL connections
//! of the PostgreSQL cases have notifications (`getNotify()`), as PHP's
//! PostgreSQL drivers do.
//!
//! Upstream: symfony/doctrine-messenger Tests/Transport/DoctrineTransportFactoryTest.php

use std::any::Any;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_rustfony_doctrine_messenger::transport::doctrine_transport_factory::NotifyOnIdleListener;
use php2rs_rustfony_doctrine_messenger::transport::{
    Connection, ConnectionInterface, ConnectionRegistry, DbalConnection, DoctrineTransport,
    DoctrineTransportFactory, PostgreSqlConnection,
};
use php2rust_doctrine_dbal::platforms::PostgreSQLPlatform;
use symfony_messenger::exception::Result;
use symfony_messenger::transport::TransportFactoryInterface;

use crate::support::{Expect, Mock, MockDbal, MockSerializer, lock, map};

const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\Messenger\\Exception\\TransportException";

/// A mock of `ConnectionRegistry`.
struct MockRegistry {
    mock: Mock,
    connection: Option<Arc<MockDbal>>,
}

impl MockRegistry {
    fn new(connection: Option<Arc<MockDbal>>) -> Self {
        Self {
            mock: Mock::new("ConnectionRegistry", |_| Value::Null),
            connection,
        }
    }
}

impl ConnectionRegistry for MockRegistry {
    fn get_connection(&self, name: &str) -> Result<Arc<dyn DbalConnection>> {
        self.mock.call("getConnection", &[Value::from(name)])?;
        Ok(Arc::clone(self.connection.as_ref().unwrap()) as Arc<dyn DbalConnection>)
    }
}

/// A mock of `PostgreSqlNotifyOnIdleListener`: its `addConnection()` calls.
#[derive(Default)]
struct MockListener {
    calls: Mutex<Vec<(String, Arc<PostgreSqlConnection>)>>,
}

impl NotifyOnIdleListener for MockListener {
    fn add_connection(&self, transport_name: &str, connection: Arc<PostgreSqlConnection>) {
        lock(&self.calls).push((transport_name.to_owned(), connection));
    }
}

fn serializer() -> Arc<MockSerializer> {
    Arc::new(MockSerializer::new())
}

/// A stub DBAL connection on a PostgreSQL platform.
fn postgre_sql_driver() -> Arc<MockDbal> {
    let mut driver = MockDbal::with_platform(Arc::new(PostgreSQLPlatform::new()));
    driver.supports_notify = true;
    driver.on("executeStatement", Expect::any().returns(1));
    Arc::new(driver)
}

fn create(
    factory: &DoctrineTransportFactory,
    options: Vec<(&str, Value)>,
) -> Result<Arc<dyn symfony_messenger::transport::TransportInterface>> {
    factory.create_transport("doctrine://default", &map(options), serializer())
}

/// The connection of a transport the factory created.
fn connection_of(
    transport: &Arc<dyn symfony_messenger::transport::TransportInterface>,
) -> Arc<dyn ConnectionInterface> {
    let transport = (transport.as_ref() as &dyn Any)
        .downcast_ref::<DoctrineTransport>()
        .expect("a DoctrineTransport");
    Arc::clone(transport.connection())
}

#[test]
fn testSupports() {
    let factory = DoctrineTransportFactory::new(Arc::new(MockRegistry::new(None)), None);

    assert!(factory.supports("doctrine://default", &PhpArray::new()));
    assert!(!factory.supports("amqp://localhost", &PhpArray::new()));
}

#[test]
fn testCreateTransport() {
    let driver = Arc::new(MockDbal::new());
    let registry = MockRegistry::new(Some(Arc::clone(&driver)));
    registry.mock.on("getConnection", Expect::once());

    let factory = DoctrineTransportFactory::new(Arc::new(registry), None);

    let transport = create(&factory, vec![]).unwrap();
    let connection = connection_of(&transport);
    let connection = (connection.as_ref() as &dyn Any)
        .downcast_ref::<Connection>()
        .expect("a Connection");

    let expected = Connection::new(
        PostgreSqlConnection::build_configuration("doctrine://default", &PhpArray::new()).unwrap(),
        Arc::clone(&driver) as Arc<dyn DbalConnection>,
    );
    assert_eq!(expected.get_configuration(), connection.get_configuration());
    assert!(std::ptr::addr_eq(
        Arc::as_ptr(connection.driver_connection()),
        Arc::as_ptr(&driver)
    ));
}

#[test]
fn testCreateTransportNotifyWithPostgreSQLPlatform() {
    let driver = postgre_sql_driver();
    let registry = MockRegistry::new(Some(Arc::clone(&driver)));
    registry.mock.on("getConnection", Expect::once());

    let factory = DoctrineTransportFactory::new(Arc::new(registry), None);

    let transport = create(&factory, vec![]).unwrap();
    let connection = connection_of(&transport);
    let connection = (connection.as_ref() as &dyn Any)
        .downcast_ref::<PostgreSqlConnection>()
        .expect("a PostgreSqlConnection");

    let expected = PostgreSqlConnection::new(
        PostgreSqlConnection::build_configuration("doctrine://default", &PhpArray::new()).unwrap(),
        Arc::clone(&driver) as Arc<dyn DbalConnection>,
    );
    assert_eq!(expected.get_configuration(), connection.get_configuration());
    assert!(std::ptr::addr_eq(
        Arc::as_ptr(connection.get_driver_connection()),
        Arc::as_ptr(&driver)
    ));
    assert!(!connection.is_listening());
}

#[test]
fn testCreateTransportMustThrowAnExceptionIfManagerIsNotFound() {
    let registry = MockRegistry::new(None);
    registry.mock.on(
        "getConnection",
        Expect::once().callback(|_| Err(Arc::new(Thrown::new("InvalidArgumentException", "", 0)))),
    );

    let factory = DoctrineTransportFactory::new(Arc::new(registry), None);
    let Err(e) = create(&factory, vec![]) else {
        panic!("createTransport() should throw");
    };
    assert!(e.is_a(TRANSPORT_EXCEPTION));
    assert!(
        e.message()
            .to_string()
            .contains("Could not find Doctrine connection from Messenger DSN.")
    );
}

#[test]
fn testCreateTransportRegistersConnectionWithListener() {
    let registry = MockRegistry::new(Some(postgre_sql_driver()));

    let listener = Arc::new(MockListener::default());

    let factory = DoctrineTransportFactory::new(
        Arc::new(registry),
        Some(Arc::clone(&listener) as Arc<dyn NotifyOnIdleListener>),
    );

    create(
        &factory,
        vec![("transport_name", Value::from("my_transport"))],
    )
    .unwrap();

    let calls = lock(&listener.calls);
    assert_eq!(1, calls.len());
    assert_eq!("my_transport", calls[0].0);
}

#[test]
fn testCreateTransportDoesNotRegisterWithoutTransportName() {
    let registry = MockRegistry::new(Some(postgre_sql_driver()));

    let listener = Arc::new(MockListener::default());

    let factory = DoctrineTransportFactory::new(
        Arc::new(registry),
        Some(Arc::clone(&listener) as Arc<dyn NotifyOnIdleListener>),
    );

    create(&factory, vec![]).unwrap();

    assert!(lock(&listener.calls).is_empty());
}

#[test]
fn testCreateTransportWorksWithoutListener() {
    let registry = MockRegistry::new(Some(postgre_sql_driver()));

    let factory = DoctrineTransportFactory::new(Arc::new(registry), None);

    let transport = create(
        &factory,
        vec![("transport_name", Value::from("my_transport"))],
    )
    .unwrap();
    assert!((transport.as_ref() as &dyn Any).is::<DoctrineTransport>());
}
