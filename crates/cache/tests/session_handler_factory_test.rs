//! The Redis tests of SessionHandlerFactoryTest.php at
//! symfony/http-foundation v8.1.15, whose handlers this crate's
//! `session_handler_factory` makes (the other tests are
//! symfony-http-foundation's). Names and assertions are PHPUnit's.
//! `ReflectionProperty::getValue()` is the handler's getters, and
//! `assertInstanceOf(RedisSessionHandler::class)` the `Handler::Redis`
//! variant. A Rust
//! error has no trace with the arguments: `testCredentialsAreNotExposedInTrace`
//! checks the error's message and its debug output.
//!
//! Upstream: symfony/http-foundation Tests/Session/Storage/Handler/SessionHandlerFactoryTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_cache::exception::Exception;
use php2rs_rustfony_cache::php_redis::Redis;
use php2rs_rustfony_cache::redis_trait::RedisConnection;
use php2rs_rustfony_cache::session::redis_session_handler;
use php2rs_rustfony_cache::session::session_handler_factory::{
    Connection, Handler, create_handler,
};
use symfony_http_foundation::session::storage::handler::{
    Ttl, session_handler_factory as hf_factory,
};

/// A DSN connection.
fn dsn(dsn: &str) -> Connection {
    Connection::Other(hf_factory::Connection::Dsn(dsn.to_owned()))
}

#[test]
fn testCreateRedisHandlerFromConnectionObject() {
    let handler = create_handler(
        Connection::Redis(RedisConnection::Redis(Arc::new(Redis::new()))),
        &PhpArray::new(),
        None,
    )
    .unwrap();
    assert!(matches!(handler, Handler::Redis(_)));
    assert_eq!(redis_session_handler::CLASS, handler.into_dyn().class());
}

#[test]
fn testCreateRedisHandlerFromDsn() {
    let connection = "redis://localhost?prefix=foo&ttl=3600&ignored=bar";
    let handler = create_handler(dsn(connection), &PhpArray::new(), None).unwrap();
    let Handler::Redis(handler) = handler else {
        panic!("not a RedisSessionHandler");
    };

    assert_eq!(b"foo", handler.prefix());
    assert!(matches!(handler.ttl(), Some(Ttl::Seconds(3600))));

    let handler = create_handler(
        dsn(connection),
        &PhpArray::new(),
        Some(Ttl::Callback(Arc::new(|| 123))),
    )
    .unwrap();
    let Handler::Redis(handler) = handler else {
        panic!("not a RedisSessionHandler");
    };

    assert!(matches!(handler.ttl(), Some(Ttl::Callback(_))));
}

#[test]
fn testCredentialsAreNotExposedInTrace() {
    for connection in [
        "redis://s3cr3t@localhost:999999",
        "redis://localhost?auth=s3cr3t&host=foo",
    ] {
        let Err(e) = create_handler(dsn(connection), &PhpArray::new(), None) else {
            panic!("An exception should have been thrown.");
        };
        let message = e.to_string();
        assert!(!message.contains("s3cr3t"), "{message}");
        let debug = format!("{e:?}");
        assert!(!debug.contains("s3cr3t"), "{debug}");
        // catch (\InvalidArgumentException $e)
        let exception = e
            .downcast_ref::<Exception>()
            .expect("a symfony/cache exception");
        assert!(
            exception.instance_of("InvalidArgumentException"),
            "{message}"
        );
    }
}
