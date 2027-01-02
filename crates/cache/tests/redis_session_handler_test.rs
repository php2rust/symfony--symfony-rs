//! RedisSessionHandlerTest.php at symfony/http-foundation v8.1.15: the
//! tests of AbstractRedisSessionHandlerTestCase.php over a `\Redis`
//! connected to `REDIS_HOST`.
//!
//! Upstream: symfony/http-foundation Tests/Session/Storage/Handler/RedisSessionHandlerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_cache::php_redis::{ConnectParams, Redis, TlsOptions};
use php2rs_rustfony_cache::redis_trait::RedisConnection;
use php2rs_rustfony_cache::session::session_handler_factory::{
    Connection, Handler, create_handler,
};
use rstest::rstest;
use symfony_http_foundation::session::storage::handler::{
    SessionHandlerInterface as _, session_handler_factory as hf_factory,
};

use crate::abstract_redis_session_handler_test_case as base;
use crate::redis_adapter_test::redis_host;

/// `createRedisClient($host)`: `$client->connect(...explode(':', $host))`.
pub fn create_redis_client() -> RedisConnection {
    let host = redis_host();
    let (name, port) = host
        .split_once(':')
        .map_or((host.as_str(), 6379), |(h, p)| {
            (h, p.parse().unwrap_or(6379))
        });
    let client = Redis::new();
    client
        .connect(ConnectParams {
            host: name.to_owned(),
            port,
            timeout: 0.0,
            read_timeout: 0.0,
            auth: None,
            tls: TlsOptions::default(),
        })
        .unwrap();
    RedisConnection::Redis(Arc::new(client))
}

/// `setUp()`.
fn set_up() -> Option<base::Case> {
    base::set_up(create_redis_client)
}

#[test]
fn testShutdownClosesALazyConnection() {
    let Some(_case) = set_up() else { return };
    let mut options = PhpArray::new();
    options.insert("prefix", Value::from(base::PREFIX));
    let connection = Connection::Other(hf_factory::Connection::Dsn(format!(
        "redis://{}",
        redis_host()
    )));
    let Handler::Redis(handler) = create_handler(connection, &options, None).unwrap() else {
        panic!("not a RedisSessionHandler");
    };
    let RedisConnection::Redis(redis) = handler.redis().clone() else {
        panic!("not a Redis");
    };
    handler.read(b"id").unwrap();

    assert!(redis.is_lazy_object_initialized());

    handler.shutdown();

    assert!(!redis.is_lazy_object_initialized());
    assert!(handler.write(b"id", b"data").unwrap());
    assert_eq!(Some(PhpString::from("data")), handler.read(b"id").unwrap());
}

#[test]
fn testShutdownKeepsAConnectionThatIsNotLazy() {
    let Some(case) = set_up() else { return };
    case.storage.read(b"id").unwrap();
    case.storage.shutdown();

    let RedisConnection::Redis(redis) = &case.redis_client else {
        panic!("not a Redis");
    };
    assert!(redis.is_connected());
}

// The tests of AbstractRedisSessionHandlerTestCase.php.

#[test]
fn testOpenSession() {
    let Some(case) = set_up() else { return };
    base::open_session(&case);
}

#[test]
fn testCloseSession() {
    let Some(case) = set_up() else { return };
    base::close_session(&case);
}

#[test]
fn testReadSession() {
    let Some(case) = set_up() else { return };
    base::read_session(&case);
}

#[test]
fn testWriteSession() {
    let Some(case) = set_up() else { return };
    base::write_session(&case);
}

#[test]
fn testWriteSessionThatWasRead() {
    let Some(case) = set_up() else { return };
    base::write_session_that_was_read(&case);
}

#[test]
fn testWriteDoesNotRecreateSessionDestroyedSinceRead() {
    let Some(case) = set_up() else { return };
    base::write_does_not_recreate_session_destroyed_since_read(&case);
}

#[test]
fn testUseSessionGcMaxLifetimeAsTimeToLive() {
    let Some(case) = set_up() else { return };
    base::use_session_gc_max_lifetime_as_time_to_live(&case);
}

#[test]
fn testDestroySession() {
    let Some(case) = set_up() else { return };
    base::destroy_session(&case);
}

#[test]
fn testGcSession() {
    let Some(case) = set_up() else { return };
    base::gc_session(&case);
}

#[test]
fn testUpdateTimestamp() {
    let Some(case) = set_up() else { return };
    base::update_timestamp(&case);
}

#[test]
fn testUpdateTimestampSucceedsForSessionDestroyedSinceRead() {
    let Some(case) = set_up() else { return };
    base::update_timestamp_succeeds_for_session_destroyed_since_read(&case);
}

#[test]
fn testUpdateTimestampWithEmptyDataDestroysSession() {
    let Some(case) = set_up() else { return };
    base::update_timestamp_with_empty_data_destroys_session(&case);
}

#[rstest]
#[case::data_set_0("0")]
#[case::data_set_1("1")]
#[case::data_set_2("2")]
#[case::data_set_3("3")]
#[case::data_set_4("4")]
fn testSupportedParam(#[case] data_set: &str) {
    let Some(case) = set_up() else { return };
    let (options, supported) = base::option_fixture(data_set);
    base::supported_param(&case, &options, supported);
}

#[rstest]
#[case::data_set_0(5000)]
#[case::data_set_1(120)]
#[case::data_set_2(60)]
fn testUseTtlOption(#[case] ttl: i64) {
    let Some(case) = set_up() else { return };
    base::use_ttl_option(&case, ttl);
}
