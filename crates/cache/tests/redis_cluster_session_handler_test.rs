//! RedisClusterSessionHandlerTest.php at symfony/http-foundation v8.1.15:
//! the tests of AbstractRedisSessionHandlerTestCase.php over
//! `new \RedisCluster(null, explode(' ', getenv('REDIS_CLUSTER_HOSTS')))`
//! (made by `createConnection()` with the `redis_cluster` option). The
//! tests skip without `REDIS_CLUSTER_HOSTS` (`setUpBeforeClass()`).
//!
//! Upstream: symfony/http-foundation Tests/Session/Storage/Handler/RedisClusterSessionHandlerTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_cache::redis_trait::{self, RedisConnection};
use rstest::rstest;

use crate::abstract_redis_session_handler_test_case as base;
use crate::redis_adapter_test::options;
use crate::redis_cluster_adapter_test::cluster_hosts;

/// `createRedisClient($host)`.
pub fn create_redis_client() -> RedisConnection {
    let hosts = cluster_hosts().unwrap_or_default();
    let dsn = format!("redis:?host[{}]", hosts.replace(' ', "]&host["));
    redis_trait::create_connection(&dsn, &options(&[("redis_cluster", Value::Bool(true))])).unwrap()
}

/// `setUpBeforeClass()` and `setUp()`.
fn set_up() -> Option<base::Case> {
    cluster_hosts()?;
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
