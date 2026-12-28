//! Port of Symfony\Component\Messenger\Bridge\MongoDb\Tests\Transport\MongoDbTransportFactoryTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mongodb-messenger Tests/Transport/MongoDbTransportFactoryTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_mongodb_messenger::transport::{MongoDbTransport, MongoDbTransportFactory};
use symfony_clock::{MockClock, PsrClockInterface};
use symfony_messenger::transport::TransportFactoryInterface;

use crate::support::StubSerializer;

#[test]
fn testSupports() {
    let factory = MongoDbTransportFactory::default();
    let supports = |dsn: &str| factory.supports(dsn, &PhpArray::new());

    assert!(supports("mongodb://localhost:27017/db"));
    assert!(supports("mongodb+srv://cluster.example.com/db"));
    assert!(!supports("doctrine://default"));
    assert!(!supports("redis://localhost"));
}

#[test]
fn testCreateTransport() {
    let options = std::iter::once(("transport_name", Value::from("mongo"))).collect();
    let transport = MongoDbTransportFactory::default()
        .create_transport(
            "mongodb://localhost:27017/db",
            &options,
            StubSerializer::unused(),
        )
        .unwrap();

    assert_eq!(MongoDbTransport::CLASS, transport.class());
}

#[test]
fn testCreateTransportPassesTheClockToTheConnection() {
    let clock: Arc<dyn PsrClockInterface> = Arc::new(MockClock::new("now", None).unwrap());
    let connection = MongoDbTransportFactory::new(Some(Arc::clone(&clock)))
        .create_connection("mongodb://localhost:27017/db", &PhpArray::new())
        .unwrap();

    assert!(Arc::ptr_eq(&clock, connection.get_clock().unwrap()));
}
