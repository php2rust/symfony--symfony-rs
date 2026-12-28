//! AbstractAdapterCreateAdapterTest.php at symfony/cache.
//!
//! Upstream: symfony/cache Tests/Adapter/AbstractAdapterCreateAdapterTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_cache::DefaultMarshaller;
use php2rs_rustfony_cache::connection::{Connection, create_adapter, create_connection};
use php2rs_rustfony_cache::exception::{Exception, Kind};

fn class_of(connection: Connection) -> String {
    create_adapter(connection, b"", 0, None)
        .unwrap()
        .debug_type()
}

#[test]
fn testCreateAdapterFromRedisConnection() {
    let connection = create_connection("redis://localhost", &php_array!["lazy" => true]).unwrap();

    assert_eq!(
        "Symfony\\Component\\Cache\\Adapter\\RedisAdapter",
        class_of(connection)
    );
}

#[test]
fn testCreateAdapterFromMemcachedConnection() {
    let connection = create_connection("memcached://localhost", &PhpArray::new()).unwrap();

    assert_eq!(
        "Symfony\\Component\\Cache\\Adapter\\MemcachedAdapter",
        class_of(connection)
    );
}

#[test]
fn testCreateAdapterFromPdoConnection() {
    let connection = create_connection("sqlite::memory:", &PhpArray::new()).unwrap();

    assert_eq!(
        "Symfony\\Component\\Cache\\Adapter\\PdoAdapter",
        class_of(connection)
    );
}

#[test]
fn testCreateAdapterPassesTheMarshallerThrough() {
    let adapter = create_adapter(
        Connection::Other(Value::from("sqlite::memory:")),
        b"ns",
        0,
        Some(Arc::new(DefaultMarshaller::default())),
    )
    .unwrap();

    assert_eq!(
        "Symfony\\Component\\Cache\\Adapter\\PdoAdapter",
        adapter.debug_type()
    );
}

/// The message of the `InvalidArgumentException` for `connection`.
fn refused(connection: Value) -> String {
    let Err(error) = create_adapter(Connection::Other(connection), b"", 0, None) else {
        panic!("a pool");
    };
    let e = Exception::of(&*error).expect("a cache exception");
    assert_eq!(Kind::InvalidArgument, e.kind);
    e.message.clone()
}

#[test]
fn testCreateAdapterThrowsOnAStringThatIsNotAPdoDsn() {
    assert_eq!(
        "Unsupported connection: \"string\".",
        refused(Value::from("redis://localhost"))
    );
}

#[test]
fn testCreateAdapterThrowsOnUnsupportedConnection() {
    assert_eq!(
        "Unsupported connection: \"stdClass\".",
        refused(StdClass::object(PhpArray::new()))
    );
}
