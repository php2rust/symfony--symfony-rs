//! Port of Symfony\Component\Messenger\Bridge\Redis\Tests\Transport\RedisTransportFactoryTest.php.
//!
//! `assertDumpEquals()` of two transports compares their connections'
//! properties (the serializer is the same `PhpSerializer` in both). The
//! "options are not exposed in trace" test checks the exception: a Rust
//! error keeps no call arguments.
//!
//! Upstream: symfony/redis-messenger Tests/Transport/RedisTransportFactoryTest.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_redis_messenger::transport::{
    Connection, RedisTransport, RedisTransportFactory,
};
use rstest::rstest;
use symfony_messenger::transport::TransportFactoryInterface;
use symfony_messenger::transport::serialization::PhpSerializer;

use crate::support::map;

#[test]
fn testSupportsOnlyRedisTransports() {
    let factory = RedisTransportFactory::new();
    let none = PhpArray::new();

    assert!(factory.supports("redis://localhost", &none));
    assert!(factory.supports("rediss://localhost", &none));
    assert!(factory.supports("valkey://localhost", &none));
    assert!(factory.supports("valkeys://localhost", &none));
    assert!(factory.supports(
        "redis:?host[host1:5000]&host[host2:5000]&host[host3:5000]&sentinel=test&dbindex=0",
        &none
    ));
    assert!(!factory.supports("sqs://localhost", &none));
    assert!(!factory.supports("invalid-dsn", &none));
}

fn options(value: Value) -> PhpArray {
    match value {
        Value::Array(a) => a,
        _ => PhpArray::new(),
    }
}

fn redis_host() -> Option<String> {
    std::env::var("REDIS_HOST").ok()
}

/// `skipIfRedisUnavailable()`.
fn redis_available(host: &str) -> bool {
    let address = if host.contains(':') {
        host.to_owned()
    } else {
        format!("{host}:6379")
    };
    std::net::TcpStream::connect(address).is_ok()
}

#[rstest]
#[case::scheme_redis_without_options(map(vec![]))]
#[case::scheme_redis_with_options(map(vec![
    ("stream", Value::from("bar")),
    ("delete_after_ack", Value::Bool(true)),
]))]
#[case::redis_sentinel(Value::Null)]
fn testCreateTransport(#[case] options_value: Value) {
    let Some(host) = redis_host() else {
        eprintln!("skipped: REDIS_HOST is not set");
        return;
    };
    if !redis_available(&host) {
        eprintln!("skipped: Redis is not available at {host}");
        return;
    }
    let (dsn, options) = if matches!(options_value, Value::Null) {
        let (Ok(hosts), Ok(service)) = (
            std::env::var("REDIS_SENTINEL_HOSTS"),
            std::env::var("REDIS_SENTINEL_SERVICE"),
        ) else {
            eprintln!("skipped: no REDIS_SENTINEL_HOSTS / REDIS_SENTINEL_SERVICE");
            return;
        };
        (
            format!("redis:?host[{}]", hosts.replace(' ', "]&host[")),
            options(map(vec![("sentinel", Value::from(service.as_str()))])),
        )
    } else {
        (format!("redis://{host}"), options(options_value))
    };

    let factory = RedisTransportFactory::new();
    let serializer = Arc::new(PhpSerializer::new());

    let expected = Connection::from_dsn(&dsn, &options, None).unwrap();
    let transport = factory
        .create_transport(&dsn, &options, serializer)
        .unwrap();
    let transport = (transport.as_ref() as &dyn Any)
        .downcast_ref::<RedisTransport>()
        .expect("a RedisTransport");
    let actual = (transport.connection().as_ref() as &dyn Any)
        .downcast_ref::<Connection>()
        .expect("a Connection");
    assert_eq!(expected.properties(), actual.properties());
}

#[test]
fn testOptionsAreNotExposedInTrace() {
    let factory = RedisTransportFactory::new();

    let result = factory.create_transport(
        "redis://localhost:999999/queue",
        &options(map(vec![
            ("auth", Value::from("s3cr3t")),
            ("lazy", Value::Bool(true)),
        ])),
        Arc::new(PhpSerializer::new()),
    );
    let Err(e) = result else {
        panic!("An exception should have been thrown.");
    };
    assert!(e.is_a("InvalidArgumentException"), "{e:?}");
    assert!(!format!("{e:?}").contains("s3cr3t"));
}
