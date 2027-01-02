//! PredisSessionHandlerTest.php at symfony/http-foundation v8.1.15: the
//! tests of AbstractRedisSessionHandlerTestCase.php over
//! `new \Predis\Client(['host' => ..., 'port' => ...])` of `REDIS_HOST`,
//! and the class's own tests of `SessionHandlerFactory` with Predis DSNs.
//!
//! Upstream: symfony/http-foundation Tests/Session/Storage/Handler/PredisSessionHandlerTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_cache::redis_trait::RedisConnection;
use php2rs_rustfony_cache::session::redis_session_handler::{self, RedisSessionHandler};
use php2rs_rustfony_cache::session::session_handler_factory::{Connection, create_handler};
use rstest::rstest;
use symfony_http_foundation::session::storage::handler::{
    SessionUpdateTimestampHandlerInterface, session_handler_factory as hf_factory,
};

use crate::abstract_redis_session_handler_test_case as base;
use crate::redis_adapter_test::redis_host;

/// `array_combine(['host', 'port'], explode(':', getenv('REDIS_HOST')) +
/// [1 => 6379])`.
pub fn host_parameters() -> PhpArray {
    let host = redis_host();
    let (name, port) = host.split_once(':').unwrap_or((host.as_str(), "6379"));
    let mut parameters = PhpArray::new();
    parameters.insert("host", Value::from(name));
    parameters.insert("port", Value::from(port));
    parameters
}

/// `new Client(...)` of `REDIS_HOST`.
fn client() -> predis::Client {
    predis::Client::new(&Value::Array(host_parameters()), &Value::Null).unwrap()
}

/// `createRedisClient($host)`.
pub fn create_redis_client() -> RedisConnection {
    RedisConnection::Predis(client())
}

/// `setUp()`.
fn set_up() -> Option<base::Case> {
    base::set_up(create_redis_client)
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

/// `$rawClient->$name($key, ...$args)`.
fn raw(client: &predis::Client, name: &str, args: &[&str]) -> Value {
    client
        .call(name, args.iter().map(|a| Value::from(*a)).collect())
        .unwrap()
        .to_value()
}

#[test]
fn testNoDuplicatePrefixWhenUsingDsn() {
    let Some(_case) = set_up() else { return };
    let host = redis_host();
    let dsn = format!(
        "redis://{host}?prefix=my_session_prefix_&class={}",
        String::from_utf8_lossy(&php2rs_compatibility_tools::value::url::urlencode(
            b"Predis\\Client"
        ))
    );

    let handler = create_handler(
        Connection::Other(hf_factory::Connection::Dsn(dsn)),
        &PhpArray::new(),
        None,
    )
    .unwrap()
    .into_dyn();
    assert_eq!(redis_session_handler::CLASS, handler.class());

    handler.write(b"test_id", b"test_data").unwrap();
    let raw_client = client();

    let exists = raw(
        &raw_client,
        "exists",
        &["my_session_prefix_my_session_prefix_test_id"],
    );
    let got = raw(&raw_client, "get", &["my_session_prefix_test_id"]);
    raw(&raw_client, "del", &["my_session_prefix_test_id"]);
    assert!(Value::Int(0).identical(&exists));
    assert_eq!(Value::from("test_data"), got);
}

#[test]
fn testReadFailure() {
    let Some(_case) = set_up() else { return };
    let host = redis_host();
    let dsn = format!(
        "redis://{host}?prefix={}&class={}",
        base::PREFIX,
        String::from_utf8_lossy(&php2rs_compatibility_tools::value::url::urlencode(
            b"Predis\\Client"
        ))
    );
    let handler = create_handler(
        Connection::Other(hf_factory::Connection::Dsn(dsn)),
        &PhpArray::new(),
        None,
    )
    .unwrap()
    .into_dyn();
    let raw_client = client();

    // GET on a list gets a WRONGTYPE error reply
    raw(&raw_client, "rpush", &["prefix_list", "data"]);

    let read = handler.read(b"list");
    raw(&raw_client, "del", &["prefix_list"]);
    assert_eq!(None, read.unwrap());
}

/// The client's `Error` reply is Redis's own, for a time to live that is
/// out of range, in place of a stub's.
#[test]
fn testUpdateTimestampFailure() {
    let Some(_case) = set_up() else { return };
    let client = predis::Client::new(
        &Value::Array(host_parameters()),
        &Value::Array(php_array!["exceptions" => false]),
    )
    .unwrap();
    let options = php_array!["ttl" => i64::MAX];
    let handler = RedisSessionHandler::new(RedisConnection::Predis(client), &options).unwrap();

    assert!(!handler.update_timestamp(b"id", b"data").unwrap());
}
